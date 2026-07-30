//! The IPC bridge: the only place the rendering layer meets the core.
//!
//! # Everything here forwards, and nothing here decides
//!
//! Each entry point below takes a `helm-api` value, hands it to
//! `handle_command` or `handle_query`, and returns what came back. There is
//! no key mapping, no sorting, no filtering, no path manipulation, and no
//! caching. If a behaviour belongs to a file manager, it belongs below this
//! line.
//!
//! That is a requirement rather than a preference. R9 — whether WebKitGTK can
//! composite a virtualized list at 60 fps on Linux — is still open, and the
//! escape hatch if it cannot is "the same frontend in a different shell".
//! That hatch stays cheap only while the frontend talks to the core API
//! instead of to Tauri, which means everything Tauri-shaped has to fit in
//! this one file. The moment product logic leaks in here, swapping the shell
//! stops being a configuration change and becomes a rewrite.
//!
//! # Why the payloads are plain
//!
//! This shell shares an address space with core, so it *could* pass a handle
//! or a callback across the boundary and everything would work. It would also
//! silently foreclose the remote-core topology (ADR-0004) while every test
//! stayed green. So the wire carries what a socket could carry, and no more:
//! `Command`, `Query`, `QueryResult` and `ApiError` are the same plain,
//! schema-guarded types a remote consumer would receive.

use helm_api::{ApiError, Command, Query, QueryResult};
use helm_core::{Category, Registry, Workspace};
use tauri::State;

use crate::state::ShellState;

/// Result shape every bridge entry point returns.
///
/// `Result<T, ApiError>` rather than a bare `T`: Tauri serialises `Err` into
/// a rejected promise, so a core refusal arrives at the frontend as a failure
/// it must handle rather than as an empty success it might render — carrying
/// `target`, `reason` and `action` intact.
pub type BridgeResult<T> = Result<T, ApiError>;

/// Dispatch one [`Command`] against the workspace.
///
/// Refuses anything that would modify the filesystem. See [`refuse_writes`].
///
/// `Option<QueryResult>` because that is what core answers: `SubmitJob` names
/// the job it queued ([`QueryResult::JobQueued`]) and every other command
/// answers nothing. In *this* shell it is always `None` today — `refuse_writes`
/// blocks the one command that could produce a value, and that refusal stays
/// until the queue UI exists (Phase 3B). The value is forwarded rather than
/// discarded anyway: a bridge typed `BridgeResult<()>` would say the shell can
/// never learn a job id, which is a claim about the API and not about this
/// shell's current policy.
#[tauri::command]
pub fn dispatch_command(
    state: State<'_, ShellState>,
    command: Command,
) -> BridgeResult<Option<QueryResult>> {
    state.with_workspace_mut(|workspace, registry| {
        refuse_writes(registry, &command)?;
        helm_core::handle_command(workspace, registry, command)
    })
}

