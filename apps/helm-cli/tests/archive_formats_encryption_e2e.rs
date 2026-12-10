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
