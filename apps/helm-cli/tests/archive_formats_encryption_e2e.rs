use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn browse_joliet_image_and_copy_member_bytes() {
    let root = tempfile::tempdir().expect("workspace root");
    let stores = tempfile::tempdir().expect("workspace stores");
    fs::write(
        root.path().join("disc.iso"),
        include_bytes!("../../../crates/helm-vfs/fuzz/corpus/iso_list/joliet"),
    )
    .expect("write fixture");

    let mut child = Command::new(env!("CARGO_BIN_EXE_helm-cli"))
        .args(["workspace", "--root"])
        .arg(root.path())
        .arg("--session-store")
        .arg(stores.path().join("session.toml"))
        .arg("--connections-store")
        .arg(stores.path().join("connections.toml"))
        .arg("--settings-store")
        .arg(stores.path().join("settings.toml"))
        .arg("--hotlist-store")
        .arg(stores.path().join("hotlist.toml"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start helm-cli workspace");
    child
        .stdin
        .take()
        .expect("workspace input")
        .write_all(
            b"exec cursor.down\n\
          exec nav.enter\n\
          wait\n\
          query window left\n\
          exec cursor.down\n\
          exec nav.enter\n\
          wait\n\
          query window left\n\
          exec cursor.down\n\
          exec file.copy\n\
          wait\n",
        )
        .expect("browse ISO and copy nested member");

    let output = child.wait_with_output().expect("workspace output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.lines().any(|line| line.starts_with("Dökumente\t")),
        "{stdout}"
    );
    assert_eq!(
        stdout
            .lines()
            .filter(|line| *line == "Read me first.txt\t15")
            .count(),
        2,
        "{stdout}"
    );
    assert_eq!(
        fs::read(root.path().join("Read me first.txt")).expect("copied member"),
        b"hello from ISO\n",
    );
}

#[test]
fn workspace_unlocks_header_encrypted_archive_and_copies_member() {
    let root = tempfile::tempdir().expect("workspace root");
    let stores = tempfile::tempdir().expect("workspace stores");
    let file = root.path().join("locked.7z");
    fs::write(
        &file,
        include_bytes!("../../../crates/helm-vfs/tests/fixtures/7z-encrypted-headers.7z"),
    )
    .unwrap();
    let archive = helm_vfs::VPath::from_os_path(&file).unwrap().to_string();
    let session = stores.path().join("session.toml");
    let settings = stores.path().join("settings.toml");
    let mut child = Command::new(env!("CARGO_BIN_EXE_helm-cli"))
        .args(["workspace", "--root"])
        .arg(root.path())
        .arg("--session-store")
        .arg(&session)
        .arg("--connections-store")
        .arg(stores.path().join("connections.toml"))
        .arg("--settings-store")
        .arg(&settings)
        .arg("--hotlist-store")
        .arg(stores.path().join("hotlist.toml"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let secret = "helm-fixtur\u{e9}";
    let wrong = "fixture-only-invalid";
    let args = |password| serde_json::json!({"archive": &archive, "password": password});
    writeln!(
        child.stdin.take().unwrap(),
        "exec cursor.down\nexec-refused nav.enter\nexec-refused archive.unlock {}\nexec archive.unlock {}\nexec nav.enter\nquery window left\nexec cursor.down\nexec file.copy\nwait\nexec archive.forget_passwords\nexec-refused view.open",
        args(wrong),
        args(secret),
    )
    .unwrap();
    let output = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stdout.contains(secret) && !stderr.contains(secret));
    assert!(!stdout.contains(wrong) && !stderr.contains(wrong));
    assert!(output.status.success(), "{stdout}\n{stderr}");
    assert!(stdout
        .lines()
        .any(|line| line.starts_with("a-secret.txt\t")));
    assert_eq!(
        fs::read(root.path().join("a-secret.txt")).unwrap(),
        b"Helm 7z reference member.\n",
    );
    for store in [session, settings].into_iter().filter(|path| path.exists()) {
        let text = fs::read_to_string(store).unwrap();
        assert!(!text.contains(secret) && !text.contains(wrong));
    }
}
