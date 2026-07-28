//! This slice is a navigator. Nothing it can do touches a byte on disk.
//!
//! The `file-panel` capability puts it plainly: shipping inert controls that
//! look live is worse than shipping none, because a user who believes F5
//! copied something has lost data they think they have.
//!
//! Task 7.1 anticipated write bindings that "resolve in core but reach no
//! engine". The reality is better and worth stating precisely: **there are no
//! write commands in the registry at all**, so the chords resolve to
//! `Unbound`. An unbound key cannot be mistaken for a working one, and the
//! frontend deliberately does not swallow it — it reaches the browser like
//! any other unhandled key.
//!
//! These tests will need revisiting the moment Phase 3A-ii registers a copy
//! command: at that point the assertion changes from "unbound" to "bound and
//! guarded", and this file is where that transition is noticed.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeMap;
use std::path::Path;

use helm_api::{ChordResolution, Command, Query, QueryResult};
use helm_desktop::ShellState;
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
/// them. The *shell* refuses to dispatch them — see `bridge::refuse_writes` —
/// and what is missing is the queue UI, not the engine. `F8` and `Delete`
/// stay unbound for a different reason entirely: there is no recycle bin.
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
        let ChordResolution::Command { id, .. } = resolve(&state, chord) else {
            panic!("{chord} must resolve in core now that the engine exists");
        };
        assert!(id.starts_with("file."), "{chord} resolved to `{id}`");

        // …and the bridge refuses it.
        let refused = state.with_workspace_mut(|ws, reg| {
            helm_core::handle_command(
                ws,
                reg,
                Command::Execute {
                    id: id.clone(),
                    args: serde_json::json!(null),
                },
            )
        });
        assert!(
            refused.is_err(),
            "{chord} (`{id}`) must not reach an engine from this shell"
        );
    }
}

/// Task 7.2: driving every write chord changes nothing on disk.
///
/// The tree is compared by name **and content**, before and after, including
/// nested files — a command that truncated something without removing it
/// would slip past a name-only comparison.
#[test]
fn pressing_every_write_chord_leaves_the_tree_byte_identical() {
    let (state, dir) = shell();
    let before = tree_contents(dir.path());
    assert!(
        before.len() >= 4,
        "the fixture must have something to lose: {before:?}"
    );

    for chord in WRITE_CHORDS {
        let resolution = resolve(&state, chord);
        // Exactly what the shell does with a resolution — nothing, unless it
        // is a command.
        if let ChordResolution::Command { id, args } = resolution {
            let _ = state.with_workspace_mut(|ws, reg| {
                helm_core::handle_command(ws, reg, Command::Execute { id, args })
            });
        }
    }

    assert_eq!(
        tree_contents(dir.path()),
        before,
        "no write chord may change a byte in the tree"
    );
}

/// Every command the registry *does* expose is safe to run against a real
/// directory.
///
/// The stronger form of the same promise: not "the keys we thought of are
/// harmless" but "nothing reachable at all can write". This runs the entire
/// registry — whatever is in it — and then checks the disk.
#[test]
fn executing_every_registered_command_leaves_the_tree_byte_identical() {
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
    for info in &ids {
        // Arguments are not supplied: a command needing them fails, which is
        // itself proof it did nothing.
        let outcome = state.with_workspace_mut(|ws, reg| {
            helm_core::handle_command(
                ws,
                reg,
                Command::Execute {
                    id: info.id.clone(),
                    args: serde_json::Value::Null,
                },
            )
        });
        if outcome.is_ok() {
            executed += 1;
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

    assert_eq!(
        tree_contents(dir.path()),
        before,
        "no command in the registry may change a byte in the tree — {executed} of {} \
         commands executed successfully",
        ids.len()
    );
}
