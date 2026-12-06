//! Bounded, cancellable discovery scanning and undoable intake into managed roots.

use std::collections::{BTreeSet, HashMap};
use std::fs::{self, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

use chrono::SecondsFormat;
use helm_api::{
    ConflictPolicy, ErrorPolicy, ManagedConfigEdit, ManagedIntakeAction, ManagedIntakeChoice,
    ManagedIntakeItemOutcome, ManagedIntakeItemStatus, ManagedIntakePlan, ManagedIntakeReport,
    ManagedLocationDraft, ManagedRootLayout, ManagedRootMode, ManagedScanCandidate,
    ManagedScanReport, ManagedScanRequest, TransferOperation,
};
use helm_ops::{Engine, Executed, ItemMutation, JobRequest, JobSpec, PlanItem, RelocationIdentity};
use helm_platform::dir_link;
use helm_platform::folder_identity::FolderIdentity;
use helm_platform::fs_no_follow;
use helm_vfs::{VPath, VfsError};
use rand::TryRng as _;

use super::actions::slug;
use super::config::{invalid, Config, EffectiveRoot, PORTABLE};
use super::lease::{self, Lease};
use super::plan::{contains_path, Platform};
use super::plan_file::{
    canonicalize, check_git, current_platform, walk_before_move, walk_candidate,
};
use super::profiles::Profile;
use super::quarantine::open_apply_queue;
use super::quarantine_store::sync_directory;
use super::{now, ManagedError, ManagedStore};
use crate::name_filter::glob_match;

const DEFAULT_MAX_DEPTH: u32 = 6;
const DEFAULT_MAX_ENTRIES: u64 = 25_000;
const INTAKE_PLAN_VERSION: u32 = 1;
const SCAN_REPORT_VERSION: u32 = 1;
const MAX_INTAKE_PLAN_BYTES: usize = 2 * 1024 * 1024;
const SCRATCH_NAMES: [&str; 5] = ["tmp", "temp", "scratch", "_scratch", ".tmp"];

impl ManagedStore {
    /// Walk user-selected local roots with bounded depth and entry budget, finding
    /// tool-profile advisory folders and optional scratch folders without modifying disk.
    pub fn scan(
        &self,
        request: &ManagedScanRequest,
        cancel: &AtomicBool,
    ) -> Result<ManagedScanReport, ManagedError> {
        let config = self.config()?.effective;
        let file = self.dir.join(PORTABLE);
        if request.roots.is_empty() {
            return Err(invalid(
                &file,
                "scan.roots",
                "provide at least one local folder to scan",
                "pass one or more existing folder paths to scan",
            ));
        }

        let explicit_target = match request.target_root.as_deref() {
            Some(id) => {
                let Some(root) = config.roots.iter().find(|r| r.id == id) else {
                    return Err(invalid(
                        &file,
                        "scan.target_root",
                        format!("unknown managed location {id:?}"),
                        "choose an existing allocate location or omit target_root",
                    ));
                };
                if root.mode != ManagedRootMode::Allocate || root.path.is_none() {
                    return Err(invalid(
                        &file,
                        "scan.target_root",
                        format!("location {id:?} is not an active allocate location"),
                        "choose an active allocate location",
                    ));
                }
                Some(root)
            }
            None => None,
        };

        let mut canonical_roots = Vec::with_capacity(request.roots.len());
        for raw in &request.roots {
            let candidate = Path::new(raw);
            let (meta, is_link) = fs_no_follow::metadata(candidate).map_err(|error| {
                invalid(
                    &file,
                    "scan.roots",
                    format!("cannot inspect {raw:?}: {error}"),
                    "pass existing local directories to scan",
                )
            })?;
            if is_link || !meta.is_dir() {
                return Err(invalid(
                    &file,
                    "scan.roots",
                    format!("{raw:?} is not a real local directory"),
                    "pass real local directories, not files or links",
                ));
            }
            let canon = canonicalize(candidate)
                .map_err(|error| ManagedError::io(candidate, "resolve scan root", error))?;
            canonical_roots.push(canon);
        }

        let config_dir = canonicalize(&self.dir).unwrap_or_else(|_| self.dir.clone());
        let managed_root_paths: Vec<PathBuf> = config
            .roots
            .iter()
            .filter_map(|r| r.path.as_deref())
            .map(|p| canonicalize(p).unwrap_or_else(|_| p.to_path_buf()))
            .collect();

        let mut state = ScanState {
            config: &config,
            explicit_target,
            platform: current_platform(),
            config_dir,
            managed_root_paths,
            include_scratch: request.include_scratch,
            max_depth: request.max_depth.unwrap_or(DEFAULT_MAX_DEPTH),
            max_entries: request.max_entries.unwrap_or(DEFAULT_MAX_ENTRIES).max(1),
            cancel,
            visited_entries: 0,
            incomplete: false,
            incomplete_reason: None,
            skipped_managed_roots: 0,
            skipped_protected: 0,
            seen_candidates: BTreeSet::new(),
            candidates: Vec::new(),
            warnings: Vec::new(),
        };

        for root in &canonical_roots {
            if state.should_stop() {
                break;
            }
            state.walk_dir(root, 0);
        }

        state.candidates.sort_by(|a, b| a.path.cmp(&b.path));
        let total_bytes = state
            .candidates
            .iter()
            .filter_map(|c| c.bytes)
            .fold(0u64, u64::saturating_add);

        Ok(ManagedScanReport {
            version: SCAN_REPORT_VERSION,
            roots: canonical_roots
                .into_iter()
                .map(|p| p.display().to_string())
                .collect(),
            candidates: state.candidates,
            total_bytes,
            visited_entries: state.visited_entries,
            incomplete: state.incomplete,
            incomplete_reason: state.incomplete_reason,
            skipped_managed_roots: state.skipped_managed_roots,
            skipped_protected: state.skipped_protected,
            warnings: state.warnings,
        })
    }

    /// Build a digest-bound intake plan from explicit user-confirmed choices.
    pub fn build_intake_plan(
        &self,
        items: Vec<ManagedIntakeChoice>,
    ) -> Result<ManagedIntakePlan, ManagedError> {
        let mut plan = ManagedIntakePlan {
            version: INTAKE_PLAN_VERSION,
            generated_at: now().to_rfc3339_opts(SecondsFormat::Secs, true),
            items,
            integrity: None,
        };
        plan.integrity = Some(intake_plan_digest(&plan)?);
        Ok(plan)
    }

    /// Build a digest-bound intake plan directly from a scan report's recommendations.
    pub fn plan_from_scan(
        &self,
        report: &ManagedScanReport,
    ) -> Result<ManagedIntakePlan, ManagedError> {
        let items = report
            .candidates
            .iter()
            .map(|cand| ManagedIntakeChoice {
                path: cand.path.clone(),
                kind: cand.kind.clone(),
                tool: cand.tool.clone(),
                target_root: cand.target_root.clone(),
                action: cand.recommended_action,
            })
            .collect();
        self.build_intake_plan(items)
    }

    /// Atomically write an intake plan file outside configured managed roots.
    pub fn save_intake_plan(
        &self,
        plan: &ManagedIntakePlan,
        out: &Path,
    ) -> Result<(), ManagedError> {
        let config = self.config()?.effective;
        let platform = current_platform();
        if let Some(parent) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
            let canon_parent = canonicalize(parent)
                .map_err(|error| ManagedError::io(parent, "resolve plan output folder", error))?;
            for root in &config.roots {
                if let Some(root_path) = root.path.as_deref() {
                    if contains_path(root_path, &canon_parent, platform) {
                        return Err(invalid(
                            out,
                            "--out",
                            "intake plan file must be saved outside managed locations",
                            "choose an output path outside your managed folders",
                        ));
                    }
                }
            }
        }
        if let Ok((meta, is_link)) = fs_no_follow::metadata(out) {
            if is_link || meta.is_dir() {
                return Err(invalid(
                    out,
                    "--out",
                    "output path is a link or directory",
                    "choose a regular file path for --out",
                ));
            }
        }
        let bytes = serde_json::to_vec_pretty(plan).map_err(ManagedError::PlanEncoding)?;
        let temp = out.with_extension(format!("helm-intake-{}.tmp", std::process::id()));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|error| ManagedError::io(&temp, "create temporary intake plan", error))?;
        let write_result = (|| -> io::Result<()> {
            file.write_all(&bytes)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temp, out)
        })();
        if let Err(error) = write_result {
            let _ = fs::remove_file(&temp);
            return Err(ManagedError::io(out, "write intake plan", error));
        }
        Ok(())
    }

    /// Read and verify a digest-bound intake plan file from disk.
    pub fn load_intake_plan(&self, path: &Path) -> Result<ManagedIntakePlan, ManagedError> {
        let mut file =
            fs_no_follow::open_regular_file(path).map_err(|error| ManagedError::InvalidPlan {
                path: path.into(),
                reason: format!("could not read intake plan ({error})"),
            })?;
        let mut bytes = Vec::new();
        io::Read::by_ref(&mut file)
            .take(MAX_INTAKE_PLAN_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| ManagedError::io(path, "read intake plan", error))?;
        if bytes.len() > MAX_INTAKE_PLAN_BYTES {
            return Err(ManagedError::InvalidPlan {
                path: path.into(),
                reason: "intake plan file is too large".into(),
            });
        }
        let plan: ManagedIntakePlan =
            serde_json::from_slice(&bytes).map_err(|error| ManagedError::InvalidPlan {
                path: path.into(),
                reason: format!("invalid intake plan JSON: {error}"),
            })?;
        verify_intake_plan(&plan, path)?;
        Ok(plan)
    }

    /// Execute a reviewed intake plan via a caller-supplied queue opener (`helm-cli`).
    pub fn intake(
        &self,
        plan: ManagedIntakePlan,
        open_queue: impl FnOnce(&Path) -> Result<Arc<Engine>, ManagedError>,
        dry_run: bool,
    ) -> Result<ManagedIntakeReport, ManagedError> {
        let plan_path = self.dir.join(PORTABLE);
        verify_intake_plan(&plan, &plan_path)?;
        if dry_run {
            return self.execute_intake(plan, None, true);
        }
        let config_dir = canonicalize(&self.dir).map_err(|error| {
            ManagedError::io(&self.dir, "resolve configuration directory", error)
        })?;
        let needs_queue = plan.items.iter().any(|item| {
            matches!(
                item.action,
                ManagedIntakeAction::Move | ManagedIntakeAction::MoveAndLink
            )
        });
        let engine = if needs_queue {
            let (_, queue) = open_apply_queue(&config_dir, open_queue)?;
            Some(queue)
        } else {
            None
        };
        self.execute_intake(plan, engine, false)
    }

    /// Execute a reviewed intake plan inside an active workspace Operations queue.
    pub fn intake_in_workspace(
        &self,
        plan: ManagedIntakePlan,
        engine: Arc<Engine>,
        dry_run: bool,
    ) -> Result<ManagedIntakeReport, ManagedError> {
        let plan_path = self.dir.join(PORTABLE);
        verify_intake_plan(&plan, &plan_path)?;
        self.execute_intake(plan, if dry_run { None } else { Some(engine) }, dry_run)
    }

    fn execute_intake(
        &self,
        plan: ManagedIntakePlan,
        engine: Option<Arc<Engine>>,
        dry_run: bool,
    ) -> Result<ManagedIntakeReport, ManagedError> {
        let plan_id = plan.integrity.clone().unwrap_or_default();
        let config = self.config()?.effective;
        let platform = current_platform();
        let config_dir = canonicalize(&self.dir).unwrap_or_else(|_| self.dir.clone());
        let mut reserved_destinations: BTreeSet<PathBuf> = BTreeSet::new();
        let mut outcomes: Vec<Option<ManagedIntakeItemOutcome>> = vec![None; plan.items.len()];
        let mut planned_moves: Vec<PreparedIntakeMove> = Vec::new();
        let mut watch_indices: Vec<(usize, PathBuf, String)> = Vec::new();
        let mut planned_bytes = 0u64;

        for (index, item) in plan.items.iter().enumerate() {
            match item.action {
                ManagedIntakeAction::Skip => {
                    outcomes[index] = Some(ManagedIntakeItemOutcome {
                        path: item.path.clone(),
                        action: item.action,
                        status: ManagedIntakeItemStatus::Skipped,
                        destination: None,
                        link: None,
                        observed_root_id: None,
                        bytes: 0,
                        reason: Some("Skipped by user choice.".into()),
                    });
                }
                ManagedIntakeAction::WatchInPlace => {
                    match validate_source_dir(&item.path, &config, &config_dir, platform, false) {
                        Ok(canonical_source) => {
                            if dry_run {
                                outcomes[index] = Some(ManagedIntakeItemOutcome {
                                    path: item.path.clone(),
                                    action: item.action,
                                    status: ManagedIntakeItemStatus::WatchedInPlace,
                                    destination: None,
                                    link: None,
                                    observed_root_id: Some(planned_watch_id(
                                        &canonical_source,
                                        &config,
                                    )),
                                    bytes: 0,
                                    reason: Some(
                                        "Would record an observe-only managed location without moving files."
                                            .into(),
                                    ),
                                });
                            } else {
                                watch_indices.push((index, canonical_source, item.kind.clone()));
                            }
                        }
                        Err(reason) => {
                            outcomes[index] = Some(ManagedIntakeItemOutcome {
                                path: item.path.clone(),
                                action: item.action,
                                status: ManagedIntakeItemStatus::Failed,
                                destination: None,
                                link: None,
                                observed_root_id: None,
                                bytes: 0,
                                reason: Some(reason),
                            });
                        }
                    }
                }
                ManagedIntakeAction::Move | ManagedIntakeAction::MoveAndLink => {
                    match prepare_intake_move(
                        index,
                        item,
                        &config,
                        &config_dir,
                        platform,
                        &mut reserved_destinations,
                    ) {
                        Ok(prepared) => {
                            planned_bytes = planned_bytes.saturating_add(prepared.bytes);
                            if dry_run {
                                let status = if item.action == ManagedIntakeAction::MoveAndLink {
                                    ManagedIntakeItemStatus::MovedAndLinked
                                } else {
                                    ManagedIntakeItemStatus::Moved
                                };
                                outcomes[index] = Some(ManagedIntakeItemOutcome {
                                    path: item.path.clone(),
                                    action: item.action,
                                    status,
                                    destination: Some(prepared.destination.display().to_string()),
                                    link: (item.action == ManagedIntakeAction::MoveAndLink)
                                        .then(|| prepared.source.display().to_string()),
                                    observed_root_id: None,
                                    bytes: prepared.bytes,
                                    reason: None,
                                });
                            } else {
                                planned_moves.push(prepared);
                            }
                        }
                        Err(reason) => {
                            outcomes[index] = Some(ManagedIntakeItemOutcome {
                                path: item.path.clone(),
                                action: item.action,
                                status: ManagedIntakeItemStatus::Failed,
                                destination: None,
                                link: None,
                                observed_root_id: None,
                                bytes: 0,
                                reason: Some(reason),
                            });
                        }
                    }
                }
            }
        }

        if dry_run {
            let items = outcomes.into_iter().flatten().collect();
            return Ok(ManagedIntakeReport {
                plan_id,
                dry_run: true,
                job: None,
                moved_bytes: planned_bytes,
                items,
            });
        }

        // Apply WatchInPlace items first (adds observe-only roots without touching files).
        for (index, source_path, kind) in watch_indices {
            let item = &plan.items[index];
            match self.record_watch_in_place(&source_path, &kind, platform) {
                Ok(root_id) => {
                    outcomes[index] = Some(ManagedIntakeItemOutcome {
                        path: item.path.clone(),
                        action: item.action,
                        status: ManagedIntakeItemStatus::WatchedInPlace,
                        destination: None,
                        link: None,
                        observed_root_id: Some(root_id),
                        bytes: 0,
                        reason: None,
                    });
                }
                Err(error) => {
                    outcomes[index] = Some(ManagedIntakeItemOutcome {
                        path: item.path.clone(),
                        action: item.action,
                        status: ManagedIntakeItemStatus::Failed,
                        destination: None,
                        link: None,
                        observed_root_id: None,
                        bytes: 0,
                        reason: Some(error.to_string()),
                    });
                }
            }
        }

        let mut job_id = None;
        let mut moved_bytes = 0u64;

        if !planned_moves.is_empty() {
            let engine = engine.ok_or_else(|| {
                ManagedError::Quarantine("The operations queue is unavailable.".into())
            })?;
            let mut plan_items = Vec::with_capacity(planned_moves.len());
            let mut move_map: HashMap<VPath, PreparedIntakeMove> = HashMap::new();
            let mut pairs = Vec::with_capacity(planned_moves.len());

            for prepared in planned_moves {
                if let Err(reason) = ensure_bucket_dir(&prepared.root_path, &prepared.parent_dir) {
                    let idx = prepared.index;
                    outcomes[idx] = Some(ManagedIntakeItemOutcome {
                        path: plan.items[idx].path.clone(),
                        action: prepared.action,
                        status: ManagedIntakeItemStatus::Failed,
                        destination: None,
                        link: None,
                        observed_root_id: None,
                        bytes: 0,
                        reason: Some(reason),
                    });
                    continue;
                }
                plan_items.push(
                    PlanItem::move_entry(
                        prepared.from_vpath.clone(),
                        prepared.to_vpath.clone(),
                        prepared.bytes,
                    )
                    .as_directory(),
                );
                pairs.push((prepared.from_vpath.clone(), prepared.to_vpath.clone()));
                move_map.insert(prepared.from_vpath.clone(), prepared);
            }

            if !plan_items.is_empty() {
                let spec = JobSpec::new(
                    JobRequest::TransferPairs {
                        op: TransferOperation::Move,
                        pairs,
                    },
                    ConflictPolicy::Fail,
                )
                .with_error_policy(ErrorPolicy::Stop);

                let move_map = Arc::new(move_map);
                let worker_moves = Arc::clone(&move_map);
                let (send, receive) = mpsc::channel();
                let mut incarnation_seed = [0u8; 16];
                rand::rngs::SysRng
                    .try_fill_bytes(&mut incarnation_seed)
                    .map_err(|error| {
                        ManagedError::Quarantine(format!(
                            "Could not identify the managed queue. {error}"
                        ))
                    })?;

                let job = engine
                    .submit_reviewed_batch(
                        spec,
                        plan_items,
                        incarnation_seed,
                        move |context, plan_item| {
                            let Some(entry) = plan_item.source().and_then(|p| worker_moves.get(p))
                            else {
                                return Executed::Failed(VfsError::Io {
                                    message: "The reviewed intake item is missing.".into(),
                                });
                            };
                            let (executed, outcome) = execute_one_intake_move(context, entry);
                            let _ = send.send((entry.index, outcome));
                            executed
                        },
                    )
                    .map_err(|error| ManagedError::Quarantine(error.to_string()))?;

                let _state = engine.wait_terminal(job);
                job_id = Some(job);

                for (index, outcome) in receive.try_iter() {
                    if matches!(
                        outcome.status,
                        ManagedIntakeItemStatus::Moved | ManagedIntakeItemStatus::MovedAndLinked
                    ) {
                        moved_bytes = moved_bytes.saturating_add(outcome.bytes);
                    }
                    outcomes[index] = Some(outcome);
                }
            }
        }

        let items = outcomes
            .into_iter()
            .enumerate()
            .map(|(index, outcome)| {
                outcome.unwrap_or_else(|| ManagedIntakeItemOutcome {
                    path: plan.items[index].path.clone(),
                    action: plan.items[index].action,
                    status: ManagedIntakeItemStatus::Failed,
                    destination: None,
                    link: None,
                    observed_root_id: None,
                    bytes: 0,
                    reason: Some("The intake item did not finish.".into()),
                })
            })
            .collect();

        Ok(ManagedIntakeReport {
            plan_id,
            dry_run: false,
            job: job_id,
            moved_bytes,
            items,
        })
    }

    fn record_watch_in_place(
        &self,
        source_path: &Path,
        kind: &str,
        platform: Platform,
    ) -> Result<String, ManagedError> {
        let config = self.config()?.effective;
        for root in &config.roots {
            if let Some(root_path) = root.path.as_deref() {
                if contains_path(root_path, source_path, platform) {
                    return Ok(root.id.clone());
                }
            }
        }
        let id = planned_watch_id(source_path, &config);
        let edit = ManagedConfigEdit::AddLocation {
            draft: ManagedLocationDraft {
                id: id.clone(),
                mode: ManagedRootMode::Observe,
                path: source_path.display().to_string(),
                kind: None,
                kinds: Some(vec![kind.to_owned()]),
                layout: Some(ManagedRootLayout::Flat),
                retain_days: None,
                auto_quarantine: None,
                auto_purge: None,
                auto_configure_tools: false,
            },
        };
        self.edit_config(edit, false)?;
        Ok(id)
    }
}

