//! At most two discovery workers per workspace. Provider calls stay off the
//! workspace lock. A newer request for the same pane replaces the older one.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Instant;

use helm_api::{
    ProjectPlacesDiagnostic, ProjectPlacesField, ProjectPlacesState, ProjectPlacesStatus, VPathRepr,
};
use helm_vfs::{MountedProvider, ProviderKind, VPath};

use crate::project_discovery::{discovery_applies, ProjectDiscovery, PROJECT_DISCOVERY_DEADLINE};
use crate::{Location, PaneSide};

use super::project_places_cache::{self, Cache};
use super::{TaggedEvent, Workspace};

const PANES: usize = 2;

struct Shared {
    mounts: MountedProvider,
    clock: Arc<dyn crate::Clock>,
    inner: Mutex<State>,
    wake: Condvar,
    cache: Mutex<Cache>,
    events: Sender<TaggedEvent>,
}

struct State {
    shutdown: bool,
    enabled: bool,
    spawned: usize,
    busy: usize,
    panes: [Pane; PANES],
    queued: [Option<Job>; PANES],
}

struct Pane {
    generation: u64,
    revision: u64,
    folder: VPath,
    kind: ProviderKind,
    locations: Vec<Location>,
    started: Option<Instant>,
    expired: bool,
    view: ProjectPlacesState,
}

struct Job {
    generation: u64,
    folder: VPath,
    locations: Vec<Location>,
}

struct Running {
    index: usize,
    job: Job,
    started: Instant,
}

pub(super) type ProjectWatchHook = Arc<dyn Fn(&VPath) + Send + Sync>;

pub(super) struct Runtime {
    shared: Arc<Shared>,
    threads: Mutex<Vec<JoinHandle<()>>>,
    watch: ProjectWatchHook,
}

impl Runtime {
    pub(super) fn new(
        mounts: MountedProvider,
        clock: Arc<dyn crate::Clock>,
        events: Sender<TaggedEvent>,
    ) -> Self {
        let shared = Arc::new(Shared {
            mounts,
            clock,
            inner: Mutex::new(State {
                shutdown: false,
                enabled: true,
                spawned: 0,
                busy: 0,
                panes: [Pane::pending(0), Pane::pending(0)],
                queued: [None, None],
            }),
            wake: Condvar::new(),
            cache: Mutex::new(Cache::new()),
            events,
        });
        let hook_shared = Arc::clone(&shared);
        let watch = Arc::new(move |path: &VPath| invalidate_watch(&hook_shared, path));
        Self {
            shared,
            threads: Mutex::new(Vec::new()),
            watch,
        }
    }

    pub(super) fn watch_hook(&self) -> ProjectWatchHook {
        Arc::clone(&self.watch)
    }

    /// `false` drops the cache and reports disabled without a provider call.
    /// `true` discovers each pane's current folder again.
    pub(super) fn set_enabled(&self, enabled: bool) {
        let panes = {
            let mut state = lock(&self.shared.inner);
            if state.enabled == enabled {
                return;
            }
            state.enabled = enabled;
            if !enabled {
                state.queued = [None, None];
                for pane in &mut state.panes {
                    pane.generation = pane.generation.saturating_add(1);
                }
            }
            [0, 1].map(|index| {
                let pane = &state.panes[index];
                (
                    side_of(index),
                    pane.folder.clone(),
                    pane.kind,
                    pane.locations.clone(),
                )
            })
        };
        if !enabled {
            lock_cache(&self.shared.cache).clear();
            for (side, _, _, _) in panes {
                let revision = assign_status(
                    &self.shared,
                    side,
                    ProjectPlacesStatus::Disabled,
                    None,
                    None,
                    Vec::new(),
                );
                emit(&self.shared, side, revision);
            }
            return;
        }
        for (side, folder, kind, locations) in panes {
            self.request(side, folder, kind, locations);
        }
    }

    /// Drop every cached record and discover both panes again.
    /// `hotlist.project_reload` is still unwired; this is the call it will make.
    pub(super) fn reload(&self) {
        lock_cache(&self.shared.cache).clear();
        let queued = {
            let state = lock(&self.shared.inner);
            [0, 1].map(|index| {
                let pane = &state.panes[index];
                (
                    side_of(index),
                    pane.folder.clone(),
                    pane.kind,
                    pane.locations.clone(),
                )
            })
        };
        for (side, folder, kind, locations) in queued {
            self.request(side, folder, kind, locations);
        }
    }

