//! This slice is a navigator. Nothing it can do touches a byte on disk.
//!
//! The `file-panel` capability puts it plainly: shipping inert controls that
//! look live is worse than shipping none, because a user who believes F5
//! copied something has lost data they think they have.
//!
//! Task 7.1 anticipated write bindings that "resolve in core but reach no
//! engine", and for one phase the reality was blunter than that: there were
//! no write commands in the registry at all, so the chords resolved to
//! `Unbound`.
//!
//! **That is no longer the shape of it.** Phase 3A-ii built the operation
//! engine, registered `file.copy`, `file.move`, `file.rename`, `file.mkdir`
//! and `file.delete_permanent`, and bound them at their Total Commander
//! chords. The assertions below moved with it: from "unbound" to "bound,
//! resolvable, and refused at the bridge".
//!
//! # What is still being waited for
//!
//! The **queue UI, in Phase 3B** — not the engine, which exists and is driven
//! daily through `helm-cli`. There is no progress strip and no way to show a
//! job parked on a conflict it cannot ask about, and a window that starts
//! modifying the disk while displaying none of it is worse than one that
//! declines to start: a parked job looks exactly like a finished one when
//! nothing draws either. So the shell refuses, `helm_desktop::bridge::
//! refuse_writes` is where it refuses, and this file is where lifting the
//! refusal has to be noticed.
//!
//! `F8` and `Delete` stay unbound for an unrelated reason that outlives 3B:
//! to a TC user they mean *delete to the recycle bin*, and there is no
//! recycle bin.
//!
//! # These tests go through the shell's guard, and that is not incidental
//!
//! An earlier version of the refusal assertion called
//! `helm_core::handle_command` directly, because `bridge` was a private
//! module. It passed — but what it observed was *core* rejecting a command
//! given no arguments, not the shell refusing anything. Emptying
//! `refuse_writes` entirely left every test in this package green. The guard
//! is public now for exactly that reason, and the tests below invoke it.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeMap;
use std::path::Path;

use helm_api::{Category, ChordResolution, Command, Query, QueryResult};
use helm_desktop::{bridge::refuse_writes, ShellState};
use tempfile::TempDir;

/// Every §7.1 chord a Total Commander user would reach for to change
/// something, plus the plain destructive keys.
const WRITE_CHORDS: &[&str] = &[
    "F5",           // copy
    "F6",           // move
    "F7",           // mkdir
    "F8",           // delete
    "Shift+F4",     // new file
    "Shift+F6",     // inline rename
    "Delete",       // delete
    "Shift+Delete", // permanent delete
];

fn shell() -> (ShellState, TempDir) {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(dir.path().join("subdir")).expect("mkdir");
    std::fs::write(dir.path().join("subdir").join("nested.txt"), b"nested").expect("write");
    std::fs::write(dir.path().join("a.txt"), b"alpha").expect("write");
    std::fs::write(dir.path().join("b.txt"), b"beta").expect("write");
    let state = ShellState::open(dir.path()).expect("open");
    (state, dir)
}

/// Name → contents for every file in the tree, so the comparison is over what
/// the bytes *are*, not merely over how many files exist. A command that
/// truncated a file without removing it would pass a name-only check.
fn tree_contents(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).expect("read_dir") {
            let entry = entry.expect("entry");
            let path = entry.path();
            let rel = path
                .strip_prefix(root)
                .expect("under root")
                .to_string_lossy()
                .into_owned();
            if entry.file_type().expect("file type").is_dir() {
                out.insert(format!("{rel}/"), Vec::new());
                stack.push(path);
            } else {
                out.insert(rel, std::fs::read(&path).expect("read"));
            }
        }
    }
    out
}

fn resolve(state: &ShellState, chord: &str) -> ChordResolution {
    let result = state.with_workspace(|ws, reg, km| {
        helm_core::handle_query(
            Some(ws),
            reg,
            km,
            Query::ResolveChord {
                sequence: vec![chord.to_owned()],
            },
        )
    });
    match result {
        Ok(QueryResult::ChordResolution(resolution)) => resolution,
        // A chord the grammar rejects is also "not a write command", which is
        // the property under test.
        Err(_) => ChordResolution::Unbound,
        Ok(other) => panic!("expected a chord resolution, got {other:?}"),
    }
}