struct PreparedIntakeMove {
    index: usize,
    raw_path: String,
    source: PathBuf,
    destination: PathBuf,
    root_path: PathBuf,
    parent_dir: PathBuf,
    from_vpath: VPath,
    to_vpath: VPath,
    kind: String,
    tool: Option<String>,
    action: ManagedIntakeAction,
    same_volume: bool,
    bytes: u64,
}

fn execute_one_intake_move(
    context: &helm_ops::ItemContext,
    entry: &PreparedIntakeMove,
) -> (Executed, ManagedIntakeItemOutcome) {
    // Re-check open files and confinement right before relocating.
    if let Err(reason) = walk_before_move(&entry.source) {
        let message = format!(
            "Cannot move {} while files are in use or unreadable ({reason}). Close the app using it or switch this folder to Watch in place.",
            entry.source.display()
        );
        return (
            Executed::Failed(VfsError::Io {
                message: message.clone(),
            }),
            ManagedIntakeItemOutcome {
                path: entry.raw_path.clone(),
                action: entry.action,
                status: ManagedIntakeItemStatus::Failed,
                destination: None,
                link: None,
                observed_root_id: None,
                bytes: 0,
                reason: Some(message),
            },
        );
    }

    let mut mutations = Vec::new();
    let mut rolled_back_on_error = false;

    if entry.same_volume {
        if let Err(error) = helm_platform::rename_no_replace(&entry.source, &entry.destination) {
            let message = format!(
                "Could not move {} to {}: {error}. Close any program holding files open in this folder or choose Watch in place.",
                entry.source.display(),
                entry.destination.display()
            );
            return (
                Executed::Failed(VfsError::Io {
                    message: message.clone(),
                }),
                ManagedIntakeItemOutcome {
                    path: entry.raw_path.clone(),
                    action: entry.action,
                    status: ManagedIntakeItemStatus::Failed,
                    destination: None,
                    link: None,
                    observed_root_id: None,
                    bytes: 0,
                    reason: Some(message),
                },
            );
        }
        let identity = match context
            .provider
            .capture_directory_relocation_identity(&entry.to_vpath)
            .and_then(|token| {
                RelocationIdentity::new(token).map_err(|error| VfsError::InvalidInput {
                    message: error.to_string(),
                })
            }) {
            Ok(identity) => identity,
            Err(error) => {
                let _ = helm_platform::rename_no_replace(&entry.destination, &entry.source);
                let message = format!("Could not record undo identity for moved folder: {error}");
                return (
                    Executed::Failed(error),
                    ManagedIntakeItemOutcome {
                        path: entry.raw_path.clone(),
                        action: entry.action,
                        status: ManagedIntakeItemStatus::Failed,
                        destination: None,
                        link: None,
                        observed_root_id: None,
                        bytes: 0,
                        reason: Some(message),
                    },
                );
            }
        };
        mutations.push(ItemMutation::Relocated {
            from: entry.from_vpath.clone(),
            to: entry.to_vpath.clone(),
            identity,
        });
        rolled_back_on_error = true;
    } else {
        if let Err(error) = copy_dir_no_follow(&entry.source, &entry.destination) {
            let _ = fs::remove_dir_all(&entry.destination);
            let message = format!(
                "Could not copy {} across drives to {}: {error}",
                entry.source.display(),
                entry.destination.display()
            );
            return (
                Executed::Failed(VfsError::Io {
                    message: message.clone(),
                }),
                ManagedIntakeItemOutcome {
                    path: entry.raw_path.clone(),
                    action: entry.action,
                    status: ManagedIntakeItemStatus::Failed,
                    destination: None,
                    link: None,
                    observed_root_id: None,
                    bytes: 0,
                    reason: Some(message),
                },
            );
        }
        if let Err(error) = fs::remove_dir_all(&entry.source) {
            let _ = fs::remove_dir_all(&entry.destination);
            let message = format!(
                "Copied folder but could not remove original {} ({error}); left original intact.",
                entry.source.display()
            );
            return (
                Executed::Failed(VfsError::Io {
                    message: message.clone(),
                }),
                ManagedIntakeItemOutcome {
                    path: entry.raw_path.clone(),
                    action: entry.action,
                    status: ManagedIntakeItemStatus::Failed,
                    destination: None,
                    link: None,
                    observed_root_id: None,
                    bytes: 0,
                    reason: Some(message),
                },
            );
        }
        mutations.push(ItemMutation::Irreversible {
            reason: "Cross-volume intake move copied data to another drive.".into(),
        });
    }

    // Write a valid .helm-lease.json into the relocated folder.
    let reason = match entry.tool.as_deref() {
        Some(tool) => format!("Moved from {} ({tool}) via Scan & Move", entry.raw_path),
        None => format!("Moved from {} via Scan & Move", entry.raw_path),
    };
    let lease_path = entry.destination.join(lease::FILE_NAME);
    let lease_write = (|| -> Result<(), String> {
        let lease_doc = Lease::for_folder(
            None,
            entry.kind.clone(),
            Some(reason),
            entry.destination.display().to_string(),
            now(),
        )
        .map_err(|error| error.to_string())?;
        let bytes = lease_doc.encode().map_err(|error| error.to_string())?;
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&lease_path)
            .map_err(|error| error.to_string())?;
        file.write_all(&bytes).map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())?;
        Ok(())
    })();

    if let Err(error) = lease_write {
        let _ = fs::remove_file(&lease_path);
        if rolled_back_on_error {
            let _ = helm_platform::rename_no_replace(&entry.destination, &entry.source);
        }
        let message = format!("Could not write folder note in destination: {error}");
        return (
            Executed::Failed(VfsError::Io {
                message: message.clone(),
            }),
            ManagedIntakeItemOutcome {
                path: entry.raw_path.clone(),
                action: entry.action,
                status: ManagedIntakeItemStatus::Failed,
                destination: None,
                link: None,
                observed_root_id: None,
                bytes: 0,
                reason: Some(message),
            },
        );
    }

    if entry.same_volume {
        let lease_vpath = match VPath::from_os_path(&lease_path) {
            Ok(v) => v,
            Err(error) => {
                let _ = fs::remove_file(&lease_path);
                let _ = helm_platform::rename_no_replace(&entry.destination, &entry.source);
                let message = format!("Invalid lease path: {error}");
                return (
                    Executed::Failed(VfsError::InvalidInput {
                        message: message.clone(),
                    }),
                    ManagedIntakeItemOutcome {
                        path: entry.raw_path.clone(),
                        action: entry.action,
                        status: ManagedIntakeItemStatus::Failed,
                        destination: None,
                        link: None,
                        observed_root_id: None,
                        bytes: 0,
                        reason: Some(message),
                    },
                );
            }
        };
        match context.provider.capture_mutation_proof(&lease_vpath) {
            Ok(proof) => mutations.push(ItemMutation::Created {
                target: lease_vpath,
                proof,
            }),
            Err(error) => {
                let _ = fs::remove_file(&lease_path);
                let _ = helm_platform::rename_no_replace(&entry.destination, &entry.source);
                let message = format!("Could not record undo proof for folder note: {error}");
                return (
                    Executed::Failed(error),
                    ManagedIntakeItemOutcome {
                        path: entry.raw_path.clone(),
                        action: entry.action,
                        status: ManagedIntakeItemStatus::Failed,
                        destination: None,
                        link: None,
                        observed_root_id: None,
                        bytes: 0,
                        reason: Some(message),
                    },
                );
            }
        }
    }

    // Create the directory link (NTFS junction on Windows, symlink on POSIX) for MoveAndLink.
    let link_created = if entry.action == ManagedIntakeAction::MoveAndLink {
        if let Err(error) = dir_link::create_dir_link(&entry.source, &entry.destination) {
            if rolled_back_on_error {
                let _ = fs::remove_file(&lease_path);
                let _ = helm_platform::rename_no_replace(&entry.destination, &entry.source);
            }
            let message = if rolled_back_on_error {
                format!(
                    "Could not create directory link at {}: {error}",
                    entry.source.display()
                )
            } else {
                format!(
                    "Moved folder to {}, but creating the directory link at {} failed: {error}",
                    entry.destination.display(),
                    entry.source.display()
                )
            };
            return (
                Executed::Failed(VfsError::Io {
                    message: message.clone(),
                }),
                ManagedIntakeItemOutcome {
                    path: entry.raw_path.clone(),
                    action: entry.action,
                    status: ManagedIntakeItemStatus::Failed,
                    destination: None,
                    link: None,
                    observed_root_id: None,
                    bytes: 0,
                    reason: Some(message),
                },
            );
        }
        if entry.same_volume {
            match context.provider.capture_mutation_proof(&entry.from_vpath) {
                Ok(proof) => mutations.push(ItemMutation::Created {
                    target: entry.from_vpath.clone(),
                    proof,
                }),
                Err(error) => {
                    let _ = dir_link::remove_dir_link(&entry.source);
                    let _ = fs::remove_file(&lease_path);
                    let _ = helm_platform::rename_no_replace(&entry.destination, &entry.source);
                    let message =
                        format!("Could not record undo proof for directory link: {error}");
                    return (
                        Executed::Failed(error),
                        ManagedIntakeItemOutcome {
                            path: entry.raw_path.clone(),
                            action: entry.action,
                            status: ManagedIntakeItemStatus::Failed,
                            destination: None,
                            link: None,
                            observed_root_id: None,
                            bytes: 0,
                            reason: Some(message),
                        },
                    );
                }
            }
        }
        Some(entry.source.display().to_string())
    } else {
        None
    };

    let status = if link_created.is_some() {
        ManagedIntakeItemStatus::MovedAndLinked
    } else {
        ManagedIntakeItemStatus::Moved
    };
    (
        Executed::Done {
            bytes: entry.bytes,
            mutations,
        },
        ManagedIntakeItemOutcome {
            path: entry.raw_path.clone(),
            action: entry.action,
            status,
            destination: Some(entry.destination.display().to_string()),
            link: link_created,
            observed_root_id: None,
            bytes: entry.bytes,
            reason: None,
        },
    )
}

