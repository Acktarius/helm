//! Integration test for `helm-cli drives`: enumerated mount roots must be
//! REAL, listable filesystem paths, not merely non-empty text.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::path::Path;
use std::process::Command;

#[test]
fn drives_prints_at_least_one_real_listable_root() {
    let output = Command::new(env!("CARGO_BIN_EXE_helm-cli"))
        .arg("drives")
        .output()
        .expect("helm-cli drives must spawn and run to completion");

    assert!(
        output.status.success(),
        "stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let roots: Vec<&str> = stdout.lines().filter(|l| !l.is_empty()).collect();
    assert!(
        !roots.is_empty(),
        "expected at least one enumerated mount root, got empty output"
    );
    for root in &roots {
        let path = Path::new(root);
        assert!(
            path.exists(),
            "printed root `{root}` must be a real, existing filesystem path"
        );
        assert!(
            path.read_dir().is_ok(),
            "printed root `{root}` must be listable (a real mount root, not a dangling entry)"
        );
    }
}
