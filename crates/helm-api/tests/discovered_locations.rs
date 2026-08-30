use helm_api::{
    DiscoveredKind, DiscoveredLocationCandidate, DiscoveredLocations, DiscoveryError, Query,
    QueryResult,
};
use serde_json::json;

#[test]
fn discovered_locations_round_trip_keeps_typed_candidates_and_partial_errors() {
    let snapshot = DiscoveredLocations {
        candidates: vec![
            DiscoveredLocationCandidate {
                instance_name: "dev-box".into(),
                service_type: "_sftp-ssh._tcp.local.".into(),
                host: "dev-box.local.".into(),
                port: 22,
                kind: DiscoveredKind::Sftp,
                location_id: None,
                hint: "Connect with SFTP".into(),
            },
            DiscoveredLocationCandidate {
                instance_name: "office-nas".into(),
                service_type: "_smb._tcp.local.".into(),
                host: "nas.local.".into(),
                port: 445,
                kind: DiscoveredKind::Smb,
                location_id: Some("loc:/mnt/office-nas".into()),
                hint: "Open mounted share".into(),
            },
        ],
        errors: vec![DiscoveryError {
            service_type: "_smb._tcp.local.".into(),
            reason: "browse refused".into(),
        }],
    };

    assert_eq!(
        serde_json::to_value(Query::DiscoveredLocations).expect("query serializes"),
        json!("DiscoveredLocations")
    );

    let result = QueryResult::DiscoveredLocations(snapshot.clone());
    let value = serde_json::to_value(&result).expect("result serializes");
    assert_eq!(
        value.pointer("/DiscoveredLocations/candidates/0/kind"),
        Some(&json!("sftp"))
    );
    assert_eq!(
        value.pointer("/DiscoveredLocations/candidates/1/location_id"),
        Some(&json!("loc:/mnt/office-nas"))
    );
    assert_eq!(
        value.pointer("/DiscoveredLocations/errors/0/reason"),
        Some(&json!("browse refused"))
    );
    assert!(
        value
            .pointer("/DiscoveredLocations/candidates/0/password")
            .is_none(),
        "discovery candidates must carry no credentials"
    );

    let round_tripped: QueryResult = serde_json::from_value(value).expect("result deserializes");
    assert_eq!(round_tripped, result);
}
