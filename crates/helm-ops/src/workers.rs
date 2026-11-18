//! Job-owned reusable workers. A call drains before the next barrier runs.
use std::sync::{mpsc, Arc};
use std::thread::{self, JoinHandle};

type Work = Box<dyn FnOnce() + Send>;

#[derive(Default)]
pub(crate) struct JobWorkers {
    senders: Vec<mpsc::SyncSender<Work>>,
    threads: Vec<JoinHandle<()>>,
}

impl JobWorkers {
    pub(crate) fn run(
        &mut self,
        width: usize,
        operation: impl Fn() + Send + Sync + 'static,
    ) -> std::io::Result<()> {
        while self.senders.len() < width {
            let (sender, receiver) = mpsc::sync_channel::<Work>(1);
            let worker = thread::Builder::new()
                .name("helm-item".into())
                .spawn(move || {
                    while let Ok(work) = receiver.recv() {
                        work();
                    }
                })?;
            self.senders.push(sender);
            self.threads.push(worker);
        }
        let operation = Arc::new(operation);
        let (done, completed) = mpsc::channel();
        for sender in self.senders.iter().take(width) {
            let operation = Arc::clone(&operation);
            let done = done.clone();
            // A failed send drops its completion sender. Still drain every
            // successfully dispatched worker before reporting the failure.
            let _ = sender.send(Box::new(move || {
                operation();
                let _ = done.send(());
            }));
        }
        drop(done);
        if completed.iter().count() != width {
            return Err(std::io::Error::other("an item worker stopped unexpectedly"));
        }
        Ok(())
    }
}

impl Drop for JobWorkers {
    fn drop(&mut self) {
        self.senders.clear();
        for worker in self.threads.drain(..) {
            let _ = worker.join();
        }
    }
}
