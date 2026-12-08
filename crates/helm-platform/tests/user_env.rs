#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeMap;

use helm_platform::user_env::{
    parse_environment_d, render_environment_d, EnvironmentDStore, FileUserEnvStore,
    UnsupportedUserEnvStore, UserEnvError, UserEnvKind, UserEnvStore, UserEnvValue,
};

fn round_trip(store: &dyn UserEnvStore) {
    assert_eq!(store.get("HELM_T_A").unwrap(), None);
    store
        .set("HELM_T_A", &UserEnvValue::plain("S:/managed/caches/npm"))
        .unwrap();
    store.set("HELM_T_B", &UserEnvValue::plain("two")).unwrap();
    assert_eq!(
        store.get("HELM_T_A").unwrap(),
        Some(UserEnvValue::plain("S:/managed/caches/npm"))
    );
    store.delete("HELM_T_A").unwrap();
    assert_eq!(store.get("HELM_T_A").unwrap(), None);
    assert_eq!(store.get("HELM_T_B").unwrap().unwrap().value, "two");
    // Deleting a missing name is not an error.
    store.delete("HELM_T_A").unwrap();
}

#[test]
fn file_store_round_trips_and_keeps_kind() {
    let dir = tempfile::tempdir().unwrap();
    let store = FileUserEnvStore::new(dir.path().join("user-env.json"));
    round_trip(&store);
    let expandable = UserEnvValue {
        value: "%USERPROFILE%\\x".into(),
        kind: UserEnvKind::Expandable,
    };
    store.set("HELM_T_C", &expandable).unwrap();
    let reopened = FileUserEnvStore::new(dir.path().join("user-env.json"));
    assert_eq!(reopened.get("HELM_T_C").unwrap(), Some(expandable));
}

#[test]
fn environment_d_store_round_trips_and_removes_empty_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir
        .path()
        .join("environment.d")
        .join("50-helm-managed.conf");
    let store = EnvironmentDStore::at(&path);
    round_trip(&store);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("# Written by Helm"));
    assert!(text.contains("HELM_T_B=two\n"));
    store.delete("HELM_T_B").unwrap();
    assert!(!path.exists(), "an emptied Helm file is removed");
}

#[test]
fn environment_d_refuses_values_it_cannot_represent() {
    let dir = tempfile::tempdir().unwrap();
    let store = EnvironmentDStore::at(dir.path().join("x.conf"));
    for bad in ["a$b", "a\\b", "a\nb", "a\"b"] {
        let err = store.set("HELM_T", &UserEnvValue::plain(bad)).unwrap_err();
        assert!(matches!(err, UserEnvError::InvalidValue { .. }), "{bad:?}");
    }
}

#[test]
fn environment_d_render_parse_inverse() {
    let map: BTreeMap<String, String> = [("A", "/x y"), ("B", "/z")]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
    assert_eq!(
        parse_environment_d(&render_environment_d(&map)).unwrap(),
        map
    );
    assert!(parse_environment_d("NOEQUALS\n").is_err());
}

#[test]
fn unsupported_store_refuses_everything() {
    let store = UnsupportedUserEnvStore;
    assert!(matches!(
        store.get("A").unwrap_err(),
        UserEnvError::Unsupported { .. }
    ));
    assert!(store.target().is_err());
}

#[cfg(windows)]
#[test]
fn windows_registry_store_round_trips_on_a_scratch_key() {
    use helm_platform::user_env::WindowsUserEnvStore;
    let subkey = format!("Software\\Helm\\test-user-env-{}", std::process::id());
    let store = WindowsUserEnvStore::with_subkey(&subkey);
    let result = std::panic::catch_unwind(|| {
        round_trip(&store);
        let expandable = UserEnvValue {
            value: "%USERPROFILE%\\cache".into(),
            kind: UserEnvKind::Expandable,
        };
        store.set("HELM_T_EXP", &expandable).unwrap();
        assert_eq!(store.get("HELM_T_EXP").unwrap(), Some(expandable));
        assert_eq!(store.target().unwrap(), format!("HKCU\\{subkey}"));
    });
    store.delete_scratch_key().unwrap();
    assert!(WindowsUserEnvStore::environment()
        .delete_scratch_key()
        .is_err());
    // Review 01: only `Software\Helm\test-*` keys may be deleted. (A key that does
    // not exist, so a missing guard fails the test without deleting anything.)
    assert!(
        WindowsUserEnvStore::with_subkey("Software\\Helm\\not-a-scratch-key-0")
            .delete_scratch_key()
            .is_err()
    );
    result.unwrap();
}
