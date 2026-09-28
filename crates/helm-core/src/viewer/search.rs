//! Bounded background literal search shared by full viewer and quick view.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use helm_vfs::{VPath, VfsProvider};

use crate::error::{CoreError, Result};
use crate::find::LiteralFinder;

/// Literal text and comparison choice for one viewer search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchCriteria {
    pub needle: String,
    pub match_case: bool,
}

/// Direction used to choose one eligible match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchDirection {
    Forward,
    Backward,
}

/// Start point for an initial line search or byte-based match navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchAnchor {
    Byte(u64),
    Line(u64),
}

/// One retained match. Offsets and columns are UTF-8 byte positions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchMatch {
    pub byte_start: u64,
    pub byte_end: u64,
    pub line: u64,
    pub byte_column: u64,
}

/// A viewer scroll target. `target_line` is zero-based.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NavigationState {
    pub revision: u64,
    pub target_line: u64,
}

/// Current worker phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchPhase {
    Searching,
    Found,
    NotFound,
    Failed,
}

/// Bounded state published by one search generation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchState {
    pub generation: u64,
    pub criteria: SearchCriteria,
    pub direction: SearchDirection,
    pub phase: SearchPhase,
    pub bytes_scanned: u64,
    pub total_bytes: u64,
    pub wrapped: bool,
    pub active_match: Option<SearchMatch>,
    pub navigation: Option<NavigationState>,
    pub failure: Option<CoreError>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SearchRequest {
    pub criteria: SearchCriteria,
    pub direction: SearchDirection,
    pub anchor: SearchAnchor,
    pub wrap: bool,
}

/// Cancellation and snapshot handle for one background scan.
pub(super) struct SearchController {
    validity: Arc<SearchValidity>,
    state: Arc<Mutex<SearchState>>,
}

struct SearchValidity {
    cancelled: AtomicBool,
    current_generation: AtomicU64,
    generation: u64,
}

impl SearchValidity {
    fn obsolete(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
            || self.current_generation.load(Ordering::Acquire) != self.generation
    }

    fn cancel(&self) {
        self.current_generation
            .store(self.generation.saturating_add(1), Ordering::Release);
        self.cancelled.store(true, Ordering::Release);
    }
}

impl SearchController {
    pub(super) fn spawn(
        provider: Arc<dyn VfsProvider + Send + Sync>,
        path: VPath,
        file_size: u64,
        chunk_size: usize,
        generation: u64,
        request: SearchRequest,
    ) -> Result<Self> {
        validate_criteria(&request.criteria)?;
        let state = Arc::new(Mutex::new(SearchState {
            generation,
            criteria: request.criteria.clone(),
            direction: request.direction,
            phase: SearchPhase::Searching,
            bytes_scanned: 0,
            total_bytes: file_size,
            wrapped: false,
            active_match: None,
            navigation: None,
            failure: None,
        }));
        let validity = Arc::new(SearchValidity {
            cancelled: AtomicBool::new(false),
            current_generation: AtomicU64::new(generation),
            generation,
        });
        let worker_state = Arc::clone(&state);
        let worker_validity = Arc::clone(&validity);
        std::thread::Builder::new()
            .name("helm-viewer-search".to_owned())
            .spawn(move || {
                run_worker(
                    provider,
                    path,
                    chunk_size.max(1),
                    request,
                    &worker_validity,
                    &worker_state,
                );
            })
            .map_err(|error| CoreError::ViewerSearchWorkerStart {
                reason: error.to_string(),
            })?;
        Ok(Self { validity, state })
    }

    pub(super) fn snapshot(&self) -> SearchState {
        lock_or_recover(&self.state).clone()
    }

    pub(super) fn cancel(&self) {
        self.validity.cancel();
    }
}

impl Drop for SearchController {
    fn drop(&mut self) {
        self.cancel();
    }
}

pub(super) fn validate_criteria(criteria: &SearchCriteria) -> Result<()> {
    if criteria.needle.is_empty() {
        return Err(CoreError::InvalidViewerSearchNeedle {
            reason: "the literal must not be empty".to_owned(),
        });
    }
    if criteria.needle.contains(['\n', '\r']) {
        return Err(CoreError::InvalidViewerSearchNeedle {
            reason: "multiline literals are not supported".to_owned(),
        });
    }
    Ok(())
}