fn prepare_intake_move(
    index: usize,
    item: &ManagedIntakeChoice,
    config: &Config,
    config_dir: &Path,
    platform: Platform,
    reserved: &mut BTreeSet<PathBuf>,
) -> Result<PreparedIntakeMove, String> {
    let source = validate_source_dir(&item.path, config, config_dir, platform, true)?;
    let walk = walk_before_move(&source).map_err(|reason| {
        format!(
            "Cannot move {} right now ({reason}). Close programs using it or choose Watch in place.",
            source.display()
        )
    })?;
    if !walk.confinement_issues.is_empty() {
        return Err(format!(
            "Refusing to move {}: {}",
            source.display(),
            walk.confinement_issues.join("; ")
        ));
    }

    let root = select_target_root(config, item.target_root.as_deref(), &item.kind)?;
    let root_path = root.path.as_deref().ok_or_else(|| {
        format!(
            "Managed location {:?} has no path on this machine.",
            root.id
        )
    })?;
    let parent_dir = root.allocation_dir(&item.kind).ok_or_else(|| {
        format!(
            "Managed location {:?} does not accept {:?} folders.",
            root.id, item.kind
        )
    })?;

    // Check bucket is not a link if it already exists.
    if parent_dir != root_path {
        if let Ok((meta, is_link)) = fs_no_follow::metadata(&parent_dir) {
            if is_link || !meta.is_dir() {
                return Err(format!(
                    "Refusing to use {} because it is a link or not a folder.",
                    parent_dir.display()
                ));
            }
        }
    }

    let same_volume = volumes_match(&source, root_path);
    let destination = pick_unique_destination(&parent_dir, &source, reserved);
    reserved.insert(destination.clone());

    let from_vpath = VPath::from_os_path(&source).map_err(|e| e.to_string())?;
    let to_vpath = VPath::from_os_path(&destination).map_err(|e| e.to_string())?;

    Ok(PreparedIntakeMove {
        index,
        raw_path: item.path.clone(),
        source,
        destination,
        root_path: root_path.to_path_buf(),
        parent_dir,
        from_vpath,
        to_vpath,
        kind: item.kind.clone(),
        tool: item.tool.clone(),
        action: item.action,
        same_volume,
        bytes: walk.bytes,
    })
}

