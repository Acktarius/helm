#![allow(clippy::unwrap_used)] // Test fixture setup and assertions.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

struct Workspace {
    child: Child,
    input: ChildStdin,
    output: BufReader<std::process::ChildStdout>,
}

impl Workspace {
    fn start(root: &Path, config: &Path) -> Self {
        std::fs::create_dir_all(config.join("queue")).unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_helm-cli"))
            .args(["workspace", "--root"])
            .arg(root)
            .arg("--managed-config-dir")
            .arg(config)
            .arg("--queue")
            .arg(config.join("queue"))
            .arg("--settings-store")
            .arg(config.join("settings.toml"))
            .env("HOME", config)
            .env("XDG_DATA_HOME", config)
            .env("LOCALAPPDATA", config)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        Self {
            child,
            input,
            output,
        }
    }

    fn send(&mut self, line: &str) {
        writeln!(self.input, "{line}").unwrap();
        self.input.flush().unwrap();
    }

    fn request(&mut self, directive: &str, body: Value, prefix: &str) -> Value {
        self.send(&format!("{directive} {body}"));
        let mut output = String::new();
        loop {
            output.clear();
            assert_ne!(self.output.read_line(&mut output).unwrap(), 0, "CLI exited");
            if let Some(record) = output.strip_prefix(prefix) {
                return serde_json::from_str(record).unwrap();
            }
        }
    }

    fn query(&mut self, body: Value) -> Value {
        self.request("query-api", body, "result: ")
    }

    fn command(&mut self, id: &str, args: Value) {
        self.send(&format!("exec {id} {args}"));
    }

    fn refuses(&mut self, id: &str, args: Value) -> Value {
        self.request(
            "command-refused",
            json!({"Execute": {"id": id, "args": args}}),
            "command-refused: ",
        )
    }

