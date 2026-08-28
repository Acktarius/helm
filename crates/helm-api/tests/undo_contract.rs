use helm_api::{ApiError, ApiErrorKind, JobId, UndoInfo, UndoState};
use schemars::schema_for;
use serde_json::{json, Value};

#[test]
fn undo_states_round_trip_and_match_generated_schema() {
    let fixtures = [
        (UndoState::Empty, "Empty"),
        (UndoState::Busy, "Busy"),
        (UndoState::Ready, "Ready"),
        (UndoState::Unavailable, "Unavailable"),
    ];

    for (state, wire_name) in &fixtures {
        let encoded = serde_json::to_value(state).expect("undo state serializes");
        assert_eq!(encoded, json!(wire_name));
        let decoded: UndoState = serde_json::from_value(encoded).expect("undo state deserializes");
        assert_eq!(decoded, *state);
    }

    let expected_wire_names: Vec<_> = fixtures.iter().map(|(_, name)| *name).collect();
    let schema =
        serde_json::to_value(schema_for!(UndoState)).expect("undo state schema serializes");
    assert_eq!(collect_string_enum_values(&schema), expected_wire_names);
}

#[test]
fn undo_info_round_trips_as_bounded_frontend_neutral_metadata() {
    let fixtures = [
        UndoInfo {
            state: UndoState::Empty,
            source_job_id: None,
            operation_label: None,
            disabled_reason: Some("Nothing to undo".into()),
        },
        UndoInfo {
            state: UndoState::Busy,
            source_job_id: None,
            operation_label: None,
            disabled_reason: Some("Wait for active file operations".into()),
        },
        UndoInfo {
            state: UndoState::Ready,
            source_job_id: Some(JobId::new(41)),
            operation_label: Some("copy".into()),
            disabled_reason: None,
        },
        UndoInfo {
            state: UndoState::Unavailable,
            source_job_id: Some(JobId::new(42)),
            operation_label: Some("permanent delete".into()),
            disabled_reason: Some("Permanent delete cannot be undone".into()),
        },
    ];

    for info in fixtures {
        let encoded = serde_json::to_value(&info).expect("undo info serializes");
        assert!(encoded.get("pane").is_none());
        assert!(encoded.get("effects").is_none());
        assert!(encoded.get("receipt").is_none());
        let decoded: UndoInfo = serde_json::from_value(encoded).expect("undo info deserializes");
        assert_eq!(decoded, info);
    }

    let schema = serde_json::to_value(schema_for!(UndoInfo)).expect("undo info schema serializes");
    let properties = schema
        .pointer("/properties")
        .and_then(Value::as_object)
        .expect("undo info schema has object properties");
    assert!(properties.contains_key("state"));
    assert!(properties.contains_key("source_job_id"));
    assert!(properties.contains_key("operation_label"));
    assert!(properties.contains_key("disabled_reason"));
    assert!(!properties.contains_key("pane"));
    assert!(!properties.contains_key("effects"));
    assert!(!properties.contains_key("receipt"));
}

#[test]
fn undo_error_kinds_round_trip_and_match_generated_schema() {
    let fixtures = [
        (ApiErrorKind::UndoEmpty, "UndoEmpty", None),
        (ApiErrorKind::UndoBusy, "UndoBusy", None),
        (
            ApiErrorKind::UndoUnsupported,
            "UndoUnsupported",
            Some("file:///deleted"),
        ),
        (
            ApiErrorKind::UndoStaleState,
            "UndoStaleState",
            Some("file:///changed"),
        ),
    ];

    for (kind, wire_name, target) in &fixtures {
        let error = ApiError {
            kind: kind.clone(),
            target: target.map(str::to_owned),
            reason: format!("{wire_name} reason"),
            action: Some(format!("{wire_name} action")),
        };
        let encoded = serde_json::to_value(&error).expect("undo error serializes");
        assert_eq!(encoded.pointer("/kind"), Some(&json!(wire_name)));
        let decoded: ApiError = serde_json::from_value(encoded).expect("undo error deserializes");
        assert_eq!(decoded, error);
    }

    let schema =
        serde_json::to_value(schema_for!(ApiErrorKind)).expect("API error kind schema serializes");
    let schema_enum_values = collect_string_enum_values(&schema);
    let expected_wire_names: Vec<_> = fixtures.iter().map(|(_, name, _)| *name).collect();
    for expected in expected_wire_names {
        assert!(
            schema_enum_values.contains(&expected),
            "API error kind schema is missing {expected}"
        );
    }
}

fn collect_string_enum_values(value: &Value) -> Vec<&str> {
    let mut values = Vec::new();
    match value {
        Value::Object(object) => {
            if let Some(entries) = object.get("enum").and_then(Value::as_array) {
                values.extend(entries.iter().filter_map(Value::as_str));
            }
            for nested in object.values() {
                values.extend(collect_string_enum_values(nested));
            }
        }
        Value::Array(array) => {
            for nested in array {
                values.extend(collect_string_enum_values(nested));
            }
        }
        _ => {}
    }
    values
}