/// The transition this test's own failure message asked for.
///
/// It used to assert every write chord was `Unbound`, and said that when
/// Phase 3A-ii landed a write command it must change to "asserting the
/// operation is guarded, rather than being deleted". That is what it now
/// does.
///
/// The chords resolve, because core has the commands and the keymap binds
/// them. The *shell* refuses to dispatch them — and the refusal asserted here
/// is the shell's own [`refuse_writes`], not core's. That distinction is the
/// whole value of the test: the previous version dispatched through
/// `helm_core::handle_command` with null arguments and asserted the result
/// was an error, which it was — because `file.copy` with nothing selected
/// fails in core whether or not the shell guards anything at all.
#[test]
fn write_chords_resolve_in_core_and_are_refused_by_the_shell() {
    let (state, _dir) = shell();

    // No recycle bin, so these two mean nothing anywhere.
    for chord in ["F8", "Delete"] {
        assert_eq!(
            resolve(&state, chord),
            ChordResolution::Unbound,
            "{chord} means *delete to the recycle bin* to a TC user, and there \
             is none"
        );
    }

    for chord in ["F5", "F6", "Shift+F6", "F7", "Shift+Delete"] {
        let ChordResolution::Command { id, args } = resolve(&state, chord) else {
            panic!("{chord} must resolve in core now that the engine exists");
        };

        let refused = state.with_workspace(|_ws, reg, _km| {
            refuse_writes(
                reg,
                &Command::Execute {
                    id: id.clone(),
                    args: args.clone(),
                },
            )
        });
        let Err(error) = refused else {
            panic!("{chord} (`{id}`) must not reach an engine from this shell");
        };
        // The refusal has to be the shell's policy rather than any error that
        // happened to be produced, or the assertion above is satisfied by a
        // typo in the command id.
        assert_eq!(
            error.kind,
            helm_api::ApiErrorKind::CommandNotWired,
            "{chord} (`{id}`) must be refused by the shell's own guard, got {error:?}"
        );
        assert!(
            error.reason.contains("Phase 3B"),
            "the refusal must say what is still missing, got {:?}",
            error.reason
        );
    }
}

/// The guard covers the registry, not a list someone remembered to update.
///
/// The five chords above are the ones a Total Commander user reaches for; a
/// command registered next month with no binding at all is the one nobody
/// tests. So the property is stated over whatever the registry currently
/// holds: **every** command core reports as a file operation is refused by
/// this shell, and every command that is not one is let through.
///
/// The second half is what keeps the first from being satisfied by a guard
/// that refuses everything — which would pass a "nothing writes" test
/// perfectly while making the window inert.
#[test]
fn the_shell_refuses_exactly_the_registry_commands_that_write() {
    let (state, _dir) = shell();

    let commands = match state.with_workspace(|ws, reg, km| {
        helm_core::handle_query(Some(ws), reg, km, Query::Commands { query: None })
            .expect("command list")
    }) {
        QueryResult::Commands(commands) => commands,
        other => panic!("expected the command list, got {other:?}"),
    };

    let mut refused = 0usize;
    let mut allowed = 0usize;
    for info in &commands {
        let outcome = state.with_workspace(|_ws, reg, _km| {
            refuse_writes(
                reg,
                &Command::Execute {
                    id: info.id.clone(),
                    args: serde_json::Value::Null,
                },
            )
        });
        if info.category == Category::File {
            assert!(
                outcome.is_err(),
                "`{}` is a file operation and the shell must refuse it",
                info.id
            );
            refused += 1;
        } else {
            assert!(
                outcome.is_ok(),
                "`{}` only reads, and a navigator that refuses navigation is not a \
                 navigator: {outcome:?}",
                info.id
            );
            allowed += 1;
        }
    }

    // Both floors, because either one alone is passable by a guard that has
    // stopped discriminating. Derived from the registry rather than asserted
    // as counts, so adding a command does not trip them.
    assert!(
        refused > 0,
        "no command was refused — the registry has no file operations, which \
         means this test proves nothing about the guard"
    );
    assert!(
        allowed > refused,
        "only {allowed} of {} commands were let through; a guard that refuses \
         everything passes a no-write test and ships an inert window",
        commands.len()
    );
}

