//! Dispatch: map helm-api's wire-level `Command`/`Query`/`Event` onto a live
//! [`ListingSession`] (Task 5.2).
//!
//! Phase 0 already had ONE dispatch function — helm-cli's private
//! `dispatch_list_window` (`apps/helm-cli/src/lib.rs`) — but it's a
//! different shape: it matches `Query::ListWindow` against a bare
//! `&dyn VfsProvider` via the one-shot [`crate::list_window`] function (no
//! session, no `Command` handling at all — that variant didn't exist yet).
//! It serves a different caller (helm-cli's `ls` tracer bullet) and is
//! unaffected by this module; helm-cli itself is NOT touched by this task
//! (6.x wires subcommands onto this dispatch surface instead). This module
//! is the SESSION-level dispatch Task 5.2 asks for — additive, not a
//! replacement of that one.
//!
//! Sort/filter wire types (`helm_api::SortKey`/`SortDirection`) are
//! deliberately distinct from the engine's own (`crate::SortKey`/
//! `SortDirection`, in [`crate::listing`]) — see their doc comments in
//! helm-api for why — so every `SetSort` dispatch maps one onto the other
//! via [`to_core_sort_key`]/[`to_core_sort_direction`].

use helm_api::{
    Command, Event, Query, SortDirection as ApiSortDirection, SortKey as ApiSortKey, WindowResult,
};
use helm_vfs::VPath;

use crate::error::{CoreError, Result};
use crate::listing::{SortDirection as CoreSortDirection, SortKey as CoreSortKey};
use crate::session::{ListingSession, ListingUpdated};

/// Map helm-api's wire [`ApiSortKey`] onto the engine's [`CoreSortKey`].
///
/// `pub(crate)`: `workspace::commands`' `view.sort` handler reuses this
/// exact mapping rather than defining a second one — see that module's
/// docs.
pub(crate) fn to_core_sort_key(key: ApiSortKey) -> CoreSortKey {
    match key {
        ApiSortKey::Name => CoreSortKey::Name,
        ApiSortKey::Ext => CoreSortKey::Ext,
        ApiSortKey::Size => CoreSortKey::Size,
        ApiSortKey::Mtime => CoreSortKey::Mtime,
    }
}

/// Map helm-api's wire [`ApiSortDirection`] onto the engine's
/// [`CoreSortDirection`]. `pub(crate)` — see [`to_core_sort_key`].
pub(crate) fn to_core_sort_direction(direction: ApiSortDirection) -> CoreSortDirection {
    match direction {
        ApiSortDirection::Asc => CoreSortDirection::Asc,
        ApiSortDirection::Desc => CoreSortDirection::Desc,
    }
}

/// Drive `session` with an incoming [`Command`]. Really drives it — this is
/// not a stub: `SetSort`/`SetFilter` call straight through to
/// [`ListingSession::set_sort`]/[`ListingSession::set_filter`], which bump
/// the session's generation and mutate the live view (see `dispatch_tests`
/// below for a query proving the ordering/filtering actually changed).
///
/// - `SetSort` maps dto → core enums via `to_core_sort_key`/
///   `to_core_sort_direction` (private helpers in this module) and calls
///   [`ListingSession::set_sort`].
/// - `SetFilter` calls [`ListingSession::set_filter`] directly. An empty
///   `pattern` is the engine's existing clear-filter semantic
///   (`ListingTable::set_filter`'s documented behavior) — passed straight
///   through here, no special-casing needed at the dispatch layer.
/// - `Navigate` is NOT handled by session dispatch: a `ListingSession` is
///   already bound to one path (see [`ListingSession::path`]) — "navigating"
///   means opening a new session elsewhere, which is outside a
///   single-session dispatch function's scope. Returns
///   [`CoreError::Unsupported`] rather than a silent no-op. Phase 0 never
///   wired `Navigate` through core (helm-cli's dispatch never matched
///   `Command` at all), so there was no existing behavior to preserve here —
///   this is a fresh, explicit decision: fail loudly rather than silently
///   ignore.
pub fn handle_command(session: &ListingSession, cmd: Command) -> Result<()> {
    match cmd {
        Command::SetSort { key, direction } => {
            session.set_sort(to_core_sort_key(key), to_core_sort_direction(direction));
            Ok(())
        }
        Command::SetFilter { pattern } => {
            session.set_filter(&pattern);
            Ok(())
        }
        Command::Navigate { .. } => Err(CoreError::Unsupported("Command::Navigate")),
    }
}

