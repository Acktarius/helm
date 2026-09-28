//! Product-loop proof that the CLI hotlist survives between processes.
#![allow(clippy::expect_used)]

use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn isolated_cli(environment: &Path) -> Command {
    let home = environment.join("home");
    let config = environment.join("config");
    let data = environment.join("data");
    let local_data = environment.join("local-data");
    fs::create_dir_all(&home).expect("HOME");
    fs::create_dir_all(&config).expect("XDG_CONFIG_HOME");
    fs::create_dir_all(&data).expect("XDG_DATA_HOME");
    fs::create_dir_all(&local_data).expect("LOCALAPPDATA");

    let mut command = Command::new(env!("CARGO_BIN_EXE_helm-cli"));
    command
        .env_clear()
        // Windows needs these to find a temp dir and load system DLLs.
        .envs(
            ["SystemRoot", "TEMP", "TMP"]
                .into_iter()
                .filter_map(|key| std::env::var_os(key).map(|value| (key, value))),
        )
        .env(
            "PATH",
            std::env::var_os("PATH").unwrap_or_else(|| OsString::from("")),
        )
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", config)
        .env("XDG_DATA_HOME", data)
        .env("LOCALAPPDATA", local_data);
    command
}

fn isolated_workspace(
    root: &Path,
    environment: &Path,
    hotlist_store: Option<&Path>,
    session_store: &Path,
) -> Command {
    let stores = environment.join("stores");
    fs::create_dir_all(&stores).expect("store directory");

    let mut command = isolated_cli(environment);
    command
        .arg("workspace")
        .arg("--root")
        .arg(root)
        .arg("--session-store")
        .arg(session_store)
        .arg("--connections-store")
        .arg(stores.join("connections.toml"))
        .arg("--settings-store")
        .arg(stores.join("settings.toml"))
        .arg("--no-auto-reconnect")
        .arg("--fake-credentials")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(hotlist_store) = hotlist_store {
        command.arg("--hotlist-store").arg(hotlist_store);
    }
    command
}

fn default_hotlist_path(environment: &Path) -> PathBuf {
    #[cfg(target_os = "linux")]
    {
        environment.join("data").join("helm").join("hotlist.toml")
    }
    #[cfg(target_os = "macos")]
    {
        environment
            .join("home")
            .join("Library")
            .join("Application Support")
            .join("helm")
            .join("hotlist.toml")
    }
    #[cfg(windows)]
    {
        environment
            .join("local-data")
            .join("helm")
            .join("hotlist.toml")
    }
}

fn run_script(mut command: Command, script: &str) -> Output {
    let mut child = command.spawn().expect("helm-cli workspace must spawn");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(script.as_bytes())
        .expect("workspace script");
    child.wait_with_output().expect("workspace completion")
}

/// The VFS path the CLI reports for `path` (`/C/…` on Windows).
fn canonical(path: &Path) -> String {
    helm_vfs::VPath::from_os_path(&fs::canonicalize(path).expect("fixture path must canonicalize"))
        .expect("fixture path maps into VFS space")
        .display()
}

