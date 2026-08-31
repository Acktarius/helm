//! Portable "open with the OS default handler" port (`file.open_system`).
//!
//! `helm-platform` owns OS process spawn for handing a local path or URL to
//! the platform's default handler — the `xdg-open` family. Callers go
//! through [`SystemOpener`] and never call `std::process` directly.
//!
//! # Backends
//!
//! | Type | Role |
//! | ---- | ---- |
//! | [`OsSystemOpener`] | Production — detached `Command::spawn` of the platform opener |
//! | [`FakeOpener`] | Tests — records or refuses paths and URLs independently |
//!
//! # Platform openers
//!
//! There is no environment override (unlike [`crate::editor`] /
//! [`crate::terminal`]) — the opener program is the platform's own default
//! handler, fixed per OS (the binary may still be missing at spawn time —
//! that surfaces as a typed [`OpenerError`]):
//!
//! | OS | Path opener | URL opener |
//! | -- | ----------- | ---------- |
//! | Linux | `xdg-open <path>` | `xdg-open <url>` |
//! | macOS | `open <path>` | `open <url>` |
//! | Windows | `cmd /C start "" <path>` | `explorer.exe <url>` |
//! | other | none → [`OpenerError::NotConfigured`] |
//!
//! Inject either behind `dyn SystemOpener` (or a generic bound). Prefer
//! `helm_platform::opener::…` imports — same module-path style as
//! [`crate::editor`].

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use thiserror::Error;

/// Failures from launching the system opener.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum OpenerError {
    /// No platform default opener is defined for this build target.
    #[error("no system opener is available: {hint}")]
    NotConfigured {
        /// Human-readable hint naming why no opener is available.
        hint: String,
    },

    /// The OS refused to spawn the opener process (ENOENT, permission, …).
    #[error("cannot spawn system opener `{opener}` for `{path}`: {reason}")]
    Spawn {
        /// Display form of the opener program.
        opener: String,
        /// Display form of the target OS path.
        path: String,
        /// Human-readable reason (e.g. an `io::Error` message).
        reason: String,
    },

    /// The launcher refused to start (Fake refuse mode, policy, …).
    #[error("system-open launch refused for `{path}`: {reason}")]
    Refused {
        /// Display form of the path that was refused.
        path: String,
        /// Human-readable reason for the refusal.
        reason: String,
    },

    /// No platform default opener is defined for URL handoffs on this target.
    #[error("no system URL opener is available for `{url}`: {hint}")]
    UrlNotConfigured { url: String, hint: String },

    /// The OS refused to spawn the opener process for a URL.
    #[error("cannot spawn system opener `{opener}` for URL `{url}`: {reason}")]
    UrlSpawn {
        opener: String,
        url: String,
        reason: String,
    },

    /// The launcher refused a URL without recording a successful open.
    #[error("system-open URL launch refused for `{url}`: {reason}")]
    UrlRefused { url: String, reason: String },
}

/// Injectable seam for handing a local OS path to the platform's default
/// handler.
///
/// Production code uses [`OsSystemOpener`]. Tests substitute [`FakeOpener`]
/// so opens can be asserted without spawning a real process.
pub trait SystemOpener: Send + Sync {
    /// Start the platform opener as a detached child with `path` as its
    /// single argument.
    ///
    /// Success means the process was started; implementations MUST NOT wait
    /// for it to exit.
    ///
    /// # Errors
    ///
    /// Typed [`OpenerError`] variants for spawn failure, refusal, or an
    /// unsupported build target.
    fn open(&self, path: &Path) -> Result<(), OpenerError>;

    /// Start the platform opener as a detached child with `url` as one exact
    /// argument. Success reports only that the handler started.
    fn open_url(&self, url: &str) -> Result<(), OpenerError>;
}

/// Production system opener: detached `std::process::Command` spawn of the
/// platform default handler.
///
/// Does not wait for the child to exit. Spawn failures map to
/// [`OpenerError::Spawn`].
#[derive(Debug, Default, Clone, Copy)]
pub struct OsSystemOpener;

impl OsSystemOpener {
    /// Construct the native OS system opener.
    pub fn new() -> Self {
        Self
    }
}

impl SystemOpener for OsSystemOpener {
    fn open(&self, path: &Path) -> Result<(), OpenerError> {
        let mut cmd = opener_command(path).ok_or_else(|| OpenerError::NotConfigured {
            hint: "no system opener is defined for this platform".to_string(),
        })?;
        // Drop the Child on success — do not wait for the opener to exit.
        cmd.spawn().map(|_| ()).map_err(|err| OpenerError::Spawn {
            opener: opener_program_name().to_string(),
            path: path.display().to_string(),
            reason: err.to_string(),
        })
    }

    fn open_url(&self, url: &str) -> Result<(), OpenerError> {
        let mut cmd = url_opener_command(url).ok_or_else(|| OpenerError::UrlNotConfigured {
            url: url.to_owned(),
            hint: "no system URL opener is defined for this platform".to_owned(),
        })?;
        cmd.spawn()
            .map(|_| ())
            .map_err(|err| OpenerError::UrlSpawn {
                opener: url_opener_program_name().to_owned(),
                url: url.to_owned(),
                reason: err.to_string(),
            })
    }
}

