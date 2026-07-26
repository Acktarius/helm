//! TOML keymap loading (Task 4.1): binds chord strings to registered
//! command ids, with optional per-binding arguments. Keymap data MUST NOT
//! contain behavior — only bindings — so malformed data fails loading with
//! a typed, actionable [`CoreError`] rather than being silently ignored.
//!
//! # Schema
//! ```toml
//! [[binding]]
//! chord = "Ctrl+PgUp"
//! command = "nav.parent"
//!
//! [[binding]]
//! chord = "Alt+F1"
//! command = "panel.drive_menu"
//! args = { pane = "left" }
//! ```
//! `chord` is parsed by [`super::chord::parse_chord_sequence`] — the same
//! parser used everywhere else in this crate (module docs, `chord.rs`).
//! `args` is optional; when absent, the binding resolves with
//! `args: Value::Null` (the shape [`super::args::NoArgs`] deserializes
//! from). `args` is passed through opaquely — the loader validates that
//! `command` names a registered id, not that `args` fits that command's
//! argument schema; that validation happens at dispatch time
//! (`Registry::dispatch`), same as any other caller-supplied arguments.

use std::collections::{HashMap, HashSet};

use serde::Deserialize;
use serde_json::Value;

use super::chord::parse_chord_sequence;
use super::resolve::{Binding, Keymap};
use crate::command::CommandMeta;
use crate::error::{CoreError, Result};

#[derive(Debug, Deserialize)]
struct RawKeymapDoc {
    #[serde(default)]
    binding: Vec<RawBinding>,
}

#[derive(Debug, Deserialize)]
struct RawBinding {
    chord: String,
    command: String,
    #[serde(default)]
    args: Option<toml::Value>,
}