/// This shell is a navigator, and the refusal is structural.
///
/// The engine exists now, the commands are registered, and the keys are bound
/// — so the only thing standing between a keystroke and a copy is this
/// function. What is missing is the *queue UI*, which is Phase 3B: there is no
/// progress strip, and no way to show a job that has stopped waiting for an
/// answer about a conflict. A window that starts modifying the disk while
/// displaying none of it is worse than one that declines to start, and a
/// parked job looks exactly like a finished one when nothing draws either.
///
/// Enforced here rather than by the frontend choosing not to send: a guard the
/// caller can decline to apply is not a guard.
///
/// # Why it asks the registry instead of reading the id
///
/// This used to be `id.starts_with("file.")`, and that was a guard over a
/// *naming convention*. It happened to be exact — the five writing commands
/// are the five `file.*` ids — but nothing made it stay exact: a write
/// registered as `archive.pack` would have walked straight through, and a
/// read-only `file.preview` would have been refused for its spelling. Neither
/// mistake announces itself, and the first one loses data.
///
/// So the question asked is the one the registry can actually answer:
/// [`Category::File`] is documented as "file operations that go through the
/// operation queue", it is the same field the palette groups by and the API
/// snapshot pins, and it is set at registration beside the handler that
/// submits the job. A command still has to declare itself honestly — but it
/// declares itself to the whole system rather than to this one `starts_with`,
/// and `crates/helm-core`'s catalog tests are where that declaration is
/// policed.
///
/// Reading a field the registry publishes is not the bridge deciding
/// something: the decision (*is this a file operation?*) was made in core, and
/// the only policy here is this shell's own "not until there is a queue UI".
///
/// # Public so that it can be falsified
///
/// A guard nothing can reach is a guard nothing can check. This was private,
/// and the consequence was measurable: emptying its body left every test in
/// this package green, because the one test that claimed to cover it
/// (`tests/no_write_path.rs`) could only reach `helm_core::handle_command`
/// and was in fact observing *core* refuse a command with no arguments.
///
/// # Errors
///
/// [`helm_api::ApiErrorKind::CommandNotWired`] for anything that would modify
/// the filesystem.
pub fn refuse_writes(registry: &Registry<Workspace>, command: &Command) -> BridgeResult<()> {
    let blocked = match command {
        Command::SubmitJob { .. }
        | Command::PauseJob { .. }
        | Command::ResumeJob { .. }
        | Command::ResumeRecovered { .. }
        | Command::CancelJob { .. }
        | Command::ResolveConflict { .. } => true,
        Command::Execute { id, .. } => registry
            .enumerate()
            .iter()
            .any(|meta| meta.id.as_str() == id && meta.category == Category::File),
        Command::Navigate { .. } | Command::SetSort { .. } | Command::SetFilter { .. } => false,
    };
    if !blocked {
        return Ok(());
    }
    Err(ApiError {
        kind: helm_api::ApiErrorKind::CommandNotWired,
        target: None,
        reason: "this shell is a navigator: file operations are refused until \
                 the queue UI exists (Phase 3B)"
            .to_owned(),
        action: Some("drive the operation queue with helm-cli for now".to_owned()),
    })
}