#[test]
fn hotlist_persists_in_order_and_navigates_across_cli_processes() {
    let fixture = tempfile::tempdir().expect("fixture");
    let unique = fixture
        .path()
        .file_name()
        .expect("tempdir basename")
        .to_string_lossy();
    let saved_first = fixture.path().join(format!("saved-first-{unique}"));
    let saved_second = fixture.path().join(format!("saved-second-{unique}"));
    let starts_elsewhere = fixture.path().join("starts-elsewhere");
    fs::create_dir(&saved_first).expect("first saved directory");
    fs::create_dir(&saved_second).expect("second saved directory");
    fs::create_dir(&starts_elsewhere).expect("second process root");

    let shared_hotlist = fixture.path().join("shared-hotlist.toml");
    let first_environment = fixture.path().join("process-1");
    let second_environment = fixture.path().join("process-2");
    let first_session = first_environment.join("session-1.toml");
    let second_session = second_environment.join("session-2.toml");

    let first_path = canonical(&saved_first);
    let second_path = canonical(&saved_second);
    let first_name = saved_first
        .file_name()
        .expect("first basename")
        .to_string_lossy();
    let second_name = saved_second
        .file_name()
        .expect("second basename")
        .to_string_lossy();
    let navigate_second =
        serde_json::to_string(&second_path).expect("VPath JSON for second directory");

    let first = run_script(
        isolated_workspace(
            &saved_first,
            &first_environment,
            Some(&shared_hotlist),
            &first_session,
        ),
        &format!("exec hotlist.add\nnavigate {navigate_second}\nexec hotlist.add\n"),
    );
    assert!(
        first.status.success(),
        "first process stderr:\n{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert!(shared_hotlist.is_file(), "the first process must save H");

    let go_first = serde_json::json!({ "name": first_name });
    let second = run_script(
        isolated_workspace(
            &starts_elsewhere,
            &second_environment,
            Some(&shared_hotlist),
            &second_session,
        ),
        &format!("query hotlist\nexec hotlist.go {go_first}\nquery path left\n"),
    );
    assert!(
        second.status.success(),
        "second process stderr:\n{}",
        String::from_utf8_lossy(&second.stderr)
    );

    let expected = format!(
        "hotlist: {{\"name\":\"{first_name}\",\"path\":{}}}\n\
         hotlist: {{\"name\":\"{second_name}\",\"path\":{}}}\n\
         path: {}\n",
        serde_json::to_string(&first_path).expect("first path JSON"),
        serde_json::to_string(&second_path).expect("second path JSON"),
        first_path,
    );
    assert_eq!(String::from_utf8_lossy(&second.stdout), expected);
    assert_ne!(
        first_session, second_session,
        "session state must not be shared"
    );
}

#[test]
fn omitted_hotlist_flag_uses_the_isolated_platform_default() {
    let fixture = tempfile::tempdir().expect("fixture");
    let saved = fixture.path().join("saved-by-default");
    let elsewhere = fixture.path().join("elsewhere");
    fs::create_dir(&saved).expect("saved directory");
    fs::create_dir(&elsewhere).expect("elsewhere directory");
    let environment = fixture.path().join("shared-environment");

    let first = run_script(
        isolated_workspace(
            &saved,
            &environment,
            None,
            &environment.join("session-1.toml"),
        ),
        "exec hotlist.add\n",
    );
    assert!(
        first.status.success(),
        "default-store add stderr:\n{}",
        String::from_utf8_lossy(&first.stderr)
    );

    let second = run_script(
        isolated_workspace(
            &elsewhere,
            &environment,
            None,
            &environment.join("session-2.toml"),
        ),
        "query hotlist\n",
    );
    assert!(
        second.status.success(),
        "default-store query stderr:\n{}",
        String::from_utf8_lossy(&second.stderr)
    );
    let saved = canonical(&saved);
    assert_eq!(
        String::from_utf8_lossy(&second.stdout),
        format!(
            "hotlist: {{\"name\":\"saved-by-default\",\"path\":{}}}\n",
            serde_json::to_string(&saved).expect("saved path JSON")
        )
    );
}

#[test]
fn hotlist_load_and_save_failures_exit_nonzero_with_typed_help() {
    let fixture = tempfile::tempdir().expect("fixture");
    let root = fixture.path().join("root");
    fs::create_dir(&root).expect("root");

    let malformed = fixture.path().join("malformed-hotlist.toml");
    fs::write(&malformed, "version = 1\nunknown = true\n").expect("malformed hotlist");
    let malformed_environment = fixture.path().join("malformed-environment");
    let load = run_script(
        isolated_workspace(
            &root,
            &malformed_environment,
            Some(&malformed),
            &malformed_environment.join("session.toml"),
        ),
        "query hotlist\n",
    );
    assert!(
        !load.status.success(),
        "malformed hotlist must fail startup"
    );
    let load_stderr = String::from_utf8_lossy(&load.stderr);
    assert!(
        load_stderr.contains("HotlistSyntax"),
        "stderr: {load_stderr}"
    );
    assert!(
        load_stderr.contains(&malformed.to_string_lossy().into_owned()),
        "stderr must name the file: {load_stderr}"
    );
    assert!(load_stderr.contains("hint:"), "stderr: {load_stderr}");

    let unwritable = fixture.path().join("unwritable-hotlist.toml");
    fs::create_dir(fixture.path().join("unwritable-hotlist.toml.tmp"))
        .expect("directory blocks the atomic temp file");
    let unwritable_environment = fixture.path().join("unwritable-environment");
    let save = run_script(
        isolated_workspace(
            &root,
            &unwritable_environment,
            Some(&unwritable),
            &unwritable_environment.join("session.toml"),
        ),
        "exec hotlist.add\n",
    );
    assert!(
        !save.status.success(),
        "failed hotlist save must fail the process"
    );
    let save_stderr = String::from_utf8_lossy(&save.stderr);
    assert!(save_stderr.contains("HotlistIo"), "stderr: {save_stderr}");
    assert!(save_stderr.contains("hint:"), "stderr: {save_stderr}");
}

#[test]
fn unrelated_one_shot_command_ignores_a_broken_ambient_hotlist() {
    let fixture = tempfile::tempdir().expect("fixture");
    let environment = fixture.path().join("environment");
    let listed = fixture.path().join("listed");
    fs::create_dir(&listed).expect("listed directory");
    fs::write(listed.join("visible.txt"), b"visible").expect("listed file");

    let hotlist = default_hotlist_path(&environment);
    fs::create_dir_all(hotlist.parent().expect("hotlist parent")).expect("hotlist parent");
    fs::write(&hotlist, "this is not valid hotlist TOML").expect("broken ambient hotlist");

    let output = isolated_cli(&environment)
        .arg("ls")
        .arg(&listed)
        .output()
        .expect("one-shot ls");
    assert!(
        output.status.success(),
        "an unrelated command must not load hotlist state; stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "visible.txt\n");
}