fn ensure_bucket_dir(root_path: &Path, bucket: &Path) -> Result<(), String> {
    if bucket == root_path {
        return Ok(());
    }
    match fs::create_dir(bucket) {
        Ok(()) => {
            sync_directory(root_path).map_err(|error| error.to_string())?;
            Ok(())
        }
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            let (meta, is_link) = fs_no_follow::metadata(bucket).map_err(|e| e.to_string())?;
            if is_link || !meta.is_dir() {
                return Err(format!(
                    "Refusing to place files in {}: it is a link or not a folder.",
                    bucket.display()
                ));
            }
            Ok(())
        }
        Err(error) => Err(format!(
            "Could not create kind folder {}: {error}",
            bucket.display()
        )),
    }
}

fn validate_source_dir(
    raw_path: &str,
    config: &Config,
    config_dir: &Path,
    platform: Platform,
    refuse_inside_managed: bool,
) -> Result<PathBuf, String> {
    let path = Path::new(raw_path);
    let (meta, is_link) = fs_no_follow::metadata(path)
        .map_err(|error| format!("Could not inspect {raw_path:?}: {error}"))?;
    if is_link {
        return Err(format!(
            "Refusing to act on link {raw_path:?}; only real folders can be moved or adopted."
        ));
    }
    if !meta.is_dir() {
        return Err(format!("{raw_path:?} is not a folder."));
    }
    let canonical = canonicalize(path).map_err(|error| error.to_string())?;
    if contains_path(config_dir, &canonical, platform)
        || contains_path(&canonical, config_dir, platform)
    {
        return Err("Refusing to move Helm's own configuration directory.".into());
    }
    if let Some(pattern) = matches_never_touch(&canonical, &config.never_touch) {
        return Err(format!(
            "Protected by policy.never_touch pattern {pattern:?}."
        ));
    }
    if refuse_inside_managed {
        for root in &config.roots {
            if let Some(root_path) = root.path.as_deref() {
                let canon_root =
                    canonicalize(root_path).unwrap_or_else(|_| root_path.to_path_buf());
                if contains_path(&canon_root, &canonical, platform)
                    || contains_path(&canonical, &canon_root, platform)
                {
                    return Err(format!(
                        "{raw_path:?} overlaps existing managed location {:?}.",
                        root.id
                    ));
                }
            }
        }
    }
    Ok(canonical)
}

