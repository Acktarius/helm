#![allow(clippy::expect_used)]

use helm_api::{
    BreadcrumbItem, PaneChromeSnapshot, ProviderKind, SortDirection, SortKey, VPathRepr,
};

#[test]
fn pane_chrome_dto_round_trips_as_bounded_metadata_only() {
    let snapshot = PaneChromeSnapshot {
        path: VPathRepr::from("/one"),
        breadcrumbs: vec![
            BreadcrumbItem {
                label: "/".into(),
                target: VPathRepr::from("/"),
            },
            BreadcrumbItem {
                label: "one".into(),
                target: VPathRepr::from("/one"),
            },
        ],
        provider_kind: ProviderKind::Local,
        provider_label: "Work disk".into(),
        sort_key: SortKey::Name,
        sort_direction: SortDirection::Asc,
        filter: Some("*.rs".into()),
    };
    let json = serde_json::to_string(&snapshot).expect("serialize");
    assert!(!json.contains("\"rows\""));
    assert!(!json.contains("\"total\""));
    assert_eq!(
        serde_json::from_str::<PaneChromeSnapshot>(&json).expect("round trip"),
        snapshot
    );
}
