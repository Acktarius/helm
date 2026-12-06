//! Reversible shell-profile marker-block installation for managed folder sessions.
//!
//! Inserts or removes a strictly delimited block (`MARKER_START` .. `MARKER_END`)
//! in a user's shell profile without modifying lines outside the block. Writes are
//! atomic via a synced sibling temporary file and refuse symlinks/directories.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use thiserror::Error;

pub const MARKER_START: &str = "# >>> helm managed folders >>>";
pub const MARKER_END: &str = "# <<< helm managed folders <<<";

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShellHookKind {
    Pwsh,
    Bash,
    Zsh,
    Fish,
}

#[derive(Debug, Error)]
pub enum ShellHookError {
    #[error("shell profile markers are malformed: {reason}. Remove any partial Helm block manually and retry.")]
    CorruptMarkers { reason: String },

    #[error("invalid shell profile path {path}: {reason}")]
    InvalidProfilePath { path: String, reason: String },

    #[error("could not locate user home directory for {shell:?} profile: {reason}")]
    HomeDirUnavailable {
        shell: ShellHookKind,
        reason: String,
    },

    #[error("{operation} failed for {path}: {source}")]
    Io {
        path: PathBuf,
        operation: &'static str,
        #[source]
        source: io::Error,
    },
}

/// Render the self-contained, marker-delimited hook snippet for `shell`.
pub fn render_block(shell: ShellHookKind) -> String {
    match shell {
        ShellHookKind::Pwsh => format!(
            "{MARKER_START}\n\
if (Get-Command helm-cli -ErrorAction SilentlyContinue) {{\n\
    $__helm_env = & helm-cli managed env --shell pwsh --repo (Get-Location).Path 2>$null\n\
    if ($LASTEXITCODE -eq 0 -and $__helm_env) {{\n\
        Invoke-Expression ($__helm_env -join \"`n\")\n\
    }}\n\
    Remove-Variable __helm_env -ErrorAction SilentlyContinue\n\
}}\n\
{MARKER_END}"
        ),
        ShellHookKind::Bash => format!(
            "{MARKER_START}\n\
if command -v helm-cli >/dev/null 2>&1; then\n\
    __helm_env=\"$(helm-cli managed env --shell bash --repo \"$PWD\" 2>/dev/null)\" && [ -n \"$__helm_env\" ] && eval \"$__helm_env\"\n\
    unset __helm_env\n\
fi\n\
{MARKER_END}"
        ),
        ShellHookKind::Zsh => format!(
            "{MARKER_START}\n\
if command -v helm-cli >/dev/null 2>&1; then\n\
    __helm_env=\"$(helm-cli managed env --shell zsh --repo \"$PWD\" 2>/dev/null)\" && [ -n \"$__helm_env\" ] && eval \"$__helm_env\"\n\
    unset __helm_env\n\
fi\n\
{MARKER_END}"
        ),
        ShellHookKind::Fish => format!(
            "{MARKER_START}\n\
if command -q helm-cli\n\
    set -l __helm_env (helm-cli managed env --shell fish --repo \"$PWD\" 2>/dev/null | string collect)\n\
    if test $status -eq 0 -a -n \"$__helm_env\"\n\
        eval $__helm_env\n\
    end\n\
end\n\
{MARKER_END}"
        ),
    }
}

struct BlockSpan {
    /// Start byte offset of the line containing `MARKER_START`.
    start: usize,
    /// End byte offset immediately after the line ending (if any) of `MARKER_END`.
    end: usize,
}

fn find_block(text: &str) -> Result<Option<BlockSpan>, ShellHookError> {
    let mut start_pos: Option<usize> = None;
    let mut found: Option<BlockSpan> = None;
    let mut offset = 0usize;

    for segment in text.split_inclusive('\n') {
        let trimmed = segment.trim_end_matches(['\r', '\n']);
        if trimmed == MARKER_START {
            if start_pos.is_some() || found.is_some() {
                return Err(ShellHookError::CorruptMarkers {
                    reason: "duplicate start marker found".into(),
                });
            }
            start_pos = Some(offset);
        } else if trimmed == MARKER_END {
            let Some(begin) = start_pos.take() else {
                return Err(ShellHookError::CorruptMarkers {
                    reason: "end marker found without a matching start marker".into(),
                });
            };
            found = Some(BlockSpan {
                start: begin,
                end: offset + segment.len(),
            });
        }
        offset += segment.len();
    }

    if start_pos.is_some() {
        return Err(ShellHookError::CorruptMarkers {
            reason: "start marker has no matching end marker".into(),
        });
    }

    Ok(found)
}