fn select_target_root<'a>(
    config: &'a Config,
    requested: Option<&str>,
    kind: &str,
) -> Result<&'a EffectiveRoot, String> {
    if let Some(id) = requested {
        let Some(root) = config.roots.iter().find(|r| r.id == id) else {
            return Err(format!("Unknown managed location {id:?}."));
        };
        if root.mode != ManagedRootMode::Allocate {
            return Err(format!("Managed location {id:?} is observe-only."));
        }
        if root.path.is_none() {
            return Err(format!(
                "Managed location {id:?} has no path on this machine."
            ));
        }
        if !root.accepts_kind(kind) {
            return Err(format!(
                "Managed location {id:?} does not accept {kind:?} folders."
            ));
        }
        return Ok(root);
    }
    config
        .roots
        .iter()
        .find(|r| r.mode == ManagedRootMode::Allocate && r.path.is_some() && r.accepts_kind(kind))
        .ok_or_else(|| {
            format!(
                "No active managed location accepts {kind:?} folders. Create a unified root first."
            )
        })
}

fn pick_unique_destination(
    parent_dir: &Path,
    source: &Path,
    reserved: &BTreeSet<PathBuf>,
) -> PathBuf {
    let leaf = source
        .file_name()
        .and_then(|s| s.to_str())
        .map(slug)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "folder".into());
    let parent_prefix = source
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        .map(slug)
        .filter(|s| !s.is_empty());
    let base = match parent_prefix {
        Some(prefix) => format!("{prefix}-{leaf}"),
        None => leaf,
    };
    let first = parent_dir.join(&base);
    if !reserved.contains(&first) && fs_no_follow::metadata(&first).is_err() {
        return first;
    }
    for n in 2..10_000u32 {
        let candidate = parent_dir.join(format!("{base}-{n}"));
        if !reserved.contains(&candidate) && fs_no_follow::metadata(&candidate).is_err() {
            return candidate;
        }
    }
    parent_dir.join(format!("{base}-{}", now().timestamp_millis()))
}

