//! F9: interchange contracts are typed and generated alongside the paired API.
use helm_api::{ApiErrorKind, PublicApiSurface, Query, QueryResult};
use serde_json::{json, Value};

#[test]
fn favorites_import_preview_query_defaults_to_a_bounded_page() {
    let query: Query = serde_json::from_value(json!({
        "FavoritesImportPreview": {"preview":"preview-1"}
    }))
    .expect("F9 preview query must be part of API v2");
    let encoded = serde_json::to_value(query).expect("encode");
    assert_eq!(encoded["FavoritesImportPreview"]["offset"], json!(0));
    assert_eq!(encoded["FavoritesImportPreview"]["len"], json!(50));
    assert_eq!(encoded["FavoritesImportPreview"]["status"], Value::Null);
}

#[test]
fn favorites_import_has_distinct_typed_failures() {
    for error in [
        json!({"kind":"stale_preview","preview":"old-preview"}),
        json!({"kind":"revision_conflict","expected":"r1","current":"r2"}),
        json!({"kind":"digest_conflict","expected":"01".repeat(32),"current":"02".repeat(32)}),
        json!({"kind":"nothing_selected"}),
        json!({"kind":"no_store"}),
        json!({"kind":"store_load_failed"}),
        json!({"kind":"destination_exists"}),
        json!({"kind":"forbidden_destination"}),
    ] {
        let value = json!({"FavoritesInterchange":{"error":error}});
        let decoded: ApiErrorKind =
            serde_json::from_value(value.clone()).expect("typed F9 failure");
        assert_eq!(serde_json::to_value(decoded).expect("encode"), value);
    }
}

#[test]
fn favorites_import_results_carry_identity_and_created_ids() {
    for value in [
        json!({"FavoritesImportStarted":{"preview":"p1","state":"pending"}}),
        json!({"FavoritesImportApplied":{"preview":"p1","favorite_ids":["f1"],
            "group_ids":["g1"],"revision":"r2","undo_token":"u1"}}),
        json!({"FavoritesImportCancelled":{"preview":"p1"}}),
        json!({"FavoritesExported":{"format":"helm","written":1,"dropped":{
            "groups":0,"aliases":0,"quick_keys":0,"pairs":0,"dynamic_targets":0,"unresolved":0}}}),
    ] {
        let decoded: QueryResult = serde_json::from_value(value.clone()).expect("typed F9 outcome");
        assert_eq!(serde_json::to_value(decoded).expect("encode"), value);
    }
}

#[test]
fn favorites_interchange_schema_contains_command_and_candidate_contracts() {
    let schema = serde_json::to_value(schemars::schema_for!(PublicApiSurface)).expect("schema");
    for name in [
        "FavoritesImportPreviewArgs",
        "FavoritesImportApplyArgs",
        "FavoritesImportCancelArgs",
        "FavoritesExportArgs",
        "FavoritesImportCandidate",
        "FavoritesImportNote",
        "FavoritesImportStatus",
        "FavoritesInterchangeError",
    ] {
        assert!(
            schema["definitions"].get(name).is_some(),
            "missing schema for {name}"
        );
    }
    assert!(
        schema["definitions"]["FavoritesImportPreviewWindow"]["properties"]
            .get("note_counts")
            .is_some(),
        "note totals must describe the whole preview, not its current page"
    );
}

#[test]
fn favorites_import_variables_schema_limits_the_object_property_count() {
    let schema = serde_json::to_value(schemars::schema_for!(PublicApiSurface)).expect("schema");
    assert_eq!(
        schema["definitions"]["FavoritesImportOptions"]["properties"]["variables"]["maxProperties"],
        json!(helm_api::FAVORITES_IMPORT_MAX_VARIABLES),
        "the generated variables object must enforce the published variable count limit"
    );
}
