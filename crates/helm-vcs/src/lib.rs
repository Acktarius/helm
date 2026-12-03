use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, PartialEq, Eq)]
pub struct Change {
    pub path: PathBuf,
    pub original: Option<PathBuf>,
    pub markers: [u8; 2],
    pub conflict: bool,
}

#[derive(Debug, Default)]
pub struct Status {
    pub branch: Option<String>,
    pub changes: Vec<Change>,
}

pub fn discover(directory: &Path) -> io::Result<PathBuf> {
    let output = git(directory, &["rev-parse", "--show-toplevel"])?;
    let root = output.strip_suffix(b"\n").ok_or_else(invalid_record)?;
    path(root.strip_suffix(b"\r").unwrap_or(root))
}

pub fn scan(root: &Path) -> io::Result<Status> {
    parse(&git(
        root,
        &[
            "--no-optional-locks",
            "status",
            "--porcelain=v2",
            "-z",
            "--branch",
            "--untracked-files=all",
        ],
    )?)
}

fn git(directory: &Path, args: &[&str]) -> io::Result<Vec<u8>> {
    let mut command = Command::new("git");
    command.current_dir(directory).args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let output = command.output()?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr).trim(),
        ))
    }
}

fn invalid_record() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Invalid Git status record")
}

fn path(bytes: &[u8]) -> io::Result<PathBuf> {
    if bytes.is_empty() {
        return Err(invalid_record());
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        Ok(PathBuf::from(std::ffi::OsStr::from_bytes(bytes)))
    }
    #[cfg(not(unix))]
    {
        Ok(PathBuf::from(
            std::str::from_utf8(bytes).map_err(|_| invalid_record())?,
        ))
    }
}

fn parse(output: &[u8]) -> io::Result<Status> {
    let mut status = Status::default();
    let mut records = output
        .strip_suffix(&[0])
        .unwrap_or(output)
        .split(|byte| *byte == 0)
        .filter(|record| !record.is_empty());
    while let Some(record) = records.next() {
        if let Some(head) = record.strip_prefix(b"# branch.head ") {
            status.branch = Some(String::from_utf8_lossy(head).into_owned());
            continue;
        }
        let fields = match record.first() {
            Some(b'#') => continue,
            Some(b'?') => 2,
            Some(b'1') => 9,
            Some(b'2') => 10,
            Some(b'u') => 11,
            _ => return Err(invalid_record()),
        };
        let mut parts = record.splitn(fields, |byte| *byte == b' ');
        let kind = parts.next().ok_or_else(invalid_record)?;
        let marker_field = parts.next().ok_or_else(invalid_record)?;
        let (markers, filename) = if kind == b"?" {
            (*b"??", marker_field)
        } else {
            (
                marker_field.try_into().map_err(|_| invalid_record())?,
                parts.nth(fields - 3).ok_or_else(invalid_record)?,
            )
        };
        let original = if kind == b"2" {
            Some(path(records.next().ok_or_else(invalid_record)?)?)
        } else {
            None
        };
        status.changes.push(Change {
            path: path(filename)?,
            original,
            markers,
            conflict: kind == b"u",
        });
    }
    Ok(status)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_git_porcelain_records_with_spaces_and_original_paths() {
        let status = parse(
            b"# branch.head main\0\
            1 MM N... 100644 100644 100644 abc def mixed file\0\
            2 R. N... 100644 100644 100644 abc def R100 nested/new file\0old file\0\
            1 .D N... 100644 100644 000000 abc def deleted\0\
            u UU N... 100644 100644 100644 100644 abc def ghi conflict\0\
            ? nested/untracked file\0",
        )
        .unwrap();

        assert_eq!(status.branch.as_deref(), Some("main"));
        assert_eq!(status.changes.len(), 5);
        assert_eq!(status.changes[0].markers, *b"MM");
        assert_eq!(status.changes[1].path, Path::new("nested/new file"));
        assert_eq!(
            status.changes[1].original.as_deref(),
            Some(Path::new("old file"))
        );
        assert_eq!(status.changes[2].markers, *b".D");
        assert!(status.changes[3].conflict);
        assert_eq!(status.changes[4].markers, *b"??");
    }
}

mod scans;
pub use scans::{Page, Scans};
