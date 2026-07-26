//! Fault machinery for [`FakeVfs`](super::FakeVfs).
//!
//! Today this is deliberately the Phase-1 hook, unchanged: one typed error
//! per path, consulted by `list`. It lives in its own module so that the
//! scheduler that replaces it — faults keyed by (path, operation), firing
//! after *N* calls or *N* bytes, composable across a sequence — lands here
//! rather than being threaded through the filesystem model.

use std::collections::HashMap;

use helm_vfs::{VPath, VfsError};

/// Fault injected into a [`FakeVfs`](super::FakeVfs) operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// Cause matching operations on the path to return this typed error.
    Error(VfsError),
}

/// Injected faults, keyed by canonical path display.
#[derive(Debug, Default)]
pub(crate) struct FaultTable {
    by_path: HashMap<String, Fault>,
}

impl FaultTable {
    pub(crate) fn insert(&mut self, path: &VPath, fault: Fault) {
        self.by_path.insert(path.display(), fault);
    }

    /// The error scheduled for `path`, if any.
    pub(crate) fn error_for(&self, path: &VPath) -> Option<VfsError> {
        self.by_path
            .get(&path.display())
            .map(|Fault::Error(err)| err.clone())
    }
}
