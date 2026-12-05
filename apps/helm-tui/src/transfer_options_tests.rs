#![allow(clippy::unwrap_used, clippy::panic)]
use super::*;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::backend::TestBackend;
use std::time::{Duration, Instant};

fn key(app: &mut App, code: KeyCode) {
    app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
}

fn type_text(app: &mut App, text: &str) {
    for ch in text.chars() {
        key(app, KeyCode::Char(ch));
    }
}

fn clear_text(app: &mut App) {
    app.handle_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
}

fn render(app: &mut App) -> String {
    let mut terminal = ratatui::Terminal::new(TestBackend::new(100, 34)).unwrap();
    let frame = terminal.draw(|frame| app.draw(frame)).unwrap();
    frame
        .buffer
        .content
        .chunks(100)
        .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

fn matching_lines(text: &str, labels: &[&str]) -> String {
    text.lines()
        .filter_map(|line| {
            let line = line.rsplit('│').nth(1).unwrap_or(line).trim();
            labels
                .iter()
                .any(|label| line.contains(label))
                .then_some(line)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn eventually<T>(mut check: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        if let Some(result) = check() {
            return result;
        }
        assert!(Instant::now() < deadline, "fixture did not settle");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn keyboard_filter_and_limit_use_the_transfer_dialog() {
    let root = tempfile::tempdir().unwrap();
    let destination = tempfile::tempdir().unwrap();
    let matching = "chosen.rs";
    let payload = "selected payload";
    std::fs::write(root.path().join(matching), payload).unwrap();
    std::fs::write(root.path().join("excluded.txt"), "leave in source").unwrap();
    let mut app = crate::test_support::open_isolated_app(root.path());
    eventually(|| {
        app.shell.with_workspace(|ws, _, _| {
            ws.column(PaneSide::Left)
                .active()
                .file()
                .unwrap()
                .session()
                .is_complete()
                .then_some(())
        })
    });
    app.shell
        .with_workspace_mut(|ws, _| ws.select_all().unwrap());
    app.open_transfer(helm_api::TransferOperation::Copy);
    clear_text(&mut app);
    type_text(
        &mut app,
        &helm_vfs::VPath::from_os_path(destination.path())
            .unwrap()
            .to_string(),
    );
    eventually(|| {
        render(&mut app)
            .contains("Directory: items keep")
            .then_some(())
    });
    key(&mut app, KeyCode::Tab);
    type_text(&mut app, "*.rs | target/ | x");
    assert!(render(&mut app).contains("extra `|`"));
    key(&mut app, KeyCode::Enter);
    assert!(app.query_jobs().unwrap().is_empty());
    clear_text(&mut app);
    type_text(&mut app, "*.rs | target/");
    key(&mut app, KeyCode::Tab);
    key(&mut app, KeyCode::Char(' '));
    key(&mut app, KeyCode::Tab);
    clear_text(&mut app);
    type_text(&mut app, "1K");
    key(&mut app, KeyCode::Enter);
    assert!(app.query_jobs().unwrap().is_empty());
    assert!(render(&mut app).contains("Use 64 KiB/s to 100 GiB/s"));
    clear_text(&mut app);
    type_text(&mut app, "1M");

    let text = render(&mut app);
    let excerpt = text
        .lines()
        .filter_map(|line| {
            let line = line.split('│').nth(1)?.trim_end();
            [
                "Options",
                "Filter:",
                "Verify:",
                "Speed limit:",
                "Include files:",
                "Exclude files:",
                "Exclude folders:",
                "before filtering",
                "Copies will be verified",
            ]
            .iter()
            .any(|label| line.contains(label))
            .then_some(line)
        })
        .collect::<Vec<_>>()
        .join("\n");
    insta::assert_snapshot!("copy_options", excerpt);

    key(&mut app, KeyCode::Enter);
    let job = eventually(|| {
        app.poll_transfer();
        app.query_jobs()
            .unwrap()
            .into_iter()
            .find(|job| job.state.is_terminal())
    });
    let outcome = job.transfer.unwrap().progress;
    assert_eq!(job.state, JobState::Completed);
    assert_eq!(outcome.verified_files, 1);
    assert_eq!(outcome.filter_counts.unwrap().files_excluded, 1);
    assert_eq!(
        app.query_transfer_detail(job.id).unwrap().job_speed_limit,
        Some(1024 * 1024)
    );
    assert_eq!(
        std::fs::read_to_string(destination.path().join(matching)).unwrap(),
        payload
    );
    assert!(!destination.path().join("excluded.txt").exists());

    app.open_jobs_panel().unwrap();
    app.switch_jobs_view(QueueView::History);
    let history = render(&mut app);
    assert!(history.contains("1 excluded"));
    assert!(history.contains("1 verified"));
    key(&mut app, KeyCode::Char('d'));
    let details = render(&mut app);
    assert!(details.contains("Every file verified"));
    assert!(details.contains("Exclude folders: target"));
}

#[test]
fn settings_search_and_reset_use_the_shared_store() {
    let root = tempfile::tempdir().unwrap();
    let mut app = crate::test_support::open_isolated_app_with_settings(
        root.path(),
        "version = 1\n[transfer]\nverify = true\nspeed_limit = 1048576\n",
    );
    app.open_settings().unwrap();
    key(&mut app, KeyCode::Left);
    type_text(&mut app, "bandwidth");
    let text = render(&mut app);
    assert!(text.contains("Copy and move"));
    assert!(text.contains("Verify copies"));
    assert!(text.contains("Speed limit for all transfers"));
    insta::assert_snapshot!(
        "copy_and_move_settings",
        matching_lines(
            &text,
            &[
                "Copy and move",
                "Verify copies",
                "Speed limit for all transfers",
                "Reset to default",
                "Read each copied file back",
                "Copies take about twice",
                "Caps the combined speed",
                "running transfers.",
            ]
        )
    );
    key(&mut app, KeyCode::Down);
    key(&mut app, KeyCode::Char('0'));
    assert!(!app.query_settings().unwrap().transfer.unwrap().verify);
    key(&mut app, KeyCode::Down);
    key(&mut app, KeyCode::Char('0'));
    assert_eq!(
        app.query_settings().unwrap().transfer.unwrap().speed_limit,
        None
    );
}

#[test]
fn parked_job_limit_changes_on_engine_confirmation_and_a_refusal_keeps_it() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source");
    let target = root.path().join("target");
    std::fs::write(&source, "a new copy").unwrap();
    std::fs::write(&target, "existing file").unwrap();
    let mut app = crate::test_support::open_isolated_app(root.path());
    let path = |path: &std::path::Path| {
        helm_api::VPathRepr::from(helm_vfs::VPath::from_os_path(path).unwrap().to_string())
    };
    let result = app
        .shell
        .dispatch_command(Command::SubmitJob {
            submission: helm_api::JobSubmission::CopyTo {
                source: path(&source),
                target: path(&target),
                options: Default::default(),
            },
            conflict: helm_api::ConflictPolicy::Ask,
            error: helm_api::ErrorPolicy::Continue,
        })
        .unwrap();
    let Some(QueryResult::JobQueued(id)) = result else {
        panic!("copy did not enqueue");
    };
    let parked = eventually(|| {
        app.query_job(id)
            .unwrap()
            .filter(|job| job.state == JobState::AwaitingDecision)
    });
    app.mode = UiMode::Jobs {
        selected: Some(id),
        scroll: 0,
        view: JobPanelView::Details { files_offset: None },
    };
    app.inspected_job = Some(parked.clone());
    app.job_cache.insert(id, parked);
    assert!(render(&mut app).contains("Job speed limit: No limit"));
    key(&mut app, KeyCode::Char('s'));
    type_text(&mut app, "2M");
    assert!(render(&mut app).contains("Job speed limit: No limit"));
    key(&mut app, KeyCode::Enter);
    assert!(render(&mut app).contains("Job speed limit: 2 MiB/s"));
    insta::assert_snapshot!(
        "confirmed_job_limit",
        matching_lines(
            &render(&mut app),
            &["speed limit", "verification failures",]
        )
    );
    key(&mut app, KeyCode::Char('s'));
    type_text(&mut app, "off");
    app.shell
        .dispatch_command(Command::CancelJob { job: id })
        .unwrap();
    eventually(|| {
        app.query_job(id)
            .unwrap()
            .filter(|job| job.state.is_terminal())
    });
    key(&mut app, KeyCode::Enter);
    assert!(app
        .job_limit_error
        .as_ref()
        .is_some_and(|(job, error)| *job == id
            && error.contains("cannot change the speed limit of finished job")));
    assert_eq!(
        app.query_transfer_detail(id).unwrap().job_speed_limit,
        Some(2 * 1024 * 1024)
    );
}
