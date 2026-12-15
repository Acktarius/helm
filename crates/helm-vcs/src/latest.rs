//! Latest-request-wins runner for one kind of background Git read.
//!
//! Starting a request cancels the one before it. The new worker waits for the
//! old one to stop and skips its own work when it was superseded meanwhile, so
//! rapid cursor movement runs at most one Git process at a time.

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::thread::JoinHandle;

pub enum Poll<T> {
    Idle,
    Pending,
    Done(io::Result<T>),
}

struct Job<T> {
    cancel: Arc<AtomicBool>,
    receive: Receiver<io::Result<T>>,
    worker: JoinHandle<()>,
}

pub struct Latest<T> {
    current: Option<Job<T>>,
    /// The last superseded or finished worker; the next one joins it first.
    tail: Option<JoinHandle<()>>,
}

impl<T> Default for Latest<T> {
    fn default() -> Self {
        Self {
            current: None,
            tail: None,
        }
    }
}

impl<T: Send + 'static> Latest<T> {
    pub fn start(
        &mut self,
        work: impl FnOnce(&AtomicBool) -> io::Result<T> + Send + 'static,
    ) -> io::Result<()> {
        self.cancel();
        let previous = self.tail.take();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&cancel);
        let (send, receive) = mpsc::sync_channel(1);
        let worker = std::thread::Builder::new()
            .name("helm-git-read".into())
            .spawn(move || {
                if let Some(previous) = previous {
                    let _ = previous.join();
                }
                let result = if flag.load(Ordering::Acquire) {
                    Err(io::ErrorKind::Interrupted.into())
                } else {
                    work(&flag)
                };
                let _ = send.send(result);
            })?;
        self.current = Some(Job {
            cancel,
            receive,
            worker,
        });
        Ok(())
    }

    /// Signal the running request and forget its result.
    pub fn cancel(&mut self) {
        if let Some(job) = self.current.take() {
            job.cancel.store(true, Ordering::Release);
            self.tail = Some(job.worker);
        }
    }

    pub fn poll(&mut self) -> Poll<T> {
        let Some(job) = &self.current else {
            return Poll::Idle;
        };
        let result = match job.receive.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return Poll::Pending,
            Err(TryRecvError::Disconnected) => Err(io::Error::other("The Git read stopped")),
        };
        if let Some(job) = self.current.take() {
            self.tail = Some(job.worker);
        }
        Poll::Done(result)
    }
}

impl<T> Drop for Latest<T> {
    fn drop(&mut self) {
        if let Some(job) = &self.current {
            job.cancel.store(true, Ordering::Release);
        }
    }
}