    fn request(&self, side: PaneSide, folder: VPath, kind: ProviderKind, locations: Vec<Location>) {
        let revision = queue_request(&self.shared, side, folder, kind, locations);
        emit(&self.shared, side, revision);
        self.shared.wake.notify_all();
        self.spawn_if_needed();
    }

    fn observe(&self, side: PaneSide) -> ProjectPlacesState {
        let (view, revision) = {
            let mut state = lock(&self.shared.inner);
            let pane = &mut state.panes[pane_index(side)];
            let expired = pane.view.status == ProjectPlacesStatus::Pending
                && pane
                    .started
                    .is_some_and(|started| elapsed(self.shared.clock.as_ref(), started));
            let revision = if expired {
                pane.expired = true;
                assign(
                    pane,
                    ProjectPlacesStatus::Unavailable,
                    None,
                    None,
                    unavailable_diagnostics(),
                )
            } else {
                None
            };
            (pane.view.clone(), revision)
        };
        emit(&self.shared, side, revision);
        view
    }

    fn workers(&self) -> usize {
        lock(&self.shared.inner).spawned
    }

    fn busy(&self) -> usize {
        lock(&self.shared.inner).busy
    }

    fn spawn_if_needed(&self) {
        let spawn = {
            let mut state = lock(&self.shared.inner);
            if state.shutdown || !needs_worker(&state) {
                false
            } else {
                state.spawned = state.spawned.saturating_add(1);
                true
            }
        };
        if !spawn {
            return;
        }
        let shared = Arc::clone(&self.shared);
        match std::thread::Builder::new()
            .name("helm-project-places".to_owned())
            .spawn(move || worker_loop(shared))
        {
            Ok(handle) => lock(&self.threads).push(handle),
            Err(_) => {
                let mut state = lock(&self.shared.inner);
                state.spawned = state.spawned.saturating_sub(1);
            }
        }
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        let busy = {
            let mut state = lock(&self.shared.inner);
            state.shutdown = true;
            state.busy
        };
        self.shared.wake.notify_all();
        let handles = std::mem::take(&mut *lock(&self.threads));
        if busy == 0 {
            for handle in handles {
                let _ = handle.join();
            }
        }
    }
}

impl Workspace {
    pub(super) fn note_project_places(&self, side: PaneSide) {
        self.arm_project_watches();
        let folder = self
            .column(side)
            .active()
            .file()
            .ok()
            .map(|file| file.path().clone());
        let Some(folder) = folder else {
            self.project_places
                .request(side, VPath::root(), ProviderKind::Unknown, Vec::new());
            return;
        };
        let kind = self
            .mounts
            .provider_kind_at(&folder)
            .unwrap_or(ProviderKind::Unknown);
        let locations = self.cached_drive_locations();
        self.project_places.request(side, folder, kind, locations);
    }

    fn arm_project_watches(&self) {
        let hook = self.project_places.watch_hook();
        for side in [PaneSide::Left, PaneSide::Right] {
            for tab in self.column(side).tabs() {
                if let Ok(file) = tab.file() {
                    file.session().on_project_places_watch(Arc::clone(&hook));
                }
            }
        }
    }

    /// Clear the session cache and discover the current folders again.
    ///
    /// `hotlist.project_reload` still returns [`crate::CoreError::CommandNotWired`].
    /// That command is the missing caller of this method.
    pub fn reload_project_places(&self) {
        self.project_places.reload();
    }

    /// The pane's project status. A running probe past the deadline becomes
    /// unavailable here, without waiting for the provider call to return.
    pub fn project_places_state(&self, side: PaneSide) -> ProjectPlacesState {
        self.project_places.observe(side)
    }

    /// Live discovery threads. Never more than two.
    pub fn project_discovery_workers(&self) -> usize {
        self.project_places.workers()
    }

    /// Discovery calls inside a provider right now.
    pub fn project_discovery_busy(&self) -> usize {
        self.project_places.busy()
    }
}

