//! Store-path isolation for this crate's tests (F40).
//!
//! # The race this exists to end
//!
//! `ShellState::open` reads two ambient paths from the environment —
//! `HELM_QUEUE_DIR` and `HELM_SETTINGS_FILE` — falling back to the platform
//! data directory for each one that is unset. The tests in a binary run in
//! parallel threads and `std::env` is process-global, so an open is reading
//! whatever the environment says at that instant, whoever set it.
//!
//! There were two locks: `settings_file::ENV_LOCK` and a second one declared
//! inside `app`'s test module. Two tests holding *different* locks are not
//! serialised at all. Worse, the most common helper of all — `open_app` —
//! held neither, so it raced everything: one test points `HELM_QUEUE_DIR` at a
//! fixture whose `queue.jsonl` is a *directory* (deliberately, to prove the
//! failure path), and any `open_app` running concurrently picked that up and
//! came back with no engine attached. Measured before this change: one failing
//! run in twelve, on tests that never touch the environment themselves.
//!
//! # The shape
//!
//! One process-wide lock — [`helm_testkit::env::env_lock`], the same one
//! `helm-desktop` uses — held only across the open, plus per-call paths so no
//! two shells in a binary can ever be looking at the same queue. The lock is
//! reentrant per thread so a test that brackets its own environment change can
//! still call these helpers inside that bracket.

use std::ops::{Deref, DerefMut};
use std::path::Path;

use helm_testkit::env::{env_lock, scoped_var};
use tempfile::TempDir;

use crate::app::App;
use crate::queue_dir::QUEUE_DIR_ENV;
use crate::settings_file::SETTINGS_FILE_ENV;
use crate::ShellState;

/// An [`App`] whose shell's ambient stores live in a tempdir it owns.
///
/// Derefs both ways, so it stands in for an `App` at every call site that had
/// one before — which is the point: converting the suite must not touch a
/// single assertion.
///
/// Field order is load-bearing. Rust drops struct fields in declaration order,
/// so the app (and the queue engine inside it) is gone before the directory
/// its journal lives in is removed.
pub(crate) struct IsolatedApp {
    app: App,
    _stores: TempDir,
}

impl Deref for IsolatedApp {
    type Target = App;

    fn deref(&self) -> &App {
        &self.app
    }
}

impl DerefMut for IsolatedApp {
    fn deref_mut(&mut self) -> &mut App {
        &mut self.app
    }
}

/// Open an app on `root` with a private queue directory and settings file.
pub(crate) fn open_isolated_app(root: &Path) -> IsolatedApp {
    open_inner(root, None, None)
}

/// Open an app on `root` against a caller-supplied queue directory.
///
/// For the tests that seed a journal, break one on purpose, or read jobs back
/// out of it. The settings file is still private.
pub(crate) fn open_isolated_app_with_queue(root: &Path, queue: &Path) -> IsolatedApp {
    open_inner(root, Some(queue), None)
}

/// Open an app with exact settings text at its private settings path.
pub(crate) fn open_isolated_app_with_settings(root: &Path, settings_source: &str) -> IsolatedApp {
    open_inner(root, None, Some(settings_source))
}

fn open_inner(root: &Path, queue: Option<&Path>, settings_source: Option<&str>) -> IsolatedApp {
    let stores = tempfile::tempdir().expect("store tempdir");
    let private_queue = stores.path().join("queue");
    let settings = stores.path().join("settings.toml");
    if let Some(source) = settings_source {
        std::fs::write(&settings, source).expect("write isolated settings fixture");
    }

    let guard = env_lock();
    let _queue_var = scoped_var(
        QUEUE_DIR_ENV,
        Some(queue.unwrap_or(&private_queue).as_os_str()),
    );
    // A path that does not exist: the shipped defaults, which is what a clean
    // checkout gives on every machine — never the developer's real
    // settings.toml.
    let _settings_var = scoped_var(SETTINGS_FILE_ENV, Some(settings.as_os_str()));
    let shell = ShellState::open(root).expect("open");
    drop(_settings_var);
    drop(_queue_var);
    drop(guard);

    IsolatedApp {
        app: App::new(shell),
        _stores: stores,
    }
}