/// Answer `q` against `session`.
///
/// `Query::ListWindow`'s `path` MUST match the path `session` was opened
/// with ([`ListingSession::path`]) — a session only ever holds one
/// directory's listing, so a mismatched path is a caller bug, surfaced as
/// [`CoreError::PathMismatch`] rather than silently querying the session's
/// actual (different) directory.
///
/// The comparison is between **rendered forms** (`VPath::display()`), not
/// parsed-`VPath` equality: helm-api's wire path (`VPathRepr`) is a lossy
/// UTF-8 rendering (backed by a `String`), so a session opened on a
/// non-UTF-8 directory can only ever be addressed over the wire by that
/// rendering, never by its exact original bytes. Comparing parsed `VPath`s
/// would re-parse that lossy rendering back into segments containing the
/// literal U+FFFD replacement character, which never equals the session's
/// real (non-UTF-8) segments — rejecting every legitimate query against
/// such a session with a `PathMismatch` whose two sides render identically
/// (see the fix-round brief this comment traces back to). This guard exists
/// to catch a caller pointing a query at the wrong session; two *distinct*
/// non-UTF-8 paths that happen to render identically are indistinguishable
/// on the wire by construction, so this check cannot (and isn't asked to)
/// tell them apart — Phase 2's session-id addressing is what removes that
/// ambiguity.
pub fn handle_query(session: &ListingSession, q: Query) -> Result<WindowResult> {
    match q {
        Query::ListWindow { path, offset, len } => {
            let requested = VPath::parse(path.as_str())?;
            if requested.display() != session.path().display() {
                return Err(CoreError::PathMismatch {
                    session: session.path().to_string(),
                    query: requested.to_string(),
                });
            }
            Ok(session.query_window(offset, len))
        }
    }
}

/// Map a core [`ListingUpdated`] onto the wire-level
/// [`Event::ListingUpdated`], preserving `generation`/`total` unchanged.
///
/// A plain function rather than a `From` impl: an explicit, findable boundary
/// mapping between the core event and the wire event, kept next to the rest of
/// the dispatch surface.
pub fn to_api_event(update: ListingUpdated) -> Event {
    Event::ListingUpdated {
        generation: update.generation,
        total: update.total,
    }
}

#[cfg(test)]
mod dispatch_tests {
    use std::sync::Arc;

    use helm_api::{Command, Query, SortDirection as ApiSortDirection, SortKey as ApiSortKey};
    use helm_testkit::FakeVfs;
    use helm_vfs::VPath;

    use super::*;
    use crate::error::CoreError;
    use crate::session::ListingSession;

    fn open_docs_session(vfs: FakeVfs) -> (ListingSession, VPath) {
        let path = VPath::parse("/docs").expect("path");
        let session = ListingSession::open(Arc::new(vfs), path.clone()).expect("open must succeed");
        // No streaming provider here (`FakeVfs` yields its full listing
        // synchronously from `open`'s worker), but give the background
        // worker a moment either way rather than assume zero-latency
        // scheduling.
        for _ in 0..200 {
            if session.is_complete() {
                break;
            }
            std::thread::yield_now();
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(session.is_complete(), "enumeration never completed");
        (session, path)
    }

    fn list_window_query(path: &VPath, offset: u64, len: u32) -> Query {
        Query::ListWindow {
            path: path.to_string().into(),
            offset,
            len,
        }
    }

    #[test]
    fn set_sort_command_really_drives_the_session_query_order() {
        // Names are alphabetically the OPPOSITE of their size order, so
        // name-asc (the default) and size-desc produce genuinely different
        // row orders — this is what makes the test able to detect a no-op
        // dispatch instead of accidentally passing either way.
        let vfs = FakeVfs::builder()
            .dir("/docs")
            .file("/docs/aaa_smallest.txt", 5)
            .file("/docs/mmm_medium.txt", 50)
            .file("/docs/zzz_largest.txt", 500)
            .build();
        let (session, path) = open_docs_session(vfs);

        // Sanity: default sort is by name ascending, not yet by size.
        let default_window = handle_query(&session, list_window_query(&path, 0, 10))
            .expect("ListWindow should succeed");
        let default_names: Vec<&str> = default_window
            .rows
            .iter()
            .map(|r| r.name.as_str())
            .collect();
        assert_eq!(
            default_names,
            vec!["aaa_smallest.txt", "mmm_medium.txt", "zzz_largest.txt"],
            "test fixture assumption broken: unexpected default order"
        );

        handle_command(
            &session,
            Command::SetSort {
                key: ApiSortKey::Size,
                direction: ApiSortDirection::Desc,
            },
        )
        .expect("SetSort dispatch should succeed");

        let window = handle_query(&session, list_window_query(&path, 0, 10))
            .expect("ListWindow should succeed");
        let names: Vec<&str> = window.rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["zzz_largest.txt", "mmm_medium.txt", "aaa_smallest.txt"],
            "SetSort must actually re-order the session's live view, not no-op"
        );
        assert_eq!(window.total, 3);
    }

