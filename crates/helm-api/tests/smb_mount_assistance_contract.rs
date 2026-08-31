use helm_api::{Query, QueryResult, SmbMountAssistance};
use schemars::schema_for;
use serde_json::{json, Value};

#[test]
fn smb_mount_assistance_query_and_result_have_exact_non_secret_wire_shapes() {
    let query = Query::SmbMountAssistance {
        host: "nas.local".into(),
        share: "Team Files".into(),
    };
    let encoded_query = serde_json::to_value(&query).expect("assistance query serializes");
    assert_eq!(
        encoded_query,
        json!({
            "SmbMountAssistance": {
                "host": "nas.local",
                "share": "Team Files"
            }
        })
    );
    assert_eq!(
        serde_json::from_value::<Query>(encoded_query).expect("assistance query deserializes"),
        query
    );

    let assistance = SmbMountAssistance {
        os: "linux".into(),
        url: "smb://nas.local/Team%20Files".into(),
        command: "gio mount 'smb://nas.local/Team%20Files'".into(),
    };
    let result = QueryResult::SmbMountAssistance(assistance.clone());
    let encoded_result = serde_json::to_value(&result).expect("assistance result serializes");
    assert_eq!(
        encoded_result,
        json!({
            "SmbMountAssistance": {
                "os": "linux",
                "url": "smb://nas.local/Team%20Files",
                "command": "gio mount 'smb://nas.local/Team%20Files'"
            }
        })
    );
    assert_eq!(
        serde_json::from_value::<QueryResult>(encoded_result)
            .expect("assistance result deserializes"),
        result
    );

    let schema = serde_json::to_value(schema_for!(SmbMountAssistance))
        .expect("assistance schema serializes");
    let properties = schema
        .pointer("/properties")
        .and_then(Value::as_object)
        .expect("assistance schema has object properties");
    let mut property_names: Vec<_> = properties.keys().map(String::as_str).collect();
    property_names.sort_unstable();
    assert_eq!(property_names, ["command", "os", "url"]);
}