/// Build the platform opener [`Command`] for `path`, or `None` on a build
/// target with no documented default. `path` is always passed via a single
/// [`Command::arg`] call (never shell-joined), so paths containing spaces
/// survive as one argument.
fn opener_command(path: &Path) -> Option<Command> {
    opener_command_arg(path.as_os_str())
}

fn url_opener_command(url: &str) -> Option<Command> {
    #[cfg(target_os = "linux")]
    {
        Some(url_opener_command_with("xdg-open", url))
    }
    #[cfg(target_os = "macos")]
    {
        Some(url_opener_command_with("open", url))
    }
    #[cfg(target_os = "windows")]
    {
        Some(windows_url_opener_command(url))
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        let _ = url;
        None
    }
}

fn url_opener_command_with(program: &str, url: &str) -> Command {
    let mut command = Command::new(program);
    command.arg(url);
    command
}

#[cfg(any(test, target_os = "windows"))]
fn windows_url_opener_command(url: &str) -> Command {
    url_opener_command_with("explorer.exe", url)
}

fn opener_command_arg(target: &OsStr) -> Option<Command> {
    #[cfg(target_os = "linux")]
    {
        let mut cmd = Command::new("xdg-open");
        cmd.arg(target);
        Some(cmd)
    }
    #[cfg(target_os = "macos")]
    {
        let mut cmd = Command::new("open");
        cmd.arg(target);
        Some(cmd)
    }
    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new("cmd");
        // `cmd /C start "" <path>` — the empty title argument keeps `start`
        // from mistaking a quoted path for the window title.
        cmd.arg("/C").arg("start").arg("").arg(target);
        Some(cmd)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        let _ = target;
        None
    }
}

/// Display name of the platform opener program, for error messages.
fn opener_program_name() -> &'static str {
    #[cfg(target_os = "linux")]
    {
        "xdg-open"
    }
    #[cfg(target_os = "macos")]
    {
        "open"
    }
    #[cfg(target_os = "windows")]
    {
        "cmd"
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        "system-opener"
    }
}

fn url_opener_program_name() -> &'static str {
    #[cfg(target_os = "linux")]
    {
        "xdg-open"
    }
    #[cfg(target_os = "macos")]
    {
        "open"
    }
    #[cfg(target_os = "windows")]
    {
        "explorer.exe"
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        "system-opener"
    }
}

/// In-memory opener double for tests: records opened paths and can refuse
/// configured paths without spawning.
#[derive(Debug, Default)]
pub struct FakeOpener {
    inner: Mutex<FakeOpenerState>,
}

#[derive(Debug, Default)]
struct FakeOpenerState {
    /// Successfully opened paths, in call order.
    opened: Vec<PathBuf>,
    /// Paths that return [`OpenerError::Refused`] without recording.
    refuse: Vec<PathBuf>,
    /// Successfully opened URLs, in call order.
    opened_urls: Vec<String>,
    /// URLs that return [`OpenerError::UrlRefused`] without recording.
    refuse_urls: Vec<String>,
}

impl FakeOpener {
    /// Empty fake with no refused paths and no recorded opens.
    pub fn new() -> Self {
        Self::default()
    }

    /// Configure `path` to be refused on the next [`SystemOpener::open`].
    ///
    /// Refusal does not record a successful open.
    pub fn refuse_path(&self, path: impl Into<PathBuf>) {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.refuse.push(path.into());
    }

    /// Paths from successful opens, in call order.
    pub fn opened(&self) -> Vec<PathBuf> {
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.opened.clone()
    }

    /// Configure `url` to be refused without affecting path opens.
    pub fn refuse_url(&self, url: impl Into<String>) {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.refuse_urls.push(url.into());
    }

    /// URLs from successful opens, in call order.
    pub fn opened_urls(&self) -> Vec<String> {
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.opened_urls.clone()
    }
}

impl SystemOpener for FakeOpener {
    fn open(&self, path: &Path) -> Result<(), OpenerError> {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if guard.refuse.iter().any(|p| p == path) {
            return Err(OpenerError::Refused {
                path: path.display().to_string(),
                reason: "FakeOpener configured to refuse this path".to_string(),
            });
        }

        guard.opened.push(path.to_path_buf());
        Ok(())
    }

