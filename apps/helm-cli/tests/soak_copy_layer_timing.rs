//! Hidden full-scale layer-timing diagnostic for F79.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::process::Command;

#[test]
fn diagnostic_copies_the_same_nonempty_large_subset_through_all_three_layers() {
    let fixture_parent = tempfile::tempdir().expect("fixture parent");
    let output = Command::new(env!("CARGO_BIN_EXE_helm-cli"))
        .args([
            "soak",
            "_copy-layer-timing",
            "--profile",
            "full",
            "--fixture-dir",
            fixture_parent.path().to_str().expect("utf8 fixture path"),
        ])
        // Use the production full-profile ForestSpec/size mix, only reducing
        // its entry count to the first scale guaranteed to select a large file.
        .env("HELM_SOAK_COPY_TREE_MICRO_ENTRIES", "10000")
        .output()
        .expect("diagnostic must spawn");

    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let report: serde_json::Value = serde_json::from_slice(&output.stdout)
        .expect("diagnostic stdout must be exactly one JSON document");
    let file_count = report["file_count"].as_u64().expect("file_count");
    let total_bytes = report["total_bytes"].as_u64().expect("total_bytes");
    assert!(file_count > 0, "the measured subset must not be empty");
    assert!(total_bytes > 0, "the measured subset must carry real bytes");
    assert_eq!(report["profile"], "full");
    assert!(report["large_file_threshold_bytes"].as_u64().unwrap() > 0);
    assert!(report["provenance"]["hostname"].as_str().is_some());
    assert!(report["provenance"]["os"].as_str().is_some());
    assert!(report["provenance"]["rustc_version"].as_str().is_some());
    assert!(report["provenance"]["git_commit"].as_str().is_some());

    let layers = report["layers"].as_array().expect("layers array");
    let names: Vec<&str> = layers
        .iter()
        .map(|layer| layer["name"].as_str().expect("layer name"))
        .collect();
    assert_eq!(
        names,
        vec!["native_cp", "local_provider_fast_copy", "helm_ops_queue"],
        "omitting or bypassing a required layer must fail"
    );
    for layer in layers {
        assert_eq!(layer["copied_files"].as_u64(), Some(file_count));
        assert_eq!(layer["copied_bytes"].as_u64(), Some(total_bytes));
        assert!(layer["seconds"].as_f64().is_some_and(|v| v > 0.0));
        assert!(layer["bytes_per_second"].as_f64().is_some_and(|v| v > 0.0));
        assert!(
            layer["mechanisms"]
                .as_array()
                .is_some_and(|values| !values.is_empty()),
            "every layer must honestly name its mechanism"
        );
    }
    assert_eq!(
        report["ordering"],
        "native_cp,local_provider_fast_copy,helm_ops_queue"
    );
    #[cfg(unix)]
    let expected_cache_treatment = "sync_before_each_layer;page_cache_not_dropped";
    #[cfg(not(unix))]
    let expected_cache_treatment = "platform_sync_unavailable;page_cache_not_dropped";
    assert_eq!(report["cache_treatment"], expected_cache_treatment);
}