fn planned_watch_id(source: &Path, config: &Config) -> String {
    let leaf = source
        .file_name()
        .and_then(|s| s.to_str())
        .map(slug)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "folder".into());
    let base = format!("watch-{leaf}");
    if !config.roots.iter().any(|r| r.id == base) {
        return base;
    }
    for n in 2..10_000u32 {
        let candidate = format!("{base}-{n}");
        if !config.roots.iter().any(|r| r.id == candidate) {
            return candidate;
        }
    }
    format!("{base}-{}", now().timestamp())
}

fn intake_plan_digest(plan: &ManagedIntakePlan) -> Result<String, ManagedError> {
    let mut body = serde_json::to_value(plan).map_err(ManagedError::PlanEncoding)?;
    if let Some(fields) = body.as_object_mut() {
        fields.remove("integrity");
    }
    body.sort_all_objects();
    let mut hasher = blake3::Hasher::new();
    serde_json::to_writer(&mut hasher, &body).map_err(ManagedError::PlanEncoding)?;
    Ok(format!("blake3:{}", hasher.finalize().to_hex()))
}

fn verify_intake_plan(plan: &ManagedIntakePlan, path: &Path) -> Result<(), ManagedError> {
    if plan.version != INTAKE_PLAN_VERSION {
        return Err(ManagedError::InvalidPlan {
            path: path.into(),
            reason: format!("unsupported intake plan version {}", plan.version),
        });
    }
    let Some(recorded) = plan.integrity.as_deref() else {
        return Err(ManagedError::InvalidPlan {
            path: path.into(),
            reason: "intake plan is missing its integrity digest".into(),
        });
    };
    let expected = intake_plan_digest(plan)?;
    if recorded != expected {
        return Err(ManagedError::InvalidPlan {
            path: path.into(),
            reason: "intake plan integrity digest does not match its contents".into(),
        });
    }
    Ok(())
}