fn detect_newline(text: &str) -> &'static str {
    if text.contains("\r\n") {
        "\r\n"
    } else if text.contains('\n') {
        "\n"
    } else if cfg!(windows) {
        "\r\n"
    } else {
        "\n"
    }
}

fn format_block_with_newline(block: &str, nl: &str) -> String {
    let mut out = String::with_capacity(block.len() + 32);
    for line in block.lines() {
        out.push_str(line);
        out.push_str(nl);
    }
    out
}

/// Check whether `existing` contains a valid Helm marker block.
pub fn has_block(existing: &[u8]) -> Result<bool, ShellHookError> {
    let text = std::str::from_utf8(existing).map_err(|_| ShellHookError::CorruptMarkers {
        reason: "profile is not valid UTF-8".into(),
    })?;
    Ok(find_block(text)?.is_some())
}

/// Insert or update the marker block in `existing`.
/// Returns `(new_bytes, changed)`.
pub fn install_block(existing: &[u8], block: &str) -> Result<(Vec<u8>, bool), ShellHookError> {
    let text = std::str::from_utf8(existing).map_err(|_| ShellHookError::CorruptMarkers {
        reason: "profile is not valid UTF-8".into(),
    })?;
    let nl = detect_newline(text);
    let formatted = format_block_with_newline(block, nl);

    let updated = if let Some(span) = find_block(text)? {
        let mut out = String::with_capacity(text.len() + formatted.len());
        out.push_str(&text[..span.start]);
        out.push_str(&formatted);
        out.push_str(&text[span.end..]);
        out
    } else if text.is_empty() {
        formatted
    } else {
        let mut out = String::with_capacity(text.len() + nl.len() + formatted.len());
        out.push_str(text);
        // Always prepend one separator newline before the block so remove_block can
        // strip it cleanly for both trailing-newline and no-trailing-newline inputs.
        out.push_str(nl);
        out.push_str(&formatted);
        out
    };

    let bytes = updated.into_bytes();
    let changed = bytes != existing;
    Ok((bytes, changed))
}

/// Remove the marker block from `existing`, leaving surrounding user bytes intact.
/// Returns `(new_bytes, changed)`.
pub fn remove_block(existing: &[u8]) -> Result<(Vec<u8>, bool), ShellHookError> {
    let text = std::str::from_utf8(existing).map_err(|_| ShellHookError::CorruptMarkers {
        reason: "profile is not valid UTF-8".into(),
    })?;
    let Some(span) = find_block(text)? else {
        return Ok((existing.to_vec(), false));
    };

    let mut cut_start = span.start;
    let mut cut_end = span.end;

    // Strip the single separator newline added by install_block before the block
    // when the block was appended after user content.
    let prefix = &text[..cut_start];
    if cut_end == text.len() {
        if prefix.ends_with("\r\n") {
            cut_start -= 2;
        } else if prefix.ends_with('\n') {
            cut_start -= 1;
        }
    } else {
        // User added lines after the block: remove one adjacent blank line if present.
        let suffix = &text[cut_end..];
        if prefix.ends_with("\r\n\r\n") {
            cut_start -= 2;
        } else if prefix.ends_with("\n\n") {
            cut_start -= 1;
        } else if suffix.starts_with("\r\n") {
            cut_end += 2;
        } else if suffix.starts_with('\n') {
            cut_end += 1;
        }
    }

    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..cut_start]);
    out.push_str(&text[cut_end..]);
    let bytes = out.into_bytes();
    let changed = bytes != existing;
    Ok((bytes, changed))
}

/// Platform seam for resolving, reading, and atomically updating shell profiles.
pub trait ShellProfileStore: Send + Sync {
    fn default_profile_path(&self, shell: ShellHookKind) -> Result<PathBuf, ShellHookError>;
    fn read_profile(&self, path: &Path) -> Result<Option<Vec<u8>>, ShellHookError>;
    fn write_profile_atomic(&self, path: &Path, bytes: &[u8]) -> Result<(), ShellHookError>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct OsShellProfileStore;

impl OsShellProfileStore {
    pub fn new() -> Self {
        Self
    }
}

fn validate_profile_path(path: &Path) -> Result<(), ShellHookError> {
    if !path.is_absolute()
        || path
            .components()
            .any(|part| matches!(part, Component::ParentDir))
    {
        return Err(ShellHookError::InvalidProfilePath {
            path: path.display().to_string(),
            reason: "profile path must be absolute and must not contain '..'".into(),
        });
    }
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => Err(ShellHookError::InvalidProfilePath {
            path: path.display().to_string(),
            reason:
                "refusing to overwrite a symbolic link; pass the real target file with --profile"
                    .into(),
        }),
        Ok(meta) if meta.is_dir() => Err(ShellHookError::InvalidProfilePath {
            path: path.display().to_string(),
            reason: "path is a directory, not a profile file".into(),
        }),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(ShellHookError::Io {
            path: path.into(),
            operation: "inspect profile path",
            source: error,
        }),
    }
}