#[cfg(test)]
mod tests {
    /// Structural: this module is the only place in the crate's *tests* that
    /// constructs a shell.
    ///
    /// F40 was not a bug in any one test — it was a helper (`open_app`) that
    /// opened with no lock and no overrides, used by tests that had no idea
    /// they were touching the environment at all. Nothing in the suite could
    /// have caught it: the tests that failed were the innocent ones, they
    /// failed intermittently, and they named a cursor index rather than a
    /// queue directory. Only a structural rule keeps that from coming back.
    ///
    /// Production code is exempt by construction: the scan starts at each
    /// file's first `#[cfg(test)]` marker, so `main.rs`'s real open and the
    /// `state.rs` implementation are never looked at.
    ///
    /// The rule is a ban on the token `::open` rather than on one spelling of
    /// the call. `helm-desktop`'s equivalent guard was first written as a
    /// literal match and a review walked past it four different ways in as
    /// many minutes — an alias import, a qualified path, extra spacing, and a
    /// function-pointer binding. Whitespace is stripped before matching, so a
    /// call broken across lines is caught too.
    #[test]
    fn only_test_support_opens_a_shell_in_tests() {
        let src = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src"));
        let helper = src.join("test_support.rs");
        // Assembled from parts so the search is not an offender in its own scan.
        let needle = concat!("::", "open");
        // The one sanctioned continuation: `open_isolated_app` and
        // `open_isolated_app_with_queue` are this module's own API. Anything
        // else spelled `::open…` gets a shell without pinning its stores.
        let sanctioned = "_isolated";

        let mut offenders = Vec::new();
        let mut scanned = 0usize;
        let mut saw_helper = false;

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
                if path == helper {
                    saw_helper = true;
                    continue;
                }

                scanned += 1;
                let text = std::fs::read_to_string(&path).expect("readable module");
                // Test regions only — everything from the first `#[cfg(test)]`
                // on. What production does with its own environment is
                // production's business.
                let Some(marker) = text.find("#[cfg(test)]") else {
                    continue;
                };
                let dense = code_only(&text[marker..]);
                let mut hits: Vec<String> = Vec::new();
                let mut rest = dense.as_str();
                while let Some(at) = rest.find(needle) {
                    let after = &rest[at + needle.len()..];
                    if !after.starts_with(sanctioned) {
                        hits.push(format!(
                            "{needle}{}",
                            after.chars().take(24).collect::<String>()
                        ));
                    }
                    rest = &rest[at + needle.len()..];
                }
                if !hits.is_empty() {
                    offenders.push(format!(
                        "{}: {hits:?}",
                        path.strip_prefix(src).unwrap_or(&path).display()
                    ));
                }
            }
        }

        assert!(
            saw_helper,
            "the scan never found src/test_support.rs under {}",
            src.display()
        );
        assert!(
            scanned > 1,
            "the crate has more than one module; found {scanned}"
        );
        assert!(
            offenders.is_empty(),
            "these modules construct a shell inside a test region instead of going through \
             `test_support`, which pins the queue directory and settings file per call under \
             the one process-wide environment lock. An unpinned open races every other test \
             in the binary and writes the developer's real ~/.local/share/helm/queue (F40). \
             Found: {offenders:?}"
        );
    }

    /// Source with comments, string literals and whitespace removed.
    ///
    /// Comments and string literals both discuss the token being searched for
    /// — this module's own doc comments do it repeatedly — and a mention is
    /// not a call. Whitespace removal makes the scan indifferent to spacing
    /// and to a call split across lines.
    fn code_only(text: &str) -> String {
        let chars: Vec<char> = text.chars().collect();
        let mut out = String::with_capacity(chars.len());
        let (mut index, mut line_comment, mut block_comment, mut string) = (0, false, false, false);

        while index < chars.len() {
            let here = chars[index];
            let next = chars.get(index + 1).copied();
            if line_comment {
                if here == '\n' {
                    line_comment = false;
                }
                index += 1;
            } else if block_comment {
                if here == '*' && next == Some('/') {
                    block_comment = false;
                    index += 2;
                } else {
                    index += 1;
                }
            } else if string {
                if here == '\\' {
                    index += 2;
                } else {
                    if here == '"' {
                        string = false;
                    }
                    index += 1;
                }
            } else if here == '/' && next == Some('/') {
                line_comment = true;
                index += 2;
            } else if here == '/' && next == Some('*') {
                block_comment = true;
                index += 2;
            } else if here == '"' {
                string = true;
                index += 1;
            } else {
                if !here.is_whitespace() {
                    out.push(here);
                }
                index += 1;
            }
        }
        out
    }
}