struct ScanState<'a> {
    config: &'a Config,
    explicit_target: Option<&'a EffectiveRoot>,
    platform: Platform,
    config_dir: PathBuf,
    managed_root_paths: Vec<PathBuf>,
    include_scratch: bool,
    max_depth: u32,
    max_entries: u64,
    cancel: &'a AtomicBool,
    visited_entries: u64,
    incomplete: bool,
    incomplete_reason: Option<String>,
    skipped_managed_roots: u64,
    skipped_protected: u64,
    seen_candidates: BTreeSet<PathBuf>,
    candidates: Vec<ManagedScanCandidate>,
    warnings: Vec<String>,
}

impl ScanState<'_> {
    fn should_stop(&mut self) -> bool {
        if self.incomplete {
            return true;
        }
        if self.cancel.load(Ordering::Relaxed) {
            self.incomplete = true;
            self.incomplete_reason = Some("Scan was cancelled.".into());
            return true;
        }
        if self.visited_entries >= self.max_entries {
            self.incomplete = true;
            self.incomplete_reason = Some(format!(
                "Scan reached the entry limit ({} entries).",
                self.max_entries
            ));
            return true;
        }
        false
    }

    fn is_inside_managed_root(&self, path: &Path) -> bool {
        self.managed_root_paths
            .iter()
            .any(|root| contains_path(root, path, self.platform))
    }

    fn walk_dir(&mut self, dir: &Path, depth: u32) {
        if self.should_stop() {
            return;
        }
        if self.is_inside_managed_root(dir) {
            self.skipped_managed_roots += 1;
            return;
        }
        if contains_path(&self.config_dir, dir, self.platform) {
            return;
        }
        if matches_never_touch(dir, &self.config.never_touch).is_some() {
            self.skipped_protected += 1;
            return;
        }

        // Detect profile-declared advisory folders anchored at `dir`.
        self.detect_profile_folders(dir);
        if self.should_stop() {
            return;
        }

        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(error) => {
                self.warnings
                    .push(format!("Could not read {}: {error}", dir.display()));
                return;
            }
        };

        let mut children = Vec::new();
        for entry in entries {
            if self.should_stop() {
                return;
            }
            self.visited_entries += 1;
            match entry {
                Ok(entry) => children.push(entry.path()),
                Err(error) => self.warnings.push(format!(
                    "Could not inspect an entry in {}: {error}",
                    dir.display()
                )),
            }
        }
        children.sort_unstable();

        for child in children {
            if self.should_stop() {
                return;
            }
            let Some(name) = child.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name == ".git" || name == ".helm-quarantine" {
                continue;
            }
            let Ok((meta, is_link)) = fs_no_follow::metadata(&child) else {
                continue;
            };
            if is_link || !meta.is_dir() {
                continue;
            }
            if self.seen_candidates.contains(&child) {
                continue;
            }
            if self.is_inside_managed_root(&child) {
                self.skipped_managed_roots += 1;
                continue;
            }
            if matches_never_touch(&child, &self.config.never_touch).is_some() {
                self.skipped_protected += 1;
                continue;
            }
            if name.eq_ignore_ascii_case("node_modules") {
                // Profile folders inside node_modules (e.g. .vite, .pnpm) were
                // already checked at the repo root. Skip deep node_modules walks.
                continue;
            }

            if self.include_scratch && is_scratch_folder_name(name) {
                let kind = if name.eq_ignore_ascii_case("scratch")
                    || name.eq_ignore_ascii_case("_scratch")
                {
                    "scratch"
                } else {
                    "tmp"
                };
                self.record_candidate(&child, kind, None);
                continue;
            }

            if depth < self.max_depth {
                self.walk_dir(&child, depth + 1);
            }
        }
    }

    fn detect_profile_folders(&mut self, repo_dir: &Path) {
        let profiles: Vec<&Profile> = self.config.profile_catalog.values().collect();
        for profile in profiles {
            if self.should_stop() {
                return;
            }
            if profile.data.detect.is_empty() || profile.data.folder.is_empty() {
                continue;
            }
            let detected = profile.data.detect.iter().any(|marker| {
                let marker_path = repo_dir.join(marker);
                matches!(
                    fs_no_follow::metadata(&marker_path),
                    Ok((meta, false)) if meta.is_file()
                )
            });
            if !detected {
                continue;
            }
            for label in &profile.data.folder {
                if self.should_stop() {
                    return;
                }
                let candidate_path = repo_dir.join(&label.path);
                if !path_has_no_links_between(repo_dir, &candidate_path) {
                    continue;
                }
                let Ok((meta, is_link)) = fs_no_follow::metadata(&candidate_path) else {
                    continue;
                };
                if is_link || !meta.is_dir() {
                    continue;
                }
                if self.is_inside_managed_root(&candidate_path) {
                    self.skipped_managed_roots += 1;
                    continue;
                }
                if matches_never_touch(&candidate_path, &self.config.never_touch).is_some() {
                    self.skipped_protected += 1;
                    continue;
                }
                self.record_candidate(&candidate_path, &label.kind, Some(profile));
            }
        }
    }

    fn record_candidate(&mut self, path: &Path, kind: &str, profile: Option<&Profile>) {
        if !self.seen_candidates.insert(path.to_path_buf()) {
            return;
        }
        let bytes = self.measure_dir_bytes(path);
        let target_root = self.explicit_target.or_else(|| {
            self.config.roots.iter().find(|r| {
                r.mode == ManagedRootMode::Allocate && r.path.is_some() && r.accepts_kind(kind)
            })
        });

        let same_volume = target_root
            .and_then(|r| r.path.as_deref())
            .is_some_and(|root_path| volumes_match(path, root_path));

        let dirty_git = path.join(".git").exists() && {
            let walk = walk_candidate(path);
            check_git(path, &walk).map_or(true, |issues| !issues.is_empty())
        };

        let env_redirect_active = profile.is_some_and(|p| {
            !p.data.env.is_empty()
                && self.config.sessions.auto_env
                && self.config.profiles.contains(&p.data.id)
                && self.config.sessions.caches.is_some()
        });

        let (recommended_action, cross_volume_warning, reason) = if target_root.is_none() {
            (
                ManagedIntakeAction::WatchInPlace,
                false,
                format!(
                    "No active managed location accepts {kind:?} folders yet; watch in place or add an allocate root."
                ),
            )
        } else if dirty_git {
            (
                ManagedIntakeAction::WatchInPlace,
                false,
                "Contains a Git worktree with local changes; watching in place avoids disturbing Git."
                    .into(),
            )
        } else if !same_volume && kind == "cache" {
            (
                ManagedIntakeAction::WatchInPlace,
                true,
                "On a different drive from your managed location; watch in place by default to avoid copying large caches across drives."
                    .into(),
            )
        } else if profile.is_some() && kind == "cache" && !env_redirect_active {
            (
                ManagedIntakeAction::MoveAndLink,
                !same_volume,
                "Move into your managed location and leave a directory link here so builds keep working without changing project settings."
                    .into(),
            )
        } else {
            let tool_note = profile
                .map(|p| format!("{} output", p.data.id))
                .unwrap_or_else(|| format!("{kind} folder"));
            (
                ManagedIntakeAction::Move,
                !same_volume,
                format!("Move this {tool_note} cleanly into your managed location with Undo."),
            )
        };

        self.candidates.push(ManagedScanCandidate {
            path: path.display().to_string(),
            kind: kind.to_owned(),
            tool: profile.map(|p| p.data.id.clone()),
            bytes,
            target_root: target_root.map(|r| r.id.clone()),
            recommended_action,
            reason,
            same_volume,
            cross_volume_warning,
        });
    }

    fn measure_dir_bytes(&mut self, root: &Path) -> Option<u64> {
        let mut total = 0u64;
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            if self.should_stop() {
                return None;
            }
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                if self.should_stop() {
                    return None;
                }
                self.visited_entries += 1;
                let path = entry.path();
                let Ok((meta, is_link)) = fs_no_follow::metadata(&path) else {
                    continue;
                };
                if is_link {
                    continue;
                }
                if meta.is_dir() {
                    stack.push(path);
                } else if meta.is_file() {
                    total = total.saturating_add(meta.len());
                }
            }
        }
        Some(total)
    }
}