fn worker_loop(shared: Arc<Shared>) {
    loop {
        let running = {
            let mut state = lock(&shared.inner);
            loop {
                if state.shutdown {
                    state.spawned = state.spawned.saturating_sub(1);
                    return;
                }
                if let Some(running) = take_job(&mut state, shared.clock.now()) {
                    state.busy = state.busy.saturating_add(1);
                    break running;
                }
                state = shared
                    .wake
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
            }
        };
        if !lock(&shared.inner).enabled {
            let revision = {
                let mut state = lock(&shared.inner);
                state.busy = state.busy.saturating_sub(1);
                finish_disabled(&mut state, &running)
            };
            emit(&shared, side_of(running.index), revision);
            shared.wake.notify_all();
            continue;
        }
        let kind = shared
            .mounts
            .provider_kind_at(&running.job.folder)
            .unwrap_or(ProviderKind::Unknown);
        let flag = Arc::clone(&shared);
        let discovery = project_places_cache::discover_cached(
            &shared.mounts,
            &running.job.folder,
            kind,
            &running.job.locations,
            &shared.cache,
            shared.clock.now(),
            &|| lock(&flag.inner).enabled,
        );
        let revision = {
            let mut state = lock(&shared.inner);
            state.busy = state.busy.saturating_sub(1);
            publish(&mut state, shared.clock.as_ref(), &running, discovery)
        };
        emit(&shared, side_of(running.index), revision);
        shared.wake.notify_all();
    }
}

fn take_job(state: &mut State, now: Instant) -> Option<Running> {
    for index in 0..PANES {
        let Some(job) = state.queued[index].take() else {
            continue;
        };
        if state.panes[index].generation != job.generation {
            continue;
        }
        state.panes[index].started = Some(now);
        state.panes[index].expired = false;
        return Some(Running {
            index,
            job,
            started: now,
        });
    }
    None
}

fn publish(
    state: &mut State,
    clock: &dyn crate::Clock,
    running: &Running,
    discovery: ProjectDiscovery,
) -> Option<u64> {
    if state.panes[running.index].generation != running.job.generation {
        return None;
    }
    if !state.enabled {
        return finish_disabled(state, running);
    }
    let pane = &mut state.panes[running.index];
    if pane.expired || elapsed(clock, running.started) {
        pane.expired = true;
        pane.started = None;
        return assign(
            pane,
            ProjectPlacesStatus::Unavailable,
            None,
            None,
            unavailable_diagnostics(),
        );
    }
    pane.started = None;
    match discovery {
        ProjectDiscovery::NotApplicable => assign(
            pane,
            ProjectPlacesStatus::NotApplicable,
            None,
            None,
            Vec::new(),
        ),
        ProjectDiscovery::None => assign(pane, ProjectPlacesStatus::None, None, None, Vec::new()),
        ProjectDiscovery::Project {
            root,
            file,
            parsed: Ok(_),
        } => assign(
            pane,
            ProjectPlacesStatus::Active,
            Some(root),
            Some(file),
            Vec::new(),
        ),
        ProjectDiscovery::Project {
            root,
            file,
            parsed: Err(diagnostics),
        } => assign(
            pane,
            ProjectPlacesStatus::Invalid,
            Some(root),
            Some(file),
            diagnostics,
        ),
    }
}

fn queue_request(
    shared: &Shared,
    side: PaneSide,
    folder: VPath,
    kind: ProviderKind,
    locations: Vec<Location>,
) -> Option<u64> {
    let index = pane_index(side);
    let mut state = lock(&shared.inner);
    if state.shutdown {
        return None;
    }
    let generation = state.panes[index].generation.saturating_add(1);
    state.panes[index].generation = generation;
    state.panes[index].started = None;
    state.panes[index].expired = false;
    state.panes[index].folder = folder.clone();
    state.panes[index].kind = kind;
    state.panes[index].locations = locations.clone();
    if !state.enabled {
        state.queued[index] = None;
        return assign(
            &mut state.panes[index],
            ProjectPlacesStatus::Disabled,
            None,
            None,
            Vec::new(),
        );
    }
    if !discovery_applies(kind, &folder, &locations) {
        state.queued[index] = None;
        return assign(
            &mut state.panes[index],
            ProjectPlacesStatus::NotApplicable,
            None,
            None,
            Vec::new(),
        );
    }
    state.queued[index] = Some(Job {
        generation,
        folder,
        locations,
    });
    assign(
        &mut state.panes[index],
        ProjectPlacesStatus::Pending,
        None,
        None,
        Vec::new(),
    )
}

fn finish_disabled(state: &mut State, running: &Running) -> Option<u64> {
    let pane = &mut state.panes[running.index];
    if pane.generation != running.job.generation {
        return None;
    }
    pane.started = None;
    assign(pane, ProjectPlacesStatus::Disabled, None, None, Vec::new())
}

