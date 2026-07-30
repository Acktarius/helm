//! Queue directory resolution at the desktop boundary (tasks 2.2 / 2.3).
//!
//! Attach behaviour is covered in `engine_attach.rs`. These tests prove path
//! policy and the failure-path hook on [`ShellState`].

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use helm_api::{Query, QueryResult};
use helm_desktop::queue_dir::QUEUE_DIR_ENV;
use helm_desktop::ShellState;
use tempfile::TempDir;

/// Env mutations are process-global; serialize every test in this file.
static ENV_LOCK: Mutex<()> = Mutex::new(());

fn restore(key: &str, previous: Option<std::ffi::OsString>) {
    match previous {
        Some(value) => std::env::set_var(key, value),
        None => std::env::remove_var(key),
    }
}

fn workspace_fixture() -> TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("a.txt"), b"a").expect("write");
    dir
}

fn open_with_queue_env(root: &Path, queue: Option<&Path>) -> ShellState {
    let previous = std::env::var_os(QUEUE_DIR_ENV);
    match queue {
        Some(path) => std::env::set_var(QUEUE_DIR_ENV, path),
        None => std::env::remove_var(QUEUE_DIR_ENV),
    }
    let state = ShellState::open(root).expect("shell must open for navigation");
    restore(QUEUE_DIR_ENV, previous);
    state
}

/// Scenario: platform default is used when `HELM_QUEUE_DIR` is unset.
#[cfg(target_os = "linux")]
#[test]
fn desktop_uses_platform_queue_child_by_default() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let fixture = workspace_fixture();
    let xdg = tempfile::tempdir().expect("xdg");
    let previous_queue = std::env::var_os(QUEUE_DIR_ENV);
    let previous_xdg = std::env::var_os("XDG_DATA_HOME");
    std::env::remove_var(QUEUE_DIR_ENV);
    std::env::set_var("XDG_DATA_HOME", xdg.path());

    let expected = helm_platform::paths::default_queue_dir().expect("default");
    let state = ShellState::open(fixture.path()).expect("open");

    assert_eq!(
        state.queue_dir().map(Path::to_path_buf),
        Some(expected.clone()),
        "shell must record the platform queue child"
    );
    assert!(
        expected.is_dir(),
        "default queue directory must have been created"
    );
    assert!(
        state.queue_error().is_none(),
        "a creatable default must not surface a queue error"
    );

    restore(QUEUE_DIR_ENV, previous_queue);
    restore("XDG_DATA_HOME", previous_xdg);
}

/// Scenario: environment override wins.
#[test]
fn desktop_honours_helm_queue_dir_override() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let fixture = workspace_fixture();
    let queue = tempfile::tempdir().expect("queue");
    let override_path = queue.path().to_path_buf();

    let state = open_with_queue_env(fixture.path(), Some(&override_path));

    assert_eq!(
        state.queue_dir().map(Path::to_path_buf),
        Some(override_path.clone())
    );
    let platform_default = helm_platform::paths::default_queue_dir().expect("default");
    assert_ne!(
        state.queue_dir().map(Path::to_path_buf),
        Some(platform_default),
        "override must not also open the platform default"
    );
    assert!(state.queue_error().is_none());
    assert!(
        state.writes_available(),
        "a prepared override queue must attach an engine"
    );
}

/// Scenario: an unusable queue directory does not crash the window.
#[test]
fn unusable_queue_dir_opens_shell_with_error_and_no_write_claim() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let fixture = workspace_fixture();
    let parent = tempfile::tempdir().expect("parent");
    // A regular file cannot be a queue directory — create_dir_all fails.
    let bogus = parent.path().join("not-a-directory");
    std::fs::write(&bogus, b"x").expect("write file where a dir is needed");

    let state = open_with_queue_env(fixture.path(), Some(&bogus));

    // Navigation shell still opens.
    let snapshot = state.with_workspace(|ws, reg, km| {
        helm_core::handle_query(Some(ws), reg, km, Query::Workspace).expect("query")
    });
    match snapshot {
        QueryResult::Workspace(ws) => {
            assert!(!ws.left.tabs.is_empty(), "left pane must open");
            assert!(!ws.right.tabs.is_empty(), "right pane must open");
        }
        other => panic!("expected a workspace snapshot, got {other:?}"),
    }

    let err = state
        .queue_error()
        .expect("an unusable queue must surface an actionable error");
    assert!(
        err.contains("not-a-directory") || err.contains(&bogus.display().to_string()),
        "queue error must identify the location, got: {err}"
    );
    assert!(
        state.queue_dir().is_none(),
        "failed prepare must not claim a usable queue dir"
    );
    assert!(
        !state.writes_available(),
        "shell must not claim write commands are available when the queue failed"
    );
}

/// Empty `HELM_QUEUE_DIR` falls through to the platform default (not an empty path).
#[cfg(target_os = "linux")]
#[test]
fn empty_override_falls_through_to_platform_default() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let fixture = workspace_fixture();
    let xdg = tempfile::tempdir().expect("xdg");
    let previous_queue = std::env::var_os(QUEUE_DIR_ENV);
    let previous_xdg = std::env::var_os("XDG_DATA_HOME");
    std::env::set_var(QUEUE_DIR_ENV, "");
    std::env::set_var("XDG_DATA_HOME", xdg.path());

    let expected = xdg.path().join("helm").join("queue");
    let state = ShellState::open(fixture.path()).expect("open");
    assert_eq!(state.queue_dir().map(PathBuf::from), Some(expected));

    restore(QUEUE_DIR_ENV, previous_queue);
    restore("XDG_DATA_HOME", previous_xdg);
}
