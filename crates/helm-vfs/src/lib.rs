//! Helm virtual filesystem layer.
//!
//! Defines [`VPath`], the [`VfsProvider`] trait, typed [`VfsError`] values, and
//! [`MountTable`] for resolving a `VPath` to its provider by longest
//! mount-point prefix. Phase 0 ships the trait surface and path type;
//! concrete providers live in `helm-testkit` / later crates.

mod error;
mod list_pool;
mod local;
mod mount;
mod name;
mod provider;
mod vpath;

pub use error::{Result, VfsError};
pub use local::LocalProvider;
pub use mount::MountTable;
pub use name::VfsName;
pub use provider::{
    unsupported, AsyncReadHandle, AsyncWriteHandle, Capabilities, DeleteMode, DirEntry, FileType,
    ListOptions, ListingStream, Metadata, TargetKind, TryRecvResult, VfsProvider, WatchEvent,
    WatchEventKind, WatchGuard, WatchSender, WatchStream, WriteOptions,
};
pub use vpath::{VPath, VPathError};

#[cfg(test)]
mod provider_tests {
    use super::*;

    /// Minimal provider that supports nothing except reporting empty capabilities.
    struct StubProvider;

    impl VfsProvider for StubProvider {
        fn capabilities(&self) -> Capabilities {
            Capabilities::default()
        }
    }

    /// EVERY optional [`VfsProvider`] method must default to
    /// [`VfsError::Unsupported`] naming itself — never `Ok`, never a panic.
    ///
    /// Mutation-testing finding (docs/mutation-testing.md, task 8.4): this
    /// test used to check `read`/`watch`/`mkdir` only, so replacing the
    /// `delete` and `rename` defaults with `Ok(())` — silently claiming a
    /// destructive operation succeeded — survived the whole suite. The list
    /// below is exhaustive over the trait's optional methods on purpose.
    #[test]
    fn unsupported_method_yields_unsupported_error() {
        let p = StubProvider;
        let path = VPath::parse("/").expect("root");

        fn expect_unsupported<T>(result: Result<T>, op: &str) {
            match result {
                Err(VfsError::Unsupported { op: reported }) => assert_eq!(
                    reported, op,
                    "the default must name the operation it refused"
                ),
                Err(other) => panic!("expected Unsupported {{ op: {op:?} }}, got {other:?}"),
                Ok(_) => panic!("the default {op:?} impl must not report success"),
            }
        }

        expect_unsupported(p.list(&path, ListOptions::default()), "list");
        expect_unsupported(p.metadata(&path), "metadata");
        expect_unsupported(p.read(&path), "read");
        expect_unsupported(p.write(&path, WriteOptions::default()), "write");
        expect_unsupported(p.mkdir(&path), "mkdir");
        expect_unsupported(p.delete(&path, DeleteMode::Single), "delete");
        expect_unsupported(p.rename(&path, &path), "rename");
        expect_unsupported(p.watch(&path), "watch");
    }

    /// The `Debug` impls on the VFS handle types are hand-written
    /// (`finish_non_exhaustive`, because their innards are channels and
    /// boxed iterators) and exist purely so a failing test or a log line can
    /// say WHICH type it is holding.
    ///
    /// Mutation-testing finding (docs/mutation-testing.md, task 8.4):
    /// replacing any of them with a no-op `Ok(())` — rendering the empty
    /// string — survived the whole suite.
    #[test]
    fn debug_impls_name_their_type() {
        let (stream, sender, guard) = WatchStream::channel();
        let listing = ListingStream::from_entries(Vec::new());

        for (rendered, expected) in [
            (format!("{listing:?}"), "ListingStream"),
            (format!("{stream:?}"), "WatchStream"),
            (format!("{sender:?}"), "WatchSender"),
            (format!("{guard:?}"), "WatchGuard"),
            (format!("{:?}", stream.try_recv()), "Empty"),
            (
                format!(
                    "{:?}",
                    TryRecvResult::Event(Ok(WatchEvent {
                        path: VPath::parse("/a").expect("path"),
                        kind: WatchEventKind::Created,
                    }))
                ),
                "Event",
            ),
            (format!("{:?}", TryRecvResult::Terminated), "Terminated"),
        ] {
            assert!(
                rendered.contains(expected),
                "Debug output {rendered:?} must identify the value as {expected:?}"
            );
        }
    }

    #[test]
    fn listing_stream_from_entries_iterates() {
        let stream = ListingStream::from_entries(vec![DirEntry {
            name: "a".into(),
            metadata: Metadata {
                file_type: FileType::File,
                is_hidden: false,
                size: 1,
                mtime: None,
            },
        }]);
        let items: Vec<_> = stream.collect();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].as_ref().expect("ok").name, VfsName::from("a"));
    }
}