/// Parse and validate a TOML keymap document against `commands` (typically
/// [`crate::phase2a_commands`]'s catalog, or any other set of registered
/// [`CommandMeta`]): every binding's chord must parse and every binding's
/// command id must be present in `commands`.
///
/// # Errors
/// - [`CoreError::KeymapSyntax`] if `source` isn't valid TOML for this
///   schema (keymap spec: malformed keymap data fails loading).
/// - [`CoreError::KeymapChord`] if a binding's `chord` field doesn't parse
///   (keymap spec: "an unparseable chord fails loading, identifying the
///   chord and its location").
/// - [`CoreError::KeymapUnknownCommand`] if a binding's `command` field
///   isn't in `commands` (keymap spec: "a binding naming an unregistered
///   command id fails loading, naming the offending binding").
pub fn load(source: &str, commands: &[CommandMeta]) -> Result<Keymap> {
    let doc: RawKeymapDoc =
        toml::from_str(source).map_err(|e| CoreError::KeymapSyntax(e.to_string()))?;
    let known: HashSet<&str> = commands.iter().map(|m| m.id.as_str()).collect();

    let mut bindings = HashMap::with_capacity(doc.binding.len());
    for (index, raw) in doc.binding.into_iter().enumerate() {
        let position = index + 1;

        let sequence = parse_chord_sequence(&raw.chord).map_err(|e| {
            let reason = match e {
                CoreError::InvalidChord { reason, .. } => reason,
                other => other.to_string(),
            };
            CoreError::KeymapChord {
                binding: position,
                chord: raw.chord.clone(),
                reason,
            }
        })?;

        if !known.contains(raw.command.as_str()) {
            return Err(CoreError::KeymapUnknownCommand {
                binding: position,
                chord: raw.chord.clone(),
                command: raw.command,
            });
        }

        let args = match raw.args {
            Some(toml_value) => serde_json::to_value(toml_value).map_err(|e| {
                CoreError::KeymapSyntax(format!(
                    "binding #{position} (chord `{}`): args could not convert to JSON: {e}",
                    raw.chord
                ))
            })?,
            None => Value::Null,
        };

        bindings.insert(
            sequence,
            Binding {
                command: raw.command,
                args,
            },
        );
    }

    Ok(Keymap::from_bindings(bindings))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::{Category, CommandId, NoArgs};

    fn test_commands() -> Vec<CommandMeta> {
        vec![
            CommandMeta::new::<NoArgs>(
                CommandId::new("nav.parent"),
                "Go to Parent Directory",
                Category::Navigation,
                Some("Backspace"),
            ),
            CommandMeta::new::<NoArgs>(
                CommandId::new("nav.enter"),
                "Enter Directory",
                Category::Navigation,
                Some("Enter"),
            ),
        ]
    }

    #[test]
    fn binding_resolves_to_its_command() {
        let toml = r#"
            [[binding]]
            chord = "Ctrl+PgUp"
            command = "nav.parent"
        "#;
        let keymap = load(toml, &test_commands()).expect("well-formed keymap must load");
        let mut resolver = keymap.resolver();
        let resolution = resolver.feed("Ctrl+PgUp".parse().expect("chord parses"));
        assert_eq!(
            resolution,
            crate::keymap::Resolution::Command {
                id: "nav.parent".to_string(),
                args: Value::Null,
            }
        );
    }

    #[test]
    fn binding_with_args_carries_them_through_to_resolution() {
        let toml = r#"
            [[binding]]
            chord = "Alt+F1"
            command = "nav.parent"
            args = { pane = "left" }
        "#;
        let keymap = load(toml, &test_commands()).expect("well-formed keymap must load");
        let mut resolver = keymap.resolver();
        let resolution = resolver.feed("Alt+F1".parse().expect("chord parses"));
        assert_eq!(
            resolution,
            crate::keymap::Resolution::Command {
                id: "nav.parent".to_string(),
                args: serde_json::json!({"pane": "left"}),
            }
        );
    }

    #[test]
    fn unparseable_chord_fails_loading_identifying_chord_and_location() {
        let toml = r#"
            [[binding]]
            chord = "Ctrl+Bogus"
            command = "nav.parent"
        "#;
        let err = load(toml, &test_commands()).expect_err("malformed chord must fail loading");
        match err {
            CoreError::KeymapChord { binding, chord, .. } => {
                assert_eq!(binding, 1, "must identify the binding's location");
                assert_eq!(chord, "Ctrl+Bogus", "must identify the offending chord");
            }
            other => panic!("expected CoreError::KeymapChord, got {other:?}"),
        }
    }

    #[test]
    fn binding_to_unregistered_command_fails_loading_naming_the_binding() {
        let toml = r#"
            [[binding]]
            chord = "Ctrl+PgUp"
            command = "nav.does_not_exist"
        "#;
        let err = load(toml, &test_commands())
            .expect_err("binding to an unregistered command must fail loading");
        match err {
            CoreError::KeymapUnknownCommand {
                binding,
                chord,
                command,
            } => {
                assert_eq!(binding, 1);
                assert_eq!(chord, "Ctrl+PgUp");
                assert_eq!(command, "nav.does_not_exist");
            }
            other => panic!("expected CoreError::KeymapUnknownCommand, got {other:?}"),
        }
    }

    #[test]
    fn malformed_toml_syntax_fails_loading() {
        let not_toml = "this is not [ valid toml";
        let err = load(not_toml, &test_commands()).expect_err("malformed TOML must fail loading");
        assert!(matches!(err, CoreError::KeymapSyntax(_)));
    }

    #[test]
    fn empty_document_loads_an_empty_keymap() {
        let keymap = load("", &test_commands()).expect("empty document is valid, just empty");
        assert!(keymap.is_empty());
    }

    #[test]
    fn second_binding_error_reports_its_own_position() {
        let toml = r#"
            [[binding]]
            chord = "Backspace"
            command = "nav.parent"

            [[binding]]
            chord = "Enter"
            command = "nav.no_such_command"
        "#;
        let err = load(toml, &test_commands()).expect_err("second binding must fail loading");
        match err {
            CoreError::KeymapUnknownCommand { binding, .. } => assert_eq!(binding, 2),
            other => panic!("expected CoreError::KeymapUnknownCommand, got {other:?}"),
        }
    }
}