/// The job surface is refused too — and nothing was checking it.
///
/// `Command::Execute` is not the only door to the engine. `SubmitJob` *is* the
/// engine's front door: it queues an operation directly, without a command id
/// or a registry lookup, so every assertion above about categories and
/// spellings passes straight over it. The other four steer a job that is
/// already running.
///
/// Measured, and the reason this test exists: flipping that arm of
/// `refuse_writes` from `true` to `false` left **all 46 tests in this package
/// green**. A shell that queued real copies would have shipped with the suite
/// reporting success.
///
/// Built from wire JSON rather than typed constructors because that is what
/// crosses the bridge — a frontend sends serialised commands, and a payload
/// that no longer deserialises is a contract change this file should notice.
///
/// Exhaustiveness is the compiler's job, not this list's: `refuse_writes`
/// matches every `Command` variant with no wildcard arm, so a new job
/// command is a build error asking what to do about it. What this pins is the
/// answer given to the job commands that exist.
#[test]
fn the_shell_refuses_every_job_surface_command() {
    let (state, _dir) = shell();

    for wire in [
        r#"{"SubmitJob":{"submission":{"Mkdir":{"path":"/a"}},"conflict":"Fail"}}"#,
        r#"{"PauseJob":{"job":1}}"#,
        r#"{"ResumeJob":{"job":1}}"#,
        r#"{"ResumeRecovered":{"job":1}}"#,
        r#"{"CancelJob":{"job":1}}"#,
        r#"{"ResolveConflict":{"job":1,"decision":"Skip"}}"#,
    ] {
        let command: Command = serde_json::from_str(wire)
            .unwrap_or_else(|err| panic!("{wire} must deserialise: {err}"));

        let outcome = state.with_workspace(|_ws, reg, _km| refuse_writes(reg, &command));
        let Err(error) = outcome else {
            panic!("{wire} must not reach the engine from this shell");
        };
        assert_eq!(
            error.kind,
            helm_api::ApiErrorKind::CommandNotWired,
            "{wire} must be refused by the shell's own guard, got {error:?}"
        );
        assert!(
            error.reason.contains("Phase 3B"),
            "the refusal must say what is still missing, got {:?}",
            error.reason
        );
    }
}

/// What the shell did with one command.
#[derive(Debug, PartialEq, Eq)]
enum Dispatched {
    /// The guard refused it and core never saw it.
    RefusedByTheShell,
    /// The guard allowed it through and core accepted it.
    Executed,
    /// The guard allowed it through and core rejected it.
    RejectedByCore,
}

/// Drive one command the way `bridge::dispatch_command` drives it: the
/// shell's own guard first, core's dispatch only if the guard allows it.
///
/// The two tests below used to call `helm_core::handle_command` directly,
/// which meant that whatever they proved, it was not about *this shell* —
/// they bypassed the only thing standing between a keystroke and a copy.
fn dispatch_as_the_shell_does(state: &ShellState, command: Command) -> Dispatched {
    state.with_workspace_mut(|workspace, registry| {
        if refuse_writes(registry, &command).is_err() {
            return Dispatched::RefusedByTheShell;
        }
        if helm_core::handle_command(workspace, registry, command).is_ok() {
            Dispatched::Executed
        } else {
            Dispatched::RejectedByCore
        }
    })
}

