use std::path::PathBuf;

use helm_platform::shell_hook::{
    install_block, remove_block, render_block, FakeShellProfileStore, ShellHookError,
    ShellHookKind, ShellProfileStore, MARKER_END, MARKER_START,
};

#[test]
fn t2_3_shell_hook_marker_blocks_round_trip_and_reject_corrupt_markers() {
    for shell in [
        ShellHookKind::Pwsh,
        ShellHookKind::Bash,
        ShellHookKind::Zsh,
        ShellHookKind::Fish,
    ] {
        let block = render_block(shell);
        assert!(block.starts_with(MARKER_START));
        assert!(block.ends_with(MARKER_END));

        for original in [
            b"".as_slice(),
            b"echo hi\n".as_slice(),
            b"echo hi".as_slice(),
            b"echo hi\r\nSet-Alias ll dir\r\n".as_slice(),
            b"echo hi\r\nSet-Alias ll dir".as_slice(),
        ] {
            let (installed, changed) = install_block(original, &block).expect("install");
            assert!(changed);
            let (reinstalled, changed_again) =
                install_block(&installed, &block).expect("reinstall");
            assert!(!changed_again);
            assert_eq!(reinstalled, installed);
            let (removed, did_remove) = remove_block(&installed).expect("remove");
            assert!(did_remove);
            assert_eq!(
                removed, original,
                "byte-exact round-trip failed for {shell:?}"
            );
        }
    }

    // Corrupt markers must be rejected without mutating
    let corrupt = format!("user line\n{MARKER_START}\nmissing end\n");
    let err = install_block(corrupt.as_bytes(), &render_block(ShellHookKind::Bash))
        .expect_err("unterminated marker must fail");
    assert!(matches!(err, ShellHookError::CorruptMarkers { .. }));

    // FakeShellProfileStore supports atomic write & read
    let store = FakeShellProfileStore::new();
    let path = PathBuf::from("/fake/profile");
    assert!(store.read_profile(&path).unwrap().is_none());
    store.write_profile_atomic(&path, b"hello\n").unwrap();
    assert_eq!(
        store.read_profile(&path).unwrap().as_deref(),
        Some(b"hello\n".as_slice())
    );
}
