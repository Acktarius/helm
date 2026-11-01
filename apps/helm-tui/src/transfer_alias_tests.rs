use super::*;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
fn settle(app: &mut App) {
    for _ in 0..100_000 {
        app.poll_transfer();
        if app.transfer_worker.is_none() && app.transfer_dialog.as_ref().is_some_and(|d| !d.dirty) {
            return;
        }
        std::thread::yield_now();
    }
    panic!("transfer probe did not settle");
}
#[test]
fn alias_transfer_field_preserves_raw_preview_completion_and_real_copy() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(temp.path().join("chosen"), b"tui alias payload").unwrap();
    let out = temp.path().join("archive");
    std::fs::create_dir(&out).unwrap();
    let stores = tempfile::tempdir().unwrap();
    let mut app = crate::test_support::open_isolated_app(temp.path());
    app.shell.with_workspace_mut(|ws, _| {
        while !ws
            .column(PaneSide::Left)
            .active()
            .file()
            .unwrap()
            .session()
            .is_complete()
        {
            std::thread::yield_now();
        }
        let target = helm_core::favorite_local_target(
            &helm_vfs::VPath::from_os_path(&std::fs::canonicalize(&out).unwrap()).unwrap(),
        );
        let mut row = helm_api::FavoriteRecord::folder("archive", "TUI archive", target);
        row.alias = Some("archive".into());
        let store = helm_core::FavoriteStore::at(stores.path().join("hotlist.toml"));
        store
            .mutate(None, helm_api::FavoriteMutation::Add { record: row })
            .unwrap();
        ws.attach_hotlist_store(store).unwrap();
        ws.select_by_pattern("chosen").unwrap();
    });
    app.open_transfer(TransferOperation::Copy);
    settle(&mut app);
    app.handle_transfer_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
    for c in "@ar".chars() {
        app.handle_transfer_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    settle(&mut app);
    app.handle_transfer_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
    settle(&mut app);
    assert_eq!(
        app.transfer_dialog.as_ref().unwrap().destination,
        "@archive/"
    );
    let validation = app
        .transfer_dialog
        .as_ref()
        .unwrap()
        .validation
        .as_ref()
        .unwrap();
    assert_eq!(validation.alias.as_ref().unwrap().label, "TUI archive");
    assert_eq!(
        validation.interpretation,
        Some(TransferInterpretation::Directory)
    );
    app.handle_transfer_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    for _ in 0..100_000 {
        app.poll_transfer();
        if app.transfer_dialog.is_none() && out.join("chosen").exists() {
            break;
        }
        std::thread::yield_now();
    }
    assert!(
        app.transfer_dialog.is_none(),
        "{:?}",
        app.transfer_dialog
            .as_ref()
            .map(|d| (&d.error, &d.validation))
    );
    assert_eq!(
        std::fs::read(out.join("chosen")).unwrap(),
        b"tui alias payload"
    );
    app.shell
        .with_workspace(|ws, _, _| assert_eq!(ws.engine().unwrap().jobs().len(), 1));
}

#[test]
fn alias_transfer_stale_refusal_redisplays_new_target_before_second_enter() {
    let source = tempfile::tempdir().unwrap();
    let stores = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let changed = tempfile::tempdir().unwrap();
    std::fs::write(source.path().join("chosen"), b"second deliberate enter").unwrap();
    let mut app = crate::test_support::open_isolated_app(source.path());
    let row = |folder: &std::path::Path| {
        let target = helm_core::favorite_local_target(
            &helm_vfs::VPath::from_os_path(&std::fs::canonicalize(folder).unwrap()).unwrap(),
        );
        let mut row = helm_api::FavoriteRecord::folder("archive", "Current archive", target);
        row.alias = Some("archive".into());
        row
    };
    let store = helm_core::FavoriteStore::at(stores.path().join("favorites.toml"));
    store
        .mutate(
            None,
            helm_api::FavoriteMutation::Add {
                record: row(out.path()),
            },
        )
        .unwrap();
    app.shell.with_workspace_mut(|ws, _| {
        while !ws
            .column(PaneSide::Left)
            .active()
            .file()
            .unwrap()
            .session()
            .is_complete()
        {
            std::thread::yield_now();
        }
        ws.attach_hotlist_store(store.clone()).unwrap();
        ws.select_by_pattern("chosen").unwrap();
    });
    app.open_transfer(TransferOperation::Copy);
    settle(&mut app);
    app.handle_transfer_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
    for c in "@archive".chars() {
        app.handle_transfer_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    settle(&mut app);
    let capture = app.transfer_dialog.as_ref().unwrap().draft.capture;
    store
        .mutate(
            None,
            helm_api::FavoriteMutation::Edit {
                record: row(changed.path()),
            },
        )
        .unwrap();
    app.shell
        .with_workspace_mut(|ws, _| ws.attach_hotlist_store(store).unwrap());
    app.handle_transfer_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    settle(&mut app);
    let dialog = app.transfer_dialog.as_ref().unwrap();
    assert_eq!(dialog.draft.capture, capture);
    assert_eq!(dialog.destination, "@archive");
    let changed_target = helm_core::favorite_local_target(
        &helm_vfs::VPath::from_os_path(&std::fs::canonicalize(changed.path()).unwrap()).unwrap(),
    );
    assert_eq!(
        dialog
            .validation
            .as_ref()
            .and_then(|v| v.alias.as_ref())
            .map(|a| &a.target),
        Some(&changed_target)
    );
    assert!(dialog.error.is_some());
    app.shell
        .with_workspace(|ws, _, _| assert!(ws.engine().unwrap().jobs().is_empty()));
    assert!(!out.path().join("chosen").exists());
    assert!(!changed.path().join("chosen").exists());
    app.handle_transfer_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    for _ in 0..100_000 {
        app.poll_transfer();
        if app.transfer_dialog.is_none()
            && app.shell.with_workspace(|ws, _, _| {
                ws.engine()
                    .unwrap()
                    .jobs()
                    .iter()
                    .any(|job| job.state.is_terminal())
            })
        {
            break;
        }
        std::thread::yield_now();
    }
    assert!(app.transfer_dialog.is_none());
    assert_eq!(
        std::fs::read(changed.path().join("chosen")).unwrap(),
        b"second deliberate enter"
    );
    app.shell.with_workspace(|ws, _, _| {
        let jobs = ws.engine().unwrap().jobs();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].state, helm_api::JobState::Completed);
    });
}
