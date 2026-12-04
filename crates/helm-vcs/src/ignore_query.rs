use std::io::{self, BufRead, BufReader, Write};
use std::path::{Component, Path};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::time::{Duration, Instant};

use helm_platform::shell::{spawn_background_process, BackgroundProcessGroup};

type Batch = (Vec<Vec<u8>>, SyncSender<io::Result<Vec<bool>>>);

/// A persistent `git check-ignore` session for one local worktree.
pub struct IgnoreQuery {
    process: Option<IgnoreProcess>,
}

struct IgnoreProcess {
    child: Child,
    group: BackgroundProcessGroup,
    requests: Option<SyncSender<Batch>>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl Drop for IgnoreProcess {
    fn drop(&mut self) {
        self.requests.take();
        let _ = self.group.terminate();
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl IgnoreQuery {
    pub fn open(root: &Path) -> io::Result<Self> {
        let mut command = super::git_command(root, &["check-ignore", "-v", "-n", "--stdin", "-z"])?;
        command
            .env("GIT_FLUSH", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let (child, group) = spawn_background_process(&mut command)?;
        let mut process = IgnoreProcess {
            child,
            group,
            requests: None,
            worker: None,
        };
        let mut stdin = process.child.stdin.take().ok_or_else(invalid_reply)?;
        let mut stdout = BufReader::new(process.child.stdout.take().ok_or_else(invalid_reply)?);
        let (send, receive) = mpsc::sync_channel::<Batch>(1);
        process.worker = Some(
            std::thread::Builder::new()
                .name("helm-git-ignore".into())
                .spawn(move || {
                    for (paths, reply) in receive {
                        let result = exchange_batch(&mut stdin, &mut stdout, &paths);
                        let failed = result.is_err();
                        if reply.send(result).is_err() || failed {
                            break;
                        }
                    }
                })?,
        );
        process.requests = Some(send);
        Ok(Self {
            process: Some(process),
        })
    }

    /// Return one decision per worktree-relative path, in input order. A
    /// cancelled or failed exchange closes the session.
    pub fn check(&mut self, paths: &[&Path], cancel: &AtomicBool) -> io::Result<Vec<bool>> {
        let result = self.check_batch(paths, cancel);
        if result.is_err() {
            self.process.take();
        }
        result
    }

    fn check_batch(&self, paths: &[&Path], cancel: &AtomicBool) -> io::Result<Vec<bool>> {
        check_cancel(cancel)?;
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        let requests = self
            .process
            .as_ref()
            .and_then(|process| process.requests.as_ref())
            .ok_or_else(closed_session)?;
        let paths = paths
            .iter()
            .map(|path| encode_path(path))
            .collect::<io::Result<_>>()?;
        let (reply, receive) = mpsc::sync_channel(1);
        requests
            .send((paths, reply))
            .map_err(|_| closed_session())?;
        await_batch(receive, cancel)
    }
}

pub(super) fn await_batch<T>(reply: Receiver<io::Result<T>>, cancel: &AtomicBool) -> io::Result<T> {
    let deadline = Instant::now() + Duration::from_secs(30);
    super::collect_pipe(reply, || {
        check_cancel(cancel)?;
        if Instant::now() >= deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "Git ignore query timed out",
            ));
        }
        Ok(())
    })
}

fn check_cancel(cancel: &AtomicBool) -> io::Result<()> {
    if cancel.load(Ordering::Acquire) {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "Git ignore query cancelled",
        ));
    }
    Ok(())
}

fn encode_path(path: &Path) -> io::Result<Vec<u8>> {
    let invalid = || {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "Expected a worktree-relative Git path",
        )
    };
    let mut encoded = vec![b'.'];
    for component in path.components() {
        let Component::Normal(name) = component else {
            return Err(invalid());
        };
        #[cfg(unix)]
        let bytes = std::os::unix::ffi::OsStrExt::as_bytes(name);
        #[cfg(not(unix))]
        let bytes = name.to_str().ok_or_else(invalid)?.as_bytes();
        if bytes.contains(&0) {
            return Err(invalid());
        }
        encoded.push(b'/');
        encoded.extend_from_slice(bytes);
    }
    if encoded.len() == 1 {
        return Err(invalid());
    }
    Ok(encoded)
}

pub(super) fn exchange_batch(
    stdin: &mut impl Write,
    stdout: &mut impl BufRead,
    paths: &[Vec<u8>],
) -> io::Result<Vec<bool>> {
    let mut decisions = Vec::with_capacity(paths.len());
    let mut field = Vec::new();
    for path in paths {
        // Git flushes one response per pathname. Consume it before writing
        // the next request so neither OS pipe can fill behind the other.
        stdin.write_all(path)?;
        stdin.write_all(&[0])?;
        stdin.flush()?;
        read_field(stdout, &mut field)?; // source
        read_field(stdout, &mut field)?; // line number
        read_field(stdout, &mut field)?; // pattern
        let ignored = field.len() > 1 && field[0] != b'!';
        read_field(stdout, &mut field)?; // echoed path
        if field.strip_suffix(&[0]) != Some(path.as_slice()) {
            return Err(invalid_reply());
        }
        decisions.push(ignored);
    }
    Ok(decisions)
}

fn read_field(stdout: &mut impl BufRead, field: &mut Vec<u8>) -> io::Result<()> {
    field.clear();
    stdout.read_until(0, field)?;
    if field.last() != Some(&0) {
        return Err(invalid_reply());
    }
    Ok(())
}

fn invalid_reply() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Incomplete or invalid Git ignore reply",
    )
}

fn closed_session() -> io::Error {
    io::Error::new(io::ErrorKind::BrokenPipe, "Git ignore query is closed")
}