    fn ready(&mut self, request: Value, result: &str, state: &str) -> Value {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let response = self.query(request.clone())[result].clone();
            if response["state"] == state {
                return response;
            }
            assert_ne!(response["state"], "failed", "{response:#}");
            assert!(Instant::now() < deadline, "{response:#}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn report(&mut self, group: Option<&str>, offset: usize, limit: usize) -> Value {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let result = self.query(json!({"ManagedReportWindow": {
                "group": group, "offset": offset, "limit": limit
            }}));
            let page = &result["ManagedReportWindow"];
            if page["pending"] == false {
                return page.clone();
            }
            assert!(Instant::now() < deadline, "{result:#}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn managed(config: &Path, args: &[&str]) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_helm-cli"))
        .args(["managed", "--json", "--config-dir"])
        .arg(config)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn workspace_pages_the_cli_report_and_opens_and_pins_a_folder() {
    let base = tempfile::tempdir().unwrap();
    let root = base.path().join("managed");
    let config = base.path().join("config");
    std::fs::create_dir(&root).unwrap();
    for name in ["first", "second", "third"] {
        std::fs::create_dir(root.join(name)).unwrap();
    }
    for index in 0..270 {
        std::fs::create_dir(root.join(format!("third-{index:03}"))).unwrap();
    }
    managed(
        &config,
        &[
            "config",
            "add-root",
            "scratch",
            "--path",
            root.to_str().unwrap(),
            "--mode",
            "observe",
        ],
    );
    let report = managed(&config, &["report"]);
    let folders = report["roots"][0]["folders"].as_array().unwrap();
    let mut workspace = Workspace::start(&root, &config);
    workspace.send("exec managed.view");
    let catalogue = workspace.query(json!({"Commands": {}}));
    assert!(catalogue["Commands"]
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| { entry["id"] == "managed.view" && entry["bindings"] == json!([]) }));
    let first = workspace.report(Some("blocked"), 0, 1);
    let second = workspace.report(Some("blocked"), 1, 1);
    assert_eq!(first["total"], folders.len());
    assert_eq!(first["rows"].as_array().unwrap().len(), 1);
    assert_eq!(second["rows"].as_array().unwrap().len(), 1);
    assert_eq!(first["rows"][0]["folder"]["path"], folders[0]["path"]);
    assert_eq!(second["rows"][0]["folder"]["path"], folders[1]["path"]);
    let capped = workspace.report(Some("blocked"), 0, folders.len());
    assert_eq!(capped["total"], folders.len());
    assert_eq!(
        capped["rows"].as_array().unwrap().len(),
        helm_api::MANAGED_WINDOW_LIMIT
    );

    let path = &second["rows"][0]["folder"]["path"];
    workspace.command("managed.open", json!({"path": path}));
    let snapshot = workspace.query(json!("Workspace"));
    let expected = helm_vfs::VPath::from_os_path(Path::new(path.as_str().unwrap()))
        .unwrap()
        .display();
    assert_eq!(snapshot["Workspace"]["left"]["tabs"][0]["path"], expected);
    assert_ne!(snapshot["Workspace"]["right"]["tabs"][0]["path"], expected);
    workspace.command("managed.pin", json!({"path": path}));
    workspace.query(json!("Workspace"));
    let pinned = managed(&config, &["report"]);
    assert_eq!(pinned["roots"][0]["folders"][1]["pins"], json!(["user"]));
    workspace.command("managed.unpin", json!({"path": path}));
    workspace.query(json!("Workspace"));
    assert!(
        managed(&config, &["report"])["roots"][0]["folders"][1]["pins"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn settings_preview_uses_the_loader_and_never_saves_a_draft() {
    let base = tempfile::tempdir().unwrap();
    let root = base.path().join("managed");
    let nested = root.join("nested");
    let config = base.path().join("config");
    std::fs::create_dir_all(&nested).unwrap();
    let mut workspace = Workspace::start(&root, &config);
    let draft = json!({"id": "test", "mode": "observe", "path": root});
    let request = json!({"ManagedSettingsPreview": {
        "draft": draft, "offset": 0, "limit": 1
    }});
    let deadline = Instant::now() + Duration::from_secs(10);
    let preview = loop {
        let result = workspace.query(request.clone());
        if result["ManagedReportWindow"]["pending"] == false {
            break result;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(10));
    };
    let row = &preview["ManagedReportWindow"]["rows"][0]["folder"];
    assert!(Path::new(row["path"].as_str().unwrap()).ends_with("nested"));
    assert!(!config.join("managed.toml").exists());
    assert!(!config.join("managed.local.toml").exists());
    workspace.request(
        "command",
        json!({"EditManagedSettings": {"edit": {
            "action": "add-root", "id": "test", "mode": "observe", "path": root
        }}}),
        "result: ",
    );
    let after = workspace.report(None, 0, 1);
    assert_eq!(after["rows"][0]["folder"]["path"], row["path"]);
    let before = std::fs::read(config.join("managed.toml")).unwrap();
    let refused = workspace.request(
        "command-refused",
        json!({"EditManagedSettings": {"edit": {
            "action": "add-root", "id": "overlap", "mode": "observe", "path": nested
        }}}),
        "command-refused: ",
    );
    assert!(
        refused["reason"].as_str().unwrap().contains("overlap"),
        "{refused:#}"
    );
    assert!(refused["action"].as_str().is_some(), "{refused:#}");
    assert_eq!(std::fs::read(config.join("managed.toml")).unwrap(), before);
    assert!(nested.is_dir());
    managed(&config, &["config", "set", "kind.tmp.retain_days", "12"]);
    let settings = workspace.query(json!("ManagedSettings"));
    let settings = &settings["ManagedSettings"];
    let values = settings["values"].as_array().unwrap();
    let keep = values
        .iter()
        .find(|value| value["key"] == "kind.tmp.retain_days")
        .unwrap();
    assert_eq!(keep["value"], 12);
    assert_eq!(keep["source"]["kind"], "user");
    let path = values
        .iter()
        .find(|value| value["key"] == "paths.test")
        .unwrap();
    assert_eq!(path["source"]["kind"], "machine");
    assert_eq!(
        Path::new(path["source"]["path"].as_str().unwrap()),
        config.join("managed.local.toml")
    );
    let description = settings["descriptions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|description| description["id"] == "kind.retain_days")
        .unwrap();
    assert!(description["synonyms"]
        .as_array()
        .unwrap()
        .contains(&json!("keep")));
    workspace.request(
        "command",
        json!({"EditManagedSettings": {"edit": {"action": "reset", "setting": "kind.tmp.retain_days"}}}),
        "result: ",
    );
    let settings = workspace.query(json!("ManagedSettings"));
    let values = settings["ManagedSettings"]["values"].as_array().unwrap();
    let reset = values
        .iter()
        .find(|value| value["key"] == "kind.tmp.retain_days")
        .unwrap();
    assert_eq!(reset["value"], keep["defaultValue"]);
    assert_eq!(reset["source"]["kind"], "default");
}

#[cfg(any(
    windows,
    all(target_os = "linux", target_env = "gnu"),
    target_os = "macos"
))]
fn expired_fixture(root: &Path, name: &str) -> u64 {
    let folder = root.join(name);
    let note = folder.join(".helm-lease.json");
    let data = folder.join("data.txt");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        &note,
        serde_json::to_vec(&json!({
            "schema": "helm.lease/v1", "kind": "tmp", "path": folder.canonicalize().unwrap(),
            "created": "2000-01-01T00:00:00Z", "producer": "managed-view-test"
        }))
        .unwrap(),
    )
    .unwrap();
    std::fs::write(&data, b"preserve me").unwrap();
    #[cfg(unix)]
    for path in [&note, &data, &folder] {
        let old = std::time::UNIX_EPOCH + Duration::from_secs(946_684_800);
        std::fs::File::open(path)
            .unwrap()
            .set_times(std::fs::FileTimes::new().set_modified(old))
            .unwrap();
    }
    std::fs::metadata(note).unwrap().len() + std::fs::metadata(data).unwrap().len()
}

