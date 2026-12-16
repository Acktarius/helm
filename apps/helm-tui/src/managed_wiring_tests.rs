//! Tool wiring row in Settings → Managed Folders: keys produce wiring requests,
//! and the reports Helm returns are shown before anything is applied.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use helm_api::{
    ManagedScheduleState, ManagedSettingsSnapshot, ManagedWiringAction, ManagedWiringItem,
    ManagedWiringReport, ManagedWiringRequest, ManagedWiringState,
};

use crate::managed_settings::{Action, Entry, ManagedSettings};

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

#[test]
fn storage_setup_needs_no_managed_location() {
    let mut settings = ManagedSettings::default();
    settings.install(Ok(snapshot()));
    assert!(matches!(
        settings.activate(0, "", false),
        Some(Action::Storage(_))
    ));
    settings.storage_report(helm_api::StorageReport::default());
    for c in "/projects".chars() {
        settings.handle_key(key(KeyCode::Char(c)));
    }
    let Some(Action::Storage(preview)) = settings.handle_key(key(KeyCode::Enter)) else {
        panic!("missing preview")
    };
    assert_eq!(preview.action, helm_api::StorageAction::Configure);
    assert_eq!(preview.keep_free, "15G");
    assert!(preview.dry_run && !preview.yes && !preview.automatic);
    assert!(settings.handle_key(key(KeyCode::Enter)).is_none());
    settings.storage_report(helm_api::StorageReport {
        enabled: true,
        ..Default::default()
    });
    let Some(Action::Storage(apply)) = settings.handle_key(key(KeyCode::Enter)) else {
        panic!("missing confirmation")
    };
    assert!(apply.yes && !apply.dry_run);
    assert_eq!(apply.watch, preview.watch);
}

#[test]
fn storage_repair_and_cleanup_require_keyboard_review() {
    use helm_api::{StorageAction, StorageReport};
    let mut settings = ManagedSettings::default();
    settings.install(Ok(snapshot()));
    settings.activate(0, "", false);
    let status = StorageReport {
        enabled: true,
        scheduled_requested: true,
        health: "Schedule needs repair".into(),
        ..Default::default()
    };
    settings.storage_report(status.clone());
    assert!(settings
        .editor_lines()
        .join(" ")
        .contains("Schedule needs repair"));
    let Some(Action::Storage(repair)) = settings.handle_key(key(KeyCode::Char('p'))) else {
        panic!("missing repair preview")
    };
    assert!(repair.dry_run && !repair.yes && repair.action == StorageAction::Repair);
    settings.storage_report(status.clone());
    assert!(settings.handle_key(key(KeyCode::Esc)).is_none());
    settings.activate(0, "", false);
    settings.storage_report(status.clone());
    let Some(Action::Storage(preview)) = settings.handle_key(key(KeyCode::Char('f'))) else {
        panic!("missing cleanup preview")
    };
    assert!(preview.dry_run && !preview.yes && preview.action == StorageAction::Clean);
    settings.storage_report(StorageReport {
        estimated: 42,
        plan: Some("reviewed".into()),
        ..status
    });
    let Some(Action::Storage(clean)) = settings.handle_key(key(KeyCode::Enter)) else {
        panic!("missing confirmation")
    };
    assert!(clean.yes && clean.plan.as_deref() == Some("reviewed"));
    let Some(Action::Storage(stop)) = settings.handle_key(key(KeyCode::Char('c'))) else {
        panic!("missing stop request")
    };
    assert!(stop.action == StorageAction::Cancel && stop.yes);
}

fn snapshot() -> ManagedSettingsSnapshot {
    ManagedSettingsSnapshot {
        descriptions: Vec::new(),
        values: Vec::new(),
        tools: Vec::new(),
        kinds: Vec::new(),
        schedule: ManagedScheduleState {
            installed: false,
            backend: None,
            task_name: None,
            unavailable_reason: None,
        },
    }
}

fn entry(id: &str, label: &str, state: ManagedWiringState) -> ManagedWiringItem {
    ManagedWiringItem {
        id: id.into(),
        label: label.into(),
        state,
        previous: None,
        target: None,
        detail: format!("{label} detail"),
        fix: None,
        changed: false,
        vars: Vec::new(),
    }
}

fn report(request: &ManagedWiringRequest, items: Vec<ManagedWiringItem>) -> ManagedWiringReport {
    ManagedWiringReport {
        action: request.action,
        dry_run: request.dry_run,
        items,
        system_temp: request.system_temp.unwrap_or(false),
        cli_path: None,
        probe: "not run".into(),
        restart_needed: false,
    }
}

fn wiring_index(settings: &ManagedSettings) -> usize {
    settings
        .entries("")
        .iter()
        .position(|entry| matches!(entry, Entry::Wiring(_)))
        .expect("a Tool wiring row")
}

fn request(action: Option<Action>) -> ManagedWiringRequest {
    match action {
        Some(Action::Wiring(request)) => request,
        other => panic!("expected a wiring request, got {other:?}"),
    }
}