    #[test]
    fn set_filter_command_narrows_window_and_total() {
        let vfs = FakeVfs::builder()
            .dir("/docs")
            .file("/docs/matching.txt", 1)
            .file("/docs/skip.txt", 1)
            .build();
        let (session, path) = open_docs_session(vfs);

        handle_command(
            &session,
            Command::SetFilter {
                pattern: "match".into(),
            },
        )
        .expect("SetFilter dispatch should succeed");

        let window = handle_query(&session, list_window_query(&path, 0, 10))
            .expect("ListWindow should succeed");
        assert_eq!(
            window.total, 1,
            "filtered total must reflect the narrowed view"
        );
        assert_eq!(
            window.rows.into_iter().map(|r| r.name).collect::<Vec<_>>(),
            vec!["matching.txt"]
        );

        // Empty pattern clears the filter (engine semantic, documented at
        // the dispatch layer too) — the full view comes back.
        handle_command(
            &session,
            Command::SetFilter {
                pattern: String::new(),
            },
        )
        .expect("empty SetFilter should clear, not error");
        let cleared = handle_query(&session, list_window_query(&path, 0, 10))
            .expect("ListWindow should succeed");
        assert_eq!(cleared.total, 2);
    }

    /// Fix-round brief finding 2: a session opened on a non-UTF-8 directory
    /// path must still answer `ListWindow` when the query is addressed by
    /// the session's own lossy rendering (`VPath::display()`) — the only
    /// way helm-api's wire path (a `String`) can ever reference it. Before
    /// the fix, `handle_query` compared parsed `VPath`s: re-parsing the
    /// lossy rendering produces segments containing the literal U+FFFD
    /// replacement character, which never equals the session's real
    /// (non-UTF-8) segments, so this always raised a self-contradictory
    /// `PathMismatch` (both sides render identically on the wire).
    #[test]
    #[cfg(unix)]
    fn list_window_non_utf8_session_path_is_addressable_by_its_lossy_rendering() {
        use helm_vfs::VfsName;
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        // "ba\xffd" as raw bytes: a non-UTF-8 directory name directly under
        // root.
        let invalid_bytes = [0x62, 0x61, 0xff, 0x64];
        let dir_name = VfsName::from(OsStr::from_bytes(&invalid_bytes));

        let vfs = FakeVfs::builder()
            .dir("/")
            .dir_named("/", dir_name.clone())
            .build();
        let path = VPath::from_segments(vec![dir_name]);
        let session = ListingSession::open(Arc::new(vfs), path.clone()).expect("open must succeed");
        for _ in 0..200 {
            if session.is_complete() {
                break;
            }
            std::thread::yield_now();
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(session.is_complete(), "enumeration never completed");

        // The only way a wire-level caller can address this session: its
        // own lossy rendering, containing U+FFFD in place of the invalid
        // byte.
        let wire_path = session.path().display();
        assert!(
            wire_path.contains('\u{FFFD}'),
            "test setup assumption: the rendering must be lossy, got {wire_path:?}"
        );

        let window = handle_query(&session, list_window_query(&path, 0, 10))
            .expect("a ListWindow addressed by the session's own lossy rendering must succeed");
        assert_eq!(window.total, 0, "the non-utf8 directory was created empty");
    }

    #[test]
    fn list_window_path_mismatch_is_a_typed_error() {
        let vfs = FakeVfs::builder().dir("/docs").dir("/other").build();
        let (session, _path) = open_docs_session(vfs);

        let mismatched = VPath::parse("/other").expect("path");
        let err = handle_query(&session, list_window_query(&mismatched, 0, 10))
            .expect_err("a path mismatch must be rejected, not silently answered");
        match err {
            CoreError::PathMismatch { session, query } => {
                assert_eq!(session, "/docs");
                assert_eq!(query, "/other");
            }
            other => panic!("expected CoreError::PathMismatch, got {other:?}"),
        }
    }

    #[test]
    fn navigate_command_is_explicitly_unsupported() {
        let vfs = FakeVfs::builder().dir("/docs").build();
        let (session, _path) = open_docs_session(vfs);

        let err = handle_command(
            &session,
            Command::Navigate {
                path: "/elsewhere".into(),
            },
        )
        .expect_err("Navigate must not silently no-op through session dispatch");
        assert!(matches!(err, CoreError::Unsupported("Command::Navigate")));
    }

    #[test]
    fn to_api_event_preserves_generation_and_total() {
        let core_event = ListingUpdated {
            generation: 42,
            total: 7,
        };
        let api_event = to_api_event(core_event);
        assert_eq!(
            api_event,
            Event::ListingUpdated {
                generation: 42,
                total: 7,
            }
        );
    }
}
