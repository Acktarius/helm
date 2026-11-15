//! F9/4.1: real terminal shell answers must correspond to saved files and cache.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
use helm_api::{Command, FavoritesImportState, Query, QueryResult};
use serde_json::json;
use std::{
    fs,
    time::{Duration, Instant},
};

#[test]
fn favorites_interchange_terminal_shell_publishes_apply_export_and_undo() {
    let root = tempfile::tempdir().unwrap();
    let app = crate::test_support::open_isolated_app(root.path());
    let state = &app.shell;
    let source = root.path().join("source.ini");
    fs::write(
        &source,
        format!(
            "[DirMenu]\nmenu1=Terminal import\ncmd1=cd {}\n",
            root.path().display()
        ),
    )
    .unwrap();
    let execute = |id: &str, args| {
        state.dispatch_command(Command::Execute {
            id: id.into(),
            args,
            binding_chord: None,
        })
    };
    let Some(QueryResult::FavoritesImportStarted(started)) = execute(
        "hotlist.import.preview",
        json!({"source":"total_commander","path":source}),
    )
    .unwrap() else {
        panic!("preview identity")
    };
    assert_eq!(started.state, FavoritesImportState::Pending);
    let deadline = Instant::now() + Duration::from_secs(15);
    let window = loop {
        let QueryResult::FavoritesImportPreview(window) = state
            .with_workspace(|ws, reg, km| {
                helm_core::handle_query(
                    Some(ws),
                    reg,
                    km,
                    Query::FavoritesImportPreview {
                        preview: started.preview.clone(),
                        offset: 0,
                        len: 50,
                        status: None,
                    },
                )
            })
            .unwrap()
        else {
            panic!("preview")
        };
        if window.state != FavoritesImportState::Pending {
            break window;
        }
        assert!(Instant::now() < deadline, "worker watchdog");
        std::thread::yield_now();
    };
    assert_eq!(window.state, FavoritesImportState::Ready);
    let Some(QueryResult::FavoritesImportApplied(applied)) = execute(
        "hotlist.import.apply",
        json!({"preview":started.preview,"expected_revision":window.store_revision}),
    )
    .unwrap() else {
        panic!("applied")
    };
    let QueryResult::Hotlist(live) = state
        .with_workspace(|ws, reg, km| helm_core::handle_query(Some(ws), reg, km, Query::hotlist()))
        .unwrap()
    else {
        panic!("live collection")
    };
    assert_eq!(live.entries.len(), 1);
    assert_eq!(live.entries[0].name, "Terminal import");
    assert_eq!(applied.favorite_ids, vec![live.entries[0].id.clone()]);
    let store = state.with_workspace(|ws, _, _| ws.hotlist_store().unwrap().clone());
    assert_eq!(store.load().unwrap().entries()[0].id, live.entries[0].id);
    let destination = root.path().join("portable.toml");
    let Some(QueryResult::FavoritesExported(exported)) = execute(
        "hotlist.export",
        json!({"format":"helm","path":destination}),
    )
    .unwrap() else {
        panic!("exported")
    };
    assert_eq!(exported.written, live.entries.len() as u64);
    assert!(fs::read_to_string(destination)
        .unwrap()
        .contains("Terminal import"));
    execute("hotlist.undo",json!({"expected_revision":applied.revision,"mutation":{"kind":"undo","token":applied.undo_token.unwrap()}})).unwrap();
    assert!(store.load().unwrap().entries().is_empty());
}