/// Task 7.2: driving every write chord through the shell changes nothing on
/// disk — and the reason it changes nothing is the guard.
///
/// The tree is compared by name **and content**, before and after, including
/// nested files — a command that truncated something without removing it
/// would slip past a name-only comparison.
///
/// # Why the refusal count is asserted and not just the tree
///
/// The tree comparison alone is **not** evidence about the guard, and it is
/// worth being exact about why, because this is the kind of claim an audit
/// will read. Measured against this fixture: with the guard removed entirely,
/// `file.copy`, `file.move` and `file.delete_permanent` fail with
/// `NothingChosen` (they take `NoArgs`, so null arguments deserialize fine —
/// the selection is simply empty while the enumeration has not landed), and
/// `file.mkdir` with *valid* arguments fails with `NoEngine`, because
/// `ShellState::open` never calls `attach_engine`. So the disk survives for
/// three reasons stacked on top of each other, and only one of them is this
/// shell's policy. The other two evaporate the moment Phase 3B attaches an
/// engine — which is exactly when this test would otherwise stop proving
/// anything, silently, at the moment it matters most.
///
/// Counting the refusals fixes that: it is the one assertion here that fails
/// if the guard stops guarding, and it is true for the reason it says.
#[test]
fn pressing_every_write_chord_is_refused_and_leaves_the_tree_byte_identical() {
    let (state, dir) = shell();
    let before = tree_contents(dir.path());
    assert!(
        before.len() >= 4,
        "the fixture must have something to lose: {before:?}"
    );

    let mut bound = 0usize;
    let mut refused = 0usize;
    for chord in WRITE_CHORDS {
        // Exactly what the shell does with a resolution — nothing, unless it
        // is a command.
        if let ChordResolution::Command { id, args } = resolve(&state, chord) {
            bound += 1;
            if dispatch_as_the_shell_does(&state, Command::Execute { id, args })
                == Dispatched::RefusedByTheShell
            {
                refused += 1;
            }
        }
    }

    // Derived from the keymap rather than written down, so binding a sixth
    // write chord raises the bar instead of slipping under it.
    assert!(
        bound > 0,
        "no write chord resolved to a command — the keymap binds none of \
         {WRITE_CHORDS:?}, and this test would pass without dispatching anything"
    );
    assert_eq!(
        refused, bound,
        "all {bound} bound write chords must be refused by the shell's guard; \
         only {refused} were"
    );

    assert_eq!(
        tree_contents(dir.path()),
        before,
        "no write chord may change a byte in the tree"
    );
}

/// Everything the shell will actually dispatch is safe to run against a real
/// directory.
///
/// The broader form of the same promise: not "the keys we thought of are
/// harmless" but "nothing the shell lets through can write". This runs the
/// entire registry — whatever is in it — through the shell's own path, and
/// then checks the disk.
///
/// # What this does and does not prove
///
/// Stated precisely, because an audit will read it. Every command the guard
/// **refuses** never reaches core here, so this test says nothing about what
/// those would do if they ran — that is deliberate, and it is
/// [`the_shell_refuses_exactly_the_registry_commands_that_write`]'s job to
/// pin which commands land in that set. What this one covers is the
/// complement: the ~28 commands the shell *does* dispatch, executed for real
/// against a real directory, none of which may touch a byte.
///
/// Arguments are deliberately null. The previous comment here claimed "a
/// command needing them fails, which is itself proof it did nothing", and
/// that was wrong on the facts: most navigation and view commands take
/// `NoArgs` and genuinely execute, which is why the floor below is meaningful
/// rather than vacuous.
#[test]
fn dispatching_every_registered_command_leaves_the_tree_byte_identical() {
    let (state, dir) = shell();
    let before = tree_contents(dir.path());

    let ids = match state.with_workspace(|ws, reg, km| {
        helm_core::handle_query(Some(ws), reg, km, Query::Commands { query: None })
            .expect("command list")
    }) {
        QueryResult::Commands(commands) => commands,
        other => panic!("expected the command list, got {other:?}"),
    };
    assert!(!ids.is_empty(), "the registry must not be empty");

    let mut executed = 0usize;
    let mut refused = 0usize;
    for info in &ids {
        match dispatch_as_the_shell_does(
            &state,
            Command::Execute {
                id: info.id.clone(),
                args: serde_json::Value::Null,
            },
        ) {
            Dispatched::Executed => executed += 1,
            Dispatched::RefusedByTheShell => refused += 1,
            Dispatched::RejectedByCore => {}
        }
    }

    // Without this the test could pass by having run nothing at all — a
    // registry that failed to build, or every command rejecting its empty
    // arguments, would leave the tree untouched for entirely the wrong
    // reason. 20 of 33 execute today; the floor is set below that so ordinary
    // additions do not trip it, but a collapse would.
    assert!(
        executed >= 10,
        "only {executed} of {} commands actually executed — the tree being unchanged \
         proves nothing if nothing ran",
        ids.len()
    );
    // And the guard was genuinely in the path rather than merely imported:
    // the registry has file operations, so some of them must have been
    // stopped before core saw them.
    assert!(
        refused > 0,
        "nothing was refused, so this ran core's whole registry with no guard in \
         the way — which is what it used to do"
    );

    assert_eq!(
        tree_contents(dir.path()),
        before,
        "no command the shell dispatches may change a byte in the tree — {executed} of {} \
         executed, {refused} refused",
        ids.len()
    );
}