    fn open_url(&self, url: &str) -> Result<(), OpenerError> {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard.refuse_urls.iter().any(|refused| refused == url) {
            return Err(OpenerError::UrlRefused {
                url: url.to_owned(),
                reason: "FakeOpener configured to refuse this URL".to_owned(),
            });
        }
        guard.opened_urls.push(url.to_owned());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Successful Fake open must record the path.
    #[test]
    fn fake_opener_records_open_invocation() {
        let fake = FakeOpener::new();
        let path = PathBuf::from("/tmp/report.pdf");

        fake.open(&path)
            .expect("unconfigured FakeOpener should accept opens");

        assert_eq!(
            fake.opened(),
            vec![path],
            "FakeOpener must record the successful open"
        );
    }

    /// Refused paths return a typed Refused error and are not recorded.
    #[test]
    fn fake_opener_refused_path_does_not_record_open() {
        let fake = FakeOpener::new();
        let path = PathBuf::from("/tmp/secret.pdf");
        fake.refuse_path(&path);

        let err = fake.open(&path).expect_err("configured refuse must fail");
        match err {
            OpenerError::Refused {
                path: err_path,
                reason,
            } => {
                assert_eq!(err_path, path.display().to_string());
                assert!(
                    reason.to_lowercase().contains("refuse"),
                    "reason should name the refusal, got: {reason}"
                );
            }
            other => panic!("expected OpenerError::Refused, got {other:?}"),
        }
        assert!(
            fake.opened().is_empty(),
            "refused path must not be recorded as a successful open"
        );
    }

    /// Multiple successful opens preserve call order.
    #[test]
    fn fake_opener_records_opens_in_call_order() {
        let fake = FakeOpener::new();
        let a = PathBuf::from("/tmp/a.pdf");
        let b = PathBuf::from("/tmp/b.pdf");

        fake.open(&a).expect("first open");
        fake.open(&b).expect("second open");

        assert_eq!(fake.opened(), vec![a, b]);
    }

    #[test]
    fn fake_opener_records_and_refuses_urls_separately_from_paths() {
        let fake = FakeOpener::new();
        let path = PathBuf::from("/tmp/report.pdf");
        let accepted = "smb://nas.local/Public";
        let refused = "smb://nas.local/Private";

        fake.refuse_url(refused);
        fake.open(&path).expect("path remains accepted");
        fake.open_url(accepted)
            .expect("unconfigured URL is accepted");
        let error = fake.open_url(refused).expect_err("configured URL refusal");

        assert!(matches!(
            error,
            OpenerError::UrlRefused { url, .. } if url == refused
        ));
        assert_eq!(fake.opened(), vec![path]);
        assert_eq!(fake.opened_urls(), vec![accepted.to_owned()]);
    }

    /// Compile-time + runtime proof that [`SystemOpener`] is object-safe and
    /// `Send + Sync`, via a tiny refuse-all double.
    #[test]
    fn system_opener_trait_is_injectable_as_dyn_send_sync() {
        struct RefuseAll;

        impl SystemOpener for RefuseAll {
            fn open(&self, path: &Path) -> Result<(), OpenerError> {
                Err(OpenerError::Refused {
                    path: path.display().to_string(),
                    reason: "test double refuses all opens".to_string(),
                })
            }

            fn open_url(&self, url: &str) -> Result<(), OpenerError> {
                Err(OpenerError::UrlRefused {
                    url: url.to_owned(),
                    reason: "test double refuses all opens".to_owned(),
                })
            }
        }

        let opener: Box<dyn SystemOpener> = Box::new(RefuseAll);
        let handle =
            std::thread::spawn(move || opener.open(Path::new("/tmp/fixture-open-system.pdf")));
        let result = handle.join().expect("thread should not panic");
        let err = result.expect_err("RefuseAll must refuse");
        match err {
            OpenerError::Refused { path, reason } => {
                assert_eq!(path, "/tmp/fixture-open-system.pdf");
                assert!(
                    reason.contains("refuses"),
                    "reason should come from the double, got: {reason}"
                );
            }
            other => panic!("expected Refused from test double, got {other:?}"),
        }
    }

    /// A path with spaces survives as exactly one argument to the platform
    /// opener command, never shell-joined or split.
    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
    #[test]
    fn opener_command_keeps_path_with_spaces_as_one_argument() {
        let path = Path::new("/tmp/my folder/my file.pdf");
        let cmd = opener_command(path).expect("this platform has a documented opener");
        let args: Vec<String> = cmd
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(
            args.iter().any(|a| a == "/tmp/my folder/my file.pdf"),
            "the path must appear as a single whole argument, got {args:?}"
        );
    }

    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
    #[test]
    fn opener_command_keeps_smb_url_as_one_argument() {
        let url = "smb://nas.local/Team%20Files";
        let cmd = url_opener_command(url).expect("this platform has a documented opener");
        let matching: Vec<_> = cmd
            .get_args()
            .filter(|arg| arg.to_string_lossy() == url)
            .collect();
        assert_eq!(matching.len(), 1, "URL must be one exact argv value");
    }

    #[test]
    fn windows_url_opener_bypasses_cmd_and_preserves_the_exact_url_argument() {
        let url = "smb://nas.local/Team%20Files%25Q";
        let cmd = windows_url_opener_command(url);
        assert_eq!(cmd.get_program(), "explorer.exe");
        let args: Vec<_> = cmd.get_args().collect();
        assert_eq!(args, vec![OsStr::new(url)]);
    }
}