fn path_has_no_links_between(base: &Path, full: &Path) -> bool {
    let Ok(rel) = full.strip_prefix(base) else {
        return false;
    };
    let mut cur = base.to_path_buf();
    for comp in rel.components() {
        cur.push(comp);
        match fs_no_follow::metadata(&cur) {
            Ok((_, false)) => {}
            _ => return false,
        }
    }
    true
}

fn matches_never_touch<'a>(path: &Path, patterns: &'a [String]) -> Option<&'a str> {
    let name: Vec<char> = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
        .chars()
        .collect();
    patterns.iter().find_map(|pattern| {
        let pat: Vec<char> = pattern.to_lowercase().chars().collect();
        glob_match(&pat, &name).then_some(pattern.as_str())
    })
}

fn is_scratch_folder_name(name: &str) -> bool {
    SCRATCH_NAMES
        .iter()
        .any(|candidate| name.eq_ignore_ascii_case(candidate))
}

fn volumes_match(left: &Path, right: &Path) -> bool {
    let Some(left_id) = super::capture_folder_identity(left) else {
        return false;
    };
    let Some(right_id) = super::capture_folder_identity(right) else {
        return false;
    };
    let (left_vol, _) = FolderIdentity::hex_keys(&left_id);
    let (right_vol, _) = FolderIdentity::hex_keys(&right_id);
    left_vol == right_vol
}

fn copy_dir_no_follow(src: &Path, dst: &Path) -> io::Result<()> {
    fs::create_dir(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let child_src = entry.path();
        let child_dst = dst.join(entry.file_name());
        let (meta, is_link) = fs_no_follow::metadata(&child_src)?;
        if is_link {
            return Err(io::Error::other(format!(
                "refusing to copy link inside {}",
                child_src.display()
            )));
        }
        if meta.is_dir() {
            copy_dir_no_follow(&child_src, &child_dst)?;
        } else if meta.is_file() {
            fs::copy(&child_src, &child_dst)?;
        }
    }
    Ok(())
}
