#![allow(clippy::unwrap_used)] // Test fixture setup and assertions.

use std::path::Path;
use std::process::{Command, Output};

fn managed(config: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_helm-cli"));
    command.args(["managed", "--config-dir"]).arg(config);
    command
}

fn stdout(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn schedule_print_emits_user_scoped_definition_without_installing() {
    let dir = tempfile::tempdir().unwrap();
    let plain = stdout(
        managed(dir.path())
            .args(["schedule", "print"])
            .output()
            .unwrap(),
    );
    assert!(
        plain.contains("Nothing was installed."),
        "plain schedule print should confirm nothing was installed:\n{plain}"
    );
    assert!(
        plain.contains("run-scheduled"),
        "schedule print must target managed run-scheduled:\n{plain}"
    );

    let json_text = stdout(
        managed(dir.path())
            .args(["schedule", "print", "--json"])
            .output()
            .unwrap(),
    );
    let value: serde_json::Value = serde_json::from_str(&json_text).unwrap();
    assert_eq!(value["userScope"], serde_json::Value::Bool(true));
    let definition = value["definition"].as_str().unwrap();
    assert!(definition.contains("managed") && definition.contains("run-scheduled"));
    #[cfg(windows)]
    {
        assert!(definition.contains("<MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>"));
        assert!(definition.contains("<RunLevel>LeastPrivilege</RunLevel>"));
        assert!(definition.contains("<LogonType>InteractiveToken</LogonType>"));
    }
    #[cfg(target_os = "macos")]
    {
        assert!(definition.contains("<key>StartCalendarInterval</key>"));
        assert!(definition.contains("<key>KeepAlive</key>"));
    }
    #[cfg(target_os = "linux")]
    {
        assert!(
            definition.contains("Persistent=true")
                || definition.contains("# helm-managed-folders-check")
        );
    }
}