fn assign_status(
    shared: &Shared,
    side: PaneSide,
    status: ProjectPlacesStatus,
    root: Option<VPath>,
    file: Option<VPath>,
    diagnostics: Vec<ProjectPlacesDiagnostic>,
) -> Option<u64> {
    let mut state = lock(&shared.inner);
    let pane = &mut state.panes[pane_index(side)];
    pane.started = None;
    pane.expired = false;
    assign(pane, status, root, file, diagnostics)
}

fn assign(
    pane: &mut Pane,
    status: ProjectPlacesStatus,
    root: Option<VPath>,
    file: Option<VPath>,
    diagnostics: Vec<ProjectPlacesDiagnostic>,
) -> Option<u64> {
    let next_root = root.as_ref().map(|path| VPathRepr::new(path.display()));
    let next_file = file.as_ref().map(|path| VPathRepr::new(path.display()));
    let changed = pane.view.status != status
        || pane.view.root != next_root
        || pane.view.file != next_file
        || pane.view.diagnostics != diagnostics;
    if !changed {
        return None;
    }
    pane.revision = pane.revision.saturating_add(1);
    pane.view = view(status, pane.revision, root, file, diagnostics);
    Some(pane.revision)
}

fn emit(shared: &Shared, side: PaneSide, revision: Option<u64>) {
    let Some(revision) = revision else {
        return;
    };
    let _ = shared.events.send(TaggedEvent::ProjectPlacesChanged {
        pane: side,
        revision,
    });
}

fn invalidate_watch(shared: &Shared, path: &VPath) {
    lock_cache(&shared.cache).invalidate_watch(path);
    let Some(changed) = project_places_cache::owning_folder(path) else {
        return;
    };
    let refreshes = {
        let state = lock(&shared.inner);
        let mut queued = Vec::new();
        for index in 0..PANES {
            if !uses_folder(&state.panes[index].folder, &changed) {
                continue;
            }
            let pane = &state.panes[index];
            queued.push((
                side_of(index),
                pane.folder.clone(),
                pane.kind,
                pane.locations.clone(),
            ));
        }
        queued
    };
    for (side, folder, kind, locations) in refreshes {
        let revision = queue_request(shared, side, folder, kind, locations);
        emit(shared, side, revision);
    }
    shared.wake.notify_all();
}

fn uses_folder(folder: &VPath, ancestor: &VPath) -> bool {
    !ancestor.segments().is_empty() && folder.segments().starts_with(ancestor.segments())
}

fn needs_worker(state: &State) -> bool {
    if state.spawned >= PANES {
        return false;
    }
    let queued = state.queued.iter().filter(|job| job.is_some()).count();
    let idle = state.spawned.saturating_sub(state.busy);
    queued > idle
}

fn elapsed(clock: &dyn crate::Clock, started: Instant) -> bool {
    clock.now().saturating_duration_since(started) >= PROJECT_DISCOVERY_DEADLINE
}

fn unavailable_diagnostics() -> Vec<ProjectPlacesDiagnostic> {
    vec![ProjectPlacesDiagnostic {
        index: None,
        field: ProjectPlacesField::File,
        line: None,
        message: "Discovery did not finish within 2 seconds".to_owned(),
    }]
}

fn side_of(index: usize) -> PaneSide {
    match index {
        0 => PaneSide::Left,
        _ => PaneSide::Right,
    }
}

fn lock_cache(cache: &Mutex<Cache>) -> MutexGuard<'_, Cache> {
    cache.lock().unwrap_or_else(PoisonError::into_inner)
}

fn view(
    status: ProjectPlacesStatus,
    generation: u64,
    root: Option<VPath>,
    file: Option<VPath>,
    diagnostics: Vec<ProjectPlacesDiagnostic>,
) -> ProjectPlacesState {
    ProjectPlacesState {
        status,
        root: root.map(|path| VPathRepr::new(path.display())),
        file: file.map(|path| VPathRepr::new(path.display())),
        revision: generation.to_string(),
        diagnostics,
    }
}

fn pane_index(side: PaneSide) -> usize {
    match side {
        PaneSide::Left => 0,
        PaneSide::Right => 1,
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Pane {
    fn pending(generation: u64) -> Self {
        Self {
            generation,
            revision: 0,
            folder: VPath::root(),
            kind: ProviderKind::Unknown,
            locations: Vec::new(),
            started: None,
            expired: false,
            view: view(ProjectPlacesStatus::Pending, 0, None, None, Vec::new()),
        }
    }
}
