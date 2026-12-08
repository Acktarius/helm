#![allow(clippy::expect_used, clippy::unwrap_used)]

//! A POSIX shell for running hook snippets: `sh` on Unix, Git Bash on Windows.

use std::path::{Path, PathBuf};

pub fn posix_shell() -> Option<PathBuf> {
    if cfg!(windows) {
        let candidates = [
            std::env::var_os("ProgramFiles")
                .map(|p| PathBuf::from(p).join("Git").join("bin").join("bash.exe")),
            Some(PathBuf::from(r"C:\Program Files\Git\bin\bash.exe")),
        ];
        candidates.into_iter().flatten().find(|p| p.is_file())
    } else {
        Some(PathBuf::from("/bin/sh"))
    }
}

/// An executable shell script named `helm-cli` whose body is `body`.
pub fn fake_cli(dir: &Path, body: &str) -> PathBuf {
    let path = dir.join("helm-cli");
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    path
}