/// Answer one [`Query`] against the workspace.
#[tauri::command]
pub fn run_query(state: State<'_, ShellState>, query: Query) -> BridgeResult<QueryResult> {
    state.with_workspace(|workspace, registry, keymap| {
        helm_core::handle_query(Some(workspace), registry, keymap, query)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// This module's own source, embedded at compile time.
    ///
    /// Reading our own source to assert a structural property is unusual, and
    /// it is the only thing that can express "this layer forwards and does
    /// not decide". A reviewer can enforce that today and forget in six
    /// months; a test cannot forget. Asserting behaviour instead cannot
    /// distinguish "forwarded correctly" from "reimplemented correctly", and
    /// it is the second that quietly costs the escape hatch.
    ///
    /// `include_str!` rather than `std::fs::read_to_string(file!())`: the
    /// latter resolves against the test's working directory, which is the
    /// package root under `cargo test` and the workspace root under some
    /// runners — so it failed for a reason that had nothing to do with the
    /// property being tested. A compile-time include cannot be wrong about
    /// where the file is, and cannot silently read a stale copy.
    const SOURCE: &str = include_str!("bridge.rs");

    fn bridge_code() -> String {
        let source = SOURCE;

        // The executable half only. The doc comments above discuss exactly
        // the words being searched for, and a comment naming a hazard is not
        // the hazard; everything from `mod tests` down is this machinery.
        let code: String = source
            .lines()
            .filter(|line| {
                let trimmed = line.trim_start();
                !trimmed.starts_with("//!")
                    && !trimmed.starts_with("///")
                    && !trimmed.starts_with("//")
            })
            .collect::<Vec<_>>()
            .join("\n");
        code.split_once("mod tests")
            .map_or(code.clone(), |(before, _)| before.to_owned())
    }

    /// The bridge implements no product behaviour. Each of these would be a
    /// decision made *above* the API and therefore lost when the shell is
    /// swapped — which is the whole cost of R9's escape hatch.
    #[test]
    fn the_bridge_implements_no_product_behaviour() {
        let code = bridge_code();
        for forbidden in [
            "KeyCode",
            "keycode",
            ".sort",
            "sort_by",
            ".filter(",
            "PathBuf",
            "Path::new",
            "to_lowercase",
            "chars()",
        ] {
            assert!(
                !code.contains(forbidden),
                "the bridge must forward, not decide — found {forbidden:?} in its body.\n\
                 If the behaviour is needed, it belongs in helm-core behind the API, or the \
                 shell stops being swappable."
            );
        }
    }

    /// Every entry point reaches core's dispatch, so none can quietly grow
    /// into a second implementation of something core already does.
    #[test]
    fn every_entry_point_forwards_to_core_dispatch() {
        let code = bridge_code();
        let entry_points = code.matches("#[tauri::command]").count();
        assert!(entry_points > 0, "the bridge must expose something");

        let forwards = code.matches("helm_core::handle_").count();
        assert_eq!(
            forwards, entry_points,
            "each of the {entry_points} bridge entry points must forward to exactly one \
             helm_core::handle_* call; found {forwards}"
        );
    }

    /// The write guard cannot be skipped by adding a second command path.
    ///
    /// `refuse_writes` is only a guard where it is actually called, and the
    /// hazard is a *new* entry point — a second `#[tauri::command]` reaching
    /// `handle_command` without it — rather than someone deleting the call
    /// from the one that exists. Counting the two against each other catches
    /// the addition, which is the version nobody reviews as a security change.
    ///
    /// The definition is subtracted rather than matched around, so it holds
    /// whether or not rustfmt keeps the signature on one line.
    #[test]
    fn no_entry_point_reaches_the_command_path_without_the_guard() {
        let code = bridge_code();
        let dispatches = code.matches("helm_core::handle_command").count();
        assert!(dispatches > 0, "the bridge must dispatch something");

        let mentions = code.matches("refuse_writes(").count();
        let definitions = code.matches("fn refuse_writes").count();
        assert_eq!(definitions, 1, "there must be exactly one guard to call");
        assert_eq!(
            mentions - definitions,
            dispatches,
            "every path to helm_core::handle_command must be guarded by refuse_writes; \
             {dispatches} dispatch(es) but {} guarded call(s)",
            mentions - definitions
        );
    }

    /// The bridge is the *only* module in the crate that reaches the command
    /// path.
    ///
    /// [`no_entry_point_reaches_the_command_path_without_the_guard`] counts
    /// dispatches against guarded calls — but it counts them in *this file*,
    /// and `#[tauri::command]` is an attribute any module can wear.
    /// `acceptance.rs` already wears it twice, for reasons that have nothing
    /// to do with the workspace. A third one, in a module that test cannot
    /// see, would be a second command path with no guard on it, and the
    /// sibling test would go on passing: it would still find one dispatch and
    /// one `refuse_writes` here.
    ///
    /// So the property is stated over the whole crate. Two doors are checked
    /// because a write needs either: `helm_core::handle_command`, and the
    /// `&mut Workspace` that `with_workspace_mut` is the crate's only source
    /// of. Together with the sibling test — every dispatch *here* is guarded —
    /// this is what makes "guarded in `bridge.rs`" mean "guarded".
    ///
    /// Rooted at `CARGO_MANIFEST_DIR` because the working directory differs
    /// between `cargo test` and some runners, and the tree is *walked* —
    /// subdirectories included — so that a module added tomorrow is covered
    /// without anyone remembering to add it here, which is the entire failure
    /// mode being guarded against.
    ///
    /// The recursion is not hypothetical tidiness. This scan was a
    /// single-level `read_dir` first, and `src/queue/second_door.rs`
    /// containing `helm_core::handle_command` passed it — while `src/queue/`
    /// is precisely the directory Phase 3B's queue UI creates, which is the
    /// same phase that lifts the refusal this test protects.
    #[test]
    fn the_bridge_is_the_only_module_that_reaches_the_command_path() {
        let src = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src"));
        let mut offenders = Vec::new();
        let mut modules = 0usize;
        let mut saw_bridge = false;

        // Stack rather than recursion, mirroring `tree_contents` in
        // `tests/no_write_path.rs`.
        let mut stack = vec![src.to_path_buf()];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).expect("the crate must have a src directory") {
                let entry = entry.expect("readable directory entry");
                let path = entry.path();
                if entry.file_type().expect("file type").is_dir() {
                    stack.push(path);
                    continue;
                }
                if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
                    continue;
                }

                // Named relative to `src/`, so an offender in a subdirectory
                // is reported as `queue/second_door.rs` rather than by a bare
                // file name that could be any of several.
                let name = path
                    .strip_prefix(src)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .into_owned();
                modules += 1;
                if name == "bridge.rs" {
                    saw_bridge = true;
                    continue;
                }

                let text = std::fs::read_to_string(&path).expect("readable module");
                let code: String = text
                    .lines()
                    .filter(|line| {
                        let trimmed = line.trim_start();
                        !trimmed.starts_with("//!")
                            && !trimmed.starts_with("///")
                            && !trimmed.starts_with("//")
                    })
                    .collect::<Vec<_>>()
                    .join("\n");

                // `.with_workspace_mut(` rather than the bare name: `state.rs`
                // *defines* it, and a definition is not a door.
                for door in ["helm_core::handle_command", ".with_workspace_mut("] {
                    if code.contains(door) {
                        offenders.push(format!("{name} reaches `{door}`"));
                    }
                }
            }
        }

        // Without these the test would pass just as happily against a scan
        // that read nothing at all.
        assert!(
            saw_bridge,
            "the scan never found bridge.rs — it read {}",
            src.display()
        );
        assert!(
            modules > 1,
            "the crate has more than one module; the scan found {modules}"
        );
        assert!(
            offenders.is_empty(),
            "only the bridge may reach core's command path, because only the bridge \
             applies refuse_writes: {offenders:?}"
        );
    }

    /// The guard is about what a command *does*, not what it is spelled.
    ///
    /// Both halves matter and they fail in opposite directions. A write
    /// registered outside the `file.` prefix is the one that loses data, and
    /// the old `id.starts_with("file.")` rule would have let it through; a
    /// read-only command that happens to be named `file.something` would have
    /// been refused for no reason, which is the failure that gets "fixed" by
    /// weakening the guard.
    ///
    /// Registered against a fresh [`Registry`] rather than the real catalog on
    /// purpose: the real catalog cannot express either mistake today, so a
    /// test using it would pass without ever exercising the property.
    #[test]
    fn the_guard_asks_what_a_command_does_not_what_it_is_called() {
        use helm_core::{CommandId, CommandMeta, NoArgs};

        let mut registry = Registry::<Workspace>::new();
        registry
            .register_meta(CommandMeta::new::<NoArgs>(
                CommandId::new("archive.pack"),
                "Pack Selection",
                Category::File,
                None,
            ))
            .expect("register");
        registry
            .register_meta(CommandMeta::new::<NoArgs>(
                CommandId::new("file.preview"),
                "Preview",
                Category::Navigation,
                None,
            ))
            .expect("register");

        let execute = |id: &str| Command::Execute {
            id: id.to_owned(),
            args: serde_json::Value::Null,
        };

        assert!(
            refuse_writes(&registry, &execute("archive.pack")).is_err(),
            "a file operation registered outside the `file.` prefix must still be refused — \
             that is the whole reason this stopped reading the id"
        );
        assert!(
            refuse_writes(&registry, &execute("file.preview")).is_ok(),
            "a command that only reads must not be refused for its spelling"
        );
    }
}
