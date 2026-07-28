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
#[tauri::command]
pub fn dispatch_command(state: State<'_, ShellState>, command: Command) -> BridgeResult<()> {
    refuse_writes(&command)?;
    state.with_workspace_mut(|workspace, registry| {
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
fn refuse_writes(command: &Command) -> BridgeResult<()> {
    let blocked = match command {
        Command::SubmitJob { .. }
        | Command::PauseJob { .. }
        | Command::ResumeJob { .. }
        | Command::CancelJob { .. }
        | Command::ResolveConflict { .. } => true,
        Command::Execute { id, .. } => id.starts_with("file."),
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
}
