//! Helm virtual filesystem layer.
//!
//! Defines [`VPath`], the [`VfsProvider`] trait, and typed [`VfsError`] values.
//! Phase 0 ships the trait surface and path type; concrete providers live in
//! `helm-testkit` / later crates.

mod error;
mod provider;
mod vpath;

pub use error::{Result, VfsError};
pub use provider::{
    unsupported, AsyncReadHandle, AsyncWriteHandle, Capabilities, DeleteMode, DirEntry,
    ListOptions, ListingStream, Metadata, VfsProvider, WatchEvent, WatchEventKind, WatchStream,
    WriteOptions,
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

    #[test]
    fn unsupported_method_yields_unsupported_error() {
        let p = StubProvider;
        let path = VPath::parse("/").expect("root");

        let err = p
            .read(&path)
            .expect_err("read must be unsupported on StubProvider");

        match err {
            VfsError::Unsupported { op } => assert_eq!(op, "read"),
            other => panic!("expected Unsupported, got {other:?}"),
        }

        let err = p
            .watch(&path)
            .expect_err("watch must be unsupported on StubProvider");
        match err {
            VfsError::Unsupported { op } => assert_eq!(op, "watch"),
            other => panic!("expected Unsupported, got {other:?}"),
        }

        let err = p
            .mkdir(&path)
            .expect_err("mkdir must be unsupported on StubProvider");
        match err {
            VfsError::Unsupported { op } => assert_eq!(op, "mkdir"),
            other => panic!("expected Unsupported, got {other:?}"),
        }
    }

    #[test]
    fn listing_stream_from_entries_iterates() {
        let stream = ListingStream::from_entries(vec![DirEntry {
            name: "a".into(),
            metadata: Metadata {
                is_dir: false,
                size: 1,
                mtime: None,
            },
        }]);
        let items: Vec<_> = stream.collect();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].as_ref().expect("ok").name, "a");
    }
}
