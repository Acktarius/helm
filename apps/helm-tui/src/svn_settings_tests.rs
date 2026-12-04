use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use helm_api::{Query, QueryResult};
use ratatui::{backend::TestBackend, Terminal};

use super::{handle_query, App};

fn settings(app: &App, query: Query) -> (bool, bool) {
    let response = app
        .shell
        .with_workspace(|ws, registry, keymap| handle_query(Some(ws), registry, keymap, query))
        .unwrap();
    match response {
        QueryResult::SvnSettings { installed, enabled }
        | QueryResult::GitSettings {
            installed, enabled, ..
        } => (installed, enabled),
        other => panic!("expected VCS settings, got {other:?}"),
    }
}

fn draw(app: &mut App, terminal: &mut Terminal<TestBackend>) -> String {
    terminal.draw(|frame| app.draw(frame)).unwrap();
    terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|cell| cell.symbol())
        .collect()
}

#[test]
fn svn_settings_are_visible_when_installed_and_toggle_independently_of_git() {
    let disk = tempfile::tempdir().unwrap();
    let mut app = crate::test_support::open_isolated_app_with_settings(
        disk.path(),
        "version = 1\n[vcs]\ngit = true\n",
    );
    let svn_before = settings(&app, Query::SvnSettings);
    let git_before = settings(&app, Query::GitSettings);
    app.open_settings().unwrap();
    let mut terminal = Terminal::new(TestBackend::new(120, 24)).unwrap();
    let before = draw(&mut app, &mut terminal);
    assert_eq!(
        before.contains("Alt+G Enable SVN integration"),
        svn_before.0
    );
    assert_eq!(before.contains("Ctrl+G Disable Git"), git_before.0);
    let svn_key = KeyEvent::new(KeyCode::Char('g'), KeyModifiers::ALT);
    app.handle_key(svn_key);
    let svn_after = settings(&app, Query::SvnSettings);
    assert_eq!(svn_after, (svn_before.0, svn_before.0));
    assert_eq!(settings(&app, Query::GitSettings), git_before);
    if git_before.0 {
        app.handle_key(KeyEvent::new(KeyCode::Char('g'), KeyModifiers::CONTROL));
        assert_eq!(settings(&app, Query::GitSettings), (true, false));
        assert_eq!(settings(&app, Query::SvnSettings), svn_after);
    }
    let after = draw(&mut app, &mut terminal);
    assert_eq!(after.contains("Alt+G Disable SVN"), svn_before.0);
    assert_eq!(
        after.contains("Ctrl+G Enable Git integration"),
        git_before.0
    );
    app.handle_key(svn_key);
    assert_eq!(settings(&app, Query::SvnSettings), svn_before);
}