fn run_worker(
    provider: Arc<dyn VfsProvider + Send + Sync>,
    path: VPath,
    chunk_size: usize,
    request: SearchRequest,
    validity: &SearchValidity,
    shared: &Mutex<SearchState>,
) {
    let mut handle = match provider.read(&path) {
        Ok(handle) => handle,
        Err(error) => {
            land_failure(shared, error.into(), validity);
            return;
        }
    };
    let needle = request.criteria.needle.as_bytes();
    let finder = LiteralFinder::new(needle, request.criteria.match_case);
    let overlap = needle.len().saturating_sub(1);
    let mut carry = Vec::new();
    let mut carry_line = 0u64;
    let mut carry_column = 0u64;
    let mut scanned = 0u64;
    let mut candidate: Option<(SearchMatch, bool)> = None;
    let mut buf = vec![0u8; chunk_size];

    loop {
        if validity.obsolete() {
            return;
        }
        let n = match handle.read(&mut buf) {
            Ok(n) => n,
            Err(error) => {
                land_failure(shared, error.into(), validity);
                return;
            }
        };
        if n == 0 {
            land_candidate(shared, candidate, validity);
            return;
        }

        let old_scanned = scanned;
        scanned = scanned.saturating_add(n as u64);
        publish_progress(shared, scanned, validity);
        if validity.obsolete() {
            return;
        }

        let mut window = Vec::with_capacity(carry.len().saturating_add(n));
        window.extend_from_slice(&carry);
        window.extend_from_slice(&buf[..n]);
        let window_base = old_scanned.saturating_sub(carry.len() as u64);
        let mut from = 0usize;
        while let Some(position) = finder.find_at(&window, from) {
            let absolute_start = window_base.saturating_add(position as u64);
            let absolute_end = absolute_start.saturating_add(needle.len() as u64);
            from = position.saturating_add(1);
            if absolute_end <= old_scanned {
                continue;
            }
            let (line, byte_column) =
                advance_position(carry_line, carry_column, &window[..position]);
            let found = SearchMatch {
                byte_start: absolute_start,
                byte_end: absolute_end,
                line,
                byte_column,
            };
            if choose_match(&request, found, &mut candidate, shared, validity) {
                return;
            }
        }

        if matches!(request.direction, SearchDirection::Backward)
            && anchor_passed(&request.anchor, scanned, carry_line, &window, needle.len())
            && candidate.as_ref().is_some_and(|(_, wrapped)| !wrapped)
        {
            land_candidate(shared, candidate, validity);
            return;
        }

        let keep = overlap.min(window.len());
        let removed = window.len().saturating_sub(keep);
        (carry_line, carry_column) = advance_position(carry_line, carry_column, &window[..removed]);
        carry.clear();
        carry.extend_from_slice(&window[removed..]);
    }
}

fn choose_match(
    request: &SearchRequest,
    found: SearchMatch,
    candidate: &mut Option<(SearchMatch, bool)>,
    shared: &Mutex<SearchState>,
    validity: &SearchValidity,
) -> bool {
    let at_or_after = match request.anchor {
        SearchAnchor::Byte(anchor) => found.byte_start >= anchor,
        SearchAnchor::Line(anchor) => found.line >= anchor,
    };
    match request.direction {
        SearchDirection::Forward if at_or_after => {
            land_candidate(shared, Some((found, false)), validity);
            true
        }
        SearchDirection::Forward => {
            if request.wrap && candidate.is_none() {
                *candidate = Some((found, true));
            }
            false
        }
        SearchDirection::Backward if !at_or_after => {
            *candidate = Some((found, false));
            false
        }
        SearchDirection::Backward if request.wrap && candidate.is_none() => {
            *candidate = Some((found, true));
            false
        }
        SearchDirection::Backward if request.wrap => {
            if candidate.as_ref().is_some_and(|(_, wrapped)| *wrapped) {
                *candidate = Some((found, true));
            }
            false
        }
        SearchDirection::Backward => false,
    }
}

fn anchor_passed(
    anchor: &SearchAnchor,
    scanned: u64,
    window_line: u64,
    window: &[u8],
    needle_len: usize,
) -> bool {
    match *anchor {
        SearchAnchor::Byte(byte) => {
            let last_predecessor_end = byte.saturating_add(needle_len.saturating_sub(1) as u64);
            scanned >= last_predecessor_end
        }
        SearchAnchor::Line(line) => {
            let lines_in_window = window.iter().filter(|&&byte| byte == b'\n').count() as u64;
            window_line.saturating_add(lines_in_window) >= line
        }
    }
}

fn advance_position(mut line: u64, mut column: u64, bytes: &[u8]) -> (u64, u64) {
    for &byte in bytes {
        if byte == b'\n' {
            line = line.saturating_add(1);
            column = 0;
        } else {
            column = column.saturating_add(1);
        }
    }
    (line, column)
}

fn publish_progress(shared: &Mutex<SearchState>, scanned: u64, validity: &SearchValidity) {
    if validity.obsolete() {
        return;
    }
    lock_or_recover(shared).bytes_scanned = scanned;
}

fn land_candidate(
    shared: &Mutex<SearchState>,
    candidate: Option<(SearchMatch, bool)>,
    validity: &SearchValidity,
) {
    if validity.obsolete() {
        return;
    }
    let mut state = lock_or_recover(shared);
    if validity.obsolete() {
        return;
    }
    match candidate {
        Some((found, wrapped)) => {
            state.phase = SearchPhase::Found;
            state.navigation = Some(NavigationState {
                revision: state.generation,
                target_line: found.line,
            });
            state.active_match = Some(found);
            state.wrapped = wrapped;
        }
        None => state.phase = SearchPhase::NotFound,
    }
}

fn land_failure(shared: &Mutex<SearchState>, failure: CoreError, validity: &SearchValidity) {
    if validity.obsolete() {
        return;
    }
    let mut state = lock_or_recover(shared);
    if validity.obsolete() {
        return;
    }
    state.phase = SearchPhase::Failed;
    state.failure = Some(failure);
}

fn lock_or_recover<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