/// Open the Tool wiring screen and answer its status check.
fn opened() -> ManagedSettings {
    let mut settings = ManagedSettings::default();
    settings.install(Ok(snapshot()));
    let index = wiring_index(&settings);
    let status = request(settings.activate(index, "", false));
    assert_eq!(status.action, ManagedWiringAction::Status);
    settings.wiring_report(report(
        &status,
        vec![
            entry(
                "user-env",
                "Tool cache folders for all programs",
                ManagedWiringState::Missing,
            ),
            entry(
                "claude-hook",
                "Claude Code session hook",
                ManagedWiringState::Ok,
            ),
        ],
    ));
    settings
}

#[test]
fn tool_wiring_row_checks_status_and_lists_every_item() {
    let mut settings = ManagedSettings::default();
    settings.install(Ok(snapshot()));
    let index = wiring_index(&settings);
    let label = settings.entries("")[index].label(settings.snapshot().unwrap());
    assert!(label.starts_with("Tool wiring"), "{label}");
    assert!(settings
        .entries("agent")
        .iter()
        .any(|e| matches!(e, Entry::Wiring(_))));

    let settings = opened();
    assert!(settings.editing());
    let lines = settings.editor_lines().join("\n");
    assert!(lines.contains("Missing"), "{lines}");
    assert!(
        lines.contains("Tool cache folders for all programs"),
        "{lines}"
    );
    assert!(lines.contains("Claude Code session hook"), "{lines}");
    let label = settings.entries("")[wiring_index(&settings)].label(settings.snapshot().unwrap());
    assert!(label.contains("1 to repair"), "{label}");
}

#[test]
fn repair_is_previewed_and_applied_only_on_enter() {
    let mut settings = opened();
    let dry = request(settings.handle_key(key(KeyCode::Char('r'))));
    assert_eq!(dry.action, ManagedWiringAction::Repair);
    assert!(dry.dry_run);
    assert_eq!(dry.system_temp, Some(false));

    let mut changed = entry(
        "user-env",
        "Tool cache folders for all programs",
        ManagedWiringState::Ok,
    );
    changed.previous = Some(ManagedWiringState::Missing);
    changed.changed = true;
    settings.wiring_report(report(&dry, vec![changed.clone()]));
    let lines = settings.editor_lines().join("\n");
    assert!(lines.contains("Missing → OK"), "{lines}");
    assert!(
        settings.footer().contains("Enter Apply"),
        "{}",
        settings.footer()
    );

    let apply = request(settings.handle_key(key(KeyCode::Enter)));
    assert_eq!(apply.action, ManagedWiringAction::Repair);
    assert!(!apply.dry_run);
    assert_eq!(apply.system_temp, Some(false));
    settings.wiring_report(report(&apply, vec![changed]));
    assert_eq!(settings.messages().0, Some("Tool wiring repaired"));
    assert!(!settings.footer().contains("Enter Apply"));
}

#[test]
fn remove_all_asks_first_and_esc_cancels_the_preview() {
    let mut settings = opened();
    let dry = request(settings.handle_key(key(KeyCode::Char('x'))));
    assert_eq!(dry.action, ManagedWiringAction::Remove);
    assert!(dry.dry_run);
    settings.wiring_report(report(&dry, Vec::new()));

    // Esc drops the preview but keeps the screen open; Enter then applies nothing.
    assert_eq!(settings.handle_key(key(KeyCode::Esc)), None);
    assert!(settings.editing());
    assert_eq!(settings.handle_key(key(KeyCode::Enter)), None);

    let dry = request(settings.handle_key(key(KeyCode::Char('x'))));
    settings.wiring_report(report(&dry, Vec::new()));
    let apply = request(settings.handle_key(key(KeyCode::Enter)));
    assert_eq!(apply.action, ManagedWiringAction::Remove);
    assert!(!apply.dry_run);
}

#[test]
fn system_temp_is_a_separate_choice_with_its_warning() {
    let mut settings = opened();
    assert!(!settings
        .editor_lines()
        .join("\n")
        .contains("cannot write temp files"));
    assert_eq!(settings.handle_key(key(KeyCode::Char('t'))), None);
    let lines = settings.editor_lines().join("\n");
    assert!(lines.contains("cannot write temp files"), "{lines}");
    let dry = request(settings.handle_key(key(KeyCode::Char('r'))));
    assert_eq!(dry.system_temp, Some(true));
}

/// Review 03: before a status report has arrived (or after it failed), repair
/// keeps the saved system-temp choice instead of turning it off.
#[test]
fn repair_after_a_failed_check_keeps_the_system_temp_choice() {
    let mut settings = ManagedSettings::default();
    settings.install(Ok(snapshot()));
    let index = wiring_index(&settings);
    request(settings.activate(index, "", false));
    settings.failed("no access to the user environment".into());

    let dry = request(settings.handle_key(key(KeyCode::Char('r'))));
    assert_eq!(dry.system_temp, None);
    settings.wiring_report(report(&dry, Vec::new()));
    let apply = request(settings.handle_key(key(KeyCode::Enter)));
    assert!(!apply.dry_run);
    assert_eq!(apply.system_temp, None);
}

#[test]
fn check_again_and_a_failed_check_are_reported() {
    let mut settings = opened();
    let again = request(settings.handle_key(key(KeyCode::Char('c'))));
    assert_eq!(again.action, ManagedWiringAction::Status);
    settings.failed("no access to the user environment".into());
    assert_eq!(
        settings.messages().1,
        Some("no access to the user environment")
    );
    assert!(settings.editing(), "the screen stays open after a failure");
}