#[cfg(any(
    windows,
    all(target_os = "linux", target_env = "gnu"),
    target_os = "macos"
))]
#[test]
fn reviewed_apply_and_restore_use_operations_and_undo() {
    let base = tempfile::tempdir().unwrap();
    let root = base.path().join("managed");
    let folder = root.join("expired");
    let data = folder.join("data.txt");
    let second = root.join("also-expired");
    let skipped = root.join("skip-expired");
    let config = base.path().join("config");
    let bytes = ["expired", "also-expired", "skip-expired"]
        .into_iter()
        .map(|name| expired_fixture(&root, name))
        .sum::<u64>();
    std::fs::create_dir(root.join("blocked")).unwrap();
    managed(
        &config,
        &[
            "config",
            "add-root",
            "test",
            "--path",
            root.to_str().unwrap(),
            "--mode",
            "observe",
        ],
    );
    managed(
        &config,
        &["config", "set", "root.test.quarantine_days", "0"],
    );
    let mut workspace = Workspace::start(&root, &config);
    let bogus = workspace.refuses("managed.apply", json!({"planId": "missing"}));
    assert!(
        bogus["reason"].as_str().unwrap().contains("review"),
        "{bogus:#}"
    );
    workspace.command("managed.plan", json!({}));
    let request = json!({"ManagedPlanWindow": {"offset": 0, "limit": 4}});
    let reviewed = workspace.ready(request, "ManagedPlanWindow", "ready");
    assert_eq!(reviewed["quarantineCount"], 3, "{reviewed:#}");
    assert_eq!(reviewed["bytes"], bytes);
    let rows = reviewed["rows"].as_array().unwrap();
    let blocked = rows
        .iter()
        .find(|row| row["verdict"] == "report-only")
        .unwrap();
    assert!(!blocked["reasons"].as_array().unwrap().is_empty());
    assert!(folder.is_dir());
    let refused = workspace.refuses("managed.apply", json!({"planId": "different-plan"}));
    assert!(
        refused["reason"].as_str().unwrap().contains("review"),
        "{refused:#}"
    );
    std::fs::write(skipped.join(".keep"), b"keep this one").unwrap();
    workspace.command("managed.apply", json!({"planId": reviewed["planId"]}));
    let applied = workspace.ready(json!("ManagedMutation"), "ManagedMutation", "applied");
    assert_eq!(applied["quarantinedCount"], 2, "{applied:#}");
    let receipt = applied["latestReceipt"].as_str().unwrap();
    assert!(Path::new(receipt).is_file());
    assert!(!folder.exists());
    assert!(!second.exists());
    assert!(skipped.exists());
    assert_eq!(applied["skippedCount"], 1, "{applied:#}");
    assert!(!applied["skips"][0]["reasons"]
        .as_array()
        .unwrap()
        .is_empty());
    let undo = workspace.query(json!("Undo"));
    assert_eq!(undo["Undo"]["state"], "Ready", "{undo:#}");
    let jobs = workspace.query(json!("Jobs"));
    assert!(
        jobs["Jobs"].as_array().unwrap().iter().any(|job| {
            job["id"] == undo["Undo"]["source_job_id"] && job["state"] == "Completed"
        }),
        "{jobs:#}"
    );
    workspace.command("file.undo", Value::Null);
    workspace.query(json!("Jobs"));
    assert_eq!(std::fs::read(&data).unwrap(), b"preserve me");
    assert_eq!(
        std::fs::read(second.join("data.txt")).unwrap(),
        b"preserve me"
    );
    assert_eq!(
        std::fs::read(skipped.join(".keep")).unwrap(),
        b"keep this one"
    );

    std::fs::write(second.join(".keep"), b"keep this one too").unwrap();
    workspace.command("managed.plan", json!({}));
    let reviewed = workspace.ready(
        json!({"ManagedPlanWindow": {"offset": 0, "limit": 3}}),
        "ManagedPlanWindow",
        "ready",
    );
    workspace.command("managed.apply", json!({"planId": reviewed["planId"]}));
    let applied = workspace.ready(json!("ManagedMutation"), "ManagedMutation", "applied");
    let receipt = applied["latestReceipt"].as_str().unwrap();
    workspace.command("managed.restore", json!({"receipt": receipt}));
    workspace.ready(json!("ManagedMutation"), "ManagedMutation", "restored");
    assert_eq!(std::fs::read(&data).unwrap(), b"preserve me");
    let restore = managed(&config, &["restore", receipt]);
    assert!(restore["receiptRemaining"].is_string(), "{restore:#}");
    let purge = managed(&config, &["purge", "--yes"]);
    assert_eq!(purge["freedBytes"], 0);
    drop(workspace);
    let mut workspace = Workspace::start(&root, &config);
    let undo = workspace.query(json!("Undo"));
    assert_eq!(undo["Undo"]["state"], "Ready", "{undo:#}");
    workspace.command("file.undo", Value::Null);
    workspace.query(json!("Jobs"));
    assert!(!folder.exists());
    assert!(Path::new(receipt).is_file());
    managed(&config, &["restore", receipt]);
    assert!(!Path::new(receipt).exists());
    assert_eq!(std::fs::read(data).unwrap(), b"preserve me");
}