fn user_home_dir(shell: ShellHookKind) -> Result<PathBuf, ShellHookError> {
    #[cfg(windows)]
    let var = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"));
    #[cfg(not(windows))]
    let var = std::env::var_os("HOME");

    var.filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| ShellHookError::HomeDirUnavailable {
            shell,
            reason: "HOME / USERPROFILE is unset; pass --profile with an absolute file path".into(),
        })
}

impl ShellProfileStore for OsShellProfileStore {
    fn default_profile_path(&self, shell: ShellHookKind) -> Result<PathBuf, ShellHookError> {
        let home = user_home_dir(shell)?;
        Ok(match shell {
            ShellHookKind::Pwsh => {
                #[cfg(windows)]
                {
                    home.join("Documents")
                        .join("PowerShell")
                        .join("Microsoft.PowerShell_profile.ps1")
                }
                #[cfg(not(windows))]
                {
                    home.join(".config")
                        .join("powershell")
                        .join("Microsoft.PowerShell_profile.ps1")
                }
            }
            ShellHookKind::Bash => home.join(".bashrc"),
            ShellHookKind::Zsh => std::env::var_os("ZDOTDIR")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .unwrap_or(home)
                .join(".zshrc"),
            ShellHookKind::Fish => std::env::var_os("XDG_CONFIG_HOME")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".config"))
                .join("fish")
                .join("config.fish"),
        })
    }

    fn read_profile(&self, path: &Path) -> Result<Option<Vec<u8>>, ShellHookError> {
        validate_profile_path(path)?;
        match fs::read(path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(ShellHookError::Io {
                path: path.into(),
                operation: "read shell profile",
                source: error,
            }),
        }
    }

    fn write_profile_atomic(&self, path: &Path, bytes: &[u8]) -> Result<(), ShellHookError> {
        validate_profile_path(path)?;
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent).map_err(|source| ShellHookError::Io {
                path: parent.into(),
                operation: "create shell profile directory",
                source,
            })?;
        }
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let mut temp_name = path
            .file_name()
            .map_or_else(Default::default, |n| n.to_os_string());
        temp_name.push(format!(".helm-hook-{}-{seq}.tmp", std::process::id()));
        let temp_path = path.with_file_name(temp_name);

        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)
            .map_err(|source| ShellHookError::Io {
                path: temp_path.clone(),
                operation: "create temporary shell profile",
                source,
            })?;

        let write_result = (|| -> io::Result<()> {
            file.write_all(bytes)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temp_path, path)
        })();

        if let Err(source) = write_result {
            let _ = fs::remove_file(&temp_path);
            return Err(ShellHookError::Io {
                path: path.into(),
                operation: "write shell profile",
                source,
            });
        }
        Ok(())
    }
}

/// In-memory shell profile store for unit and integration tests.
#[derive(Debug, Default)]
pub struct FakeShellProfileStore {
    files: Mutex<BTreeMap<PathBuf, Vec<u8>>>,
}

impl FakeShellProfileStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ShellProfileStore for FakeShellProfileStore {
    fn default_profile_path(&self, shell: ShellHookKind) -> Result<PathBuf, ShellHookError> {
        Ok(match shell {
            ShellHookKind::Pwsh => {
                PathBuf::from("/fake/Documents/PowerShell/Microsoft.PowerShell_profile.ps1")
            }
            ShellHookKind::Bash => PathBuf::from("/fake/.bashrc"),
            ShellHookKind::Zsh => PathBuf::from("/fake/.zshrc"),
            ShellHookKind::Fish => PathBuf::from("/fake/.config/fish/config.fish"),
        })
    }

    fn read_profile(&self, path: &Path) -> Result<Option<Vec<u8>>, ShellHookError> {
        Ok(self
            .files
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(path)
            .cloned())
    }

    fn write_profile_atomic(&self, path: &Path, bytes: &[u8]) -> Result<(), ShellHookError> {
        self.files
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(path.to_path_buf(), bytes.to_vec());
        Ok(())
    }
}
