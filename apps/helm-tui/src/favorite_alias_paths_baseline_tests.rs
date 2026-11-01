//! F4 red AltGr baseline, owned by task 6.1.
use super::*;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::str::FromStr;

#[test]
#[ignore = "F4 red baseline; task 6.1 owns AltGr text routing and must remove this ignore"]
fn favorite_alias_baseline_altgr_at_reaches_picker_field() {
    let root = tempfile::tempdir().expect("root");
    let mut app = crate::test_support::open_isolated_app(root.path());
    app.handle_chord(Chord::from_str("Ctrl+D").expect("picker chord"));
    assert!(
        app.favorites.is_some(),
        "picker must be open before text input"
    );
    app.handle_key(KeyEvent::new(
        KeyCode::Char('@'),
        KeyModifiers::CONTROL | KeyModifiers::ALT,
    ));
    assert_eq!(
        app.favorites
            .as_ref()
            .expect("picker remains open")
            .search_args()
            .text,
        "@"
    );
}
