//! External store observation, separate from the event pump and search queries.
use tauri::{AppHandle, Emitter, Manager};

use crate::state::ShellState;

pub(crate) const CHANNEL: &str = "helm://favorites";

pub(crate) fn spawn(app: AppHandle) {
    if let Err(error) = std::thread::Builder::new()
        .name("helm-favorites-watch".into())
        .spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
            if observe(&app.state::<ShellState>()) && app.emit(CHANNEL, ()).is_err() {
                break;
            }
        })
    {
        eprintln!("helm-desktop: could not observe external favorites changes: {error}");
    }
}

/// Preparation/publication holds the workspace lock; stat/read/validation does not.
/// The stamp check skips unchanged documents. A missed invalidation is recoverable
/// through Hotlist and FolderSearch, whose reads remain entirely cached.
pub(crate) fn observe(state: &ShellState) -> bool {
    crate::bridge::observe_favorites(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use helm_api::{Command, Query, QueryResult};

    #[test]
    fn external_observation_refreshes_cached_queries_and_recovers_invalid_storage() {
        let _environment = helm_testkit::env::env_lock();
        let directory = tempfile::tempdir().expect("fixture");
        let _stores = crate::test_support::pin_stores_in(directory.path());
        let root = directory.path().join("root");
        std::fs::create_dir(&root).expect("root");
        let state = ShellState::open(&root).expect("shell");
        crate::bridge::dispatch(
            &state,
            Command::Execute {
                binding_chord: None,
                id: "hotlist.add".into(),
                args: serde_json::Value::Null,
            },
        )
        .expect("add");
        let QueryResult::Hotlist(before) =
            crate::bridge::ask(&state, Query::hotlist()).expect("cached")
        else {
            panic!("hotlist")
        };
        let store = helm_core::FavoriteStore::at(directory.path().join("hotlist.toml"));
        store
            .upsert(
                "External",
                helm_vfs::VPath::parse("/external").expect("path"),
            )
            .expect("other writer");
        assert_eq!(
            crate::bridge::ask(&state, Query::hotlist()).expect("cached"),
            QueryResult::Hotlist(before.clone())
        );
        assert!(observe(&state));
        assert!(!observe(&state), "unchanged stamp does not invalidate");
        let QueryResult::Hotlist(updated) =
            crate::bridge::ask(&state, Query::hotlist()).expect("updated")
        else {
            panic!("hotlist")
        };
        assert_eq!(updated.total, 2);
        assert_ne!(updated.revision, before.revision);
        let bytes = std::fs::read(store.path()).expect("valid bytes");
        std::fs::write(store.path(), "version=2\nbroken=[").expect("external invalid edit");
        assert!(observe(&state));
        let QueryResult::Hotlist(failed) =
            crate::bridge::ask(&state, Query::hotlist()).expect("last valid")
        else {
            panic!("hotlist")
        };
        assert_eq!(failed.entries, updated.entries);
        assert!(!failed.mutations_available);
        std::fs::write(store.path(), bytes).expect("repair");
        assert!(observe(&state));
        let QueryResult::Hotlist(recovered) =
            crate::bridge::ask(&state, Query::hotlist()).expect("recovered")
        else {
            panic!("hotlist")
        };
        assert!(recovered.mutations_available);
        assert_eq!(recovered.entries, updated.entries);
    }
}
