//! Typed argument shapes shared by multiple Phase-2A commands (Task 3.1).
//!
//! Each type here derives `schemars::JsonSchema` (consumed by
//! [`crate::CommandMeta::new`]) and `serde::Deserialize` (consumed by
//! [`crate::Registry::attach_handler`]'s dispatch-time validation) — see
//! `registry.rs`'s module docs for why deserializing into one of these types
//! *is* "validated against the registered schema" for our purposes, with no
//! separate JSON-Schema-validator dependency to keep in sync.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Explicit "this command takes no arguments" marker — Task 3.1's required
/// "no-args representation".
///
/// A true unit struct: `serde` derives `Deserialize` for it as expecting
/// JSON `null`, so a call carrying any other JSON value (an object, a
/// string, …) fails to deserialize into `NoArgs` and is rejected as a typed
/// [`crate::CoreError::InvalidArguments`] before a handler ever runs — the
/// command-registry spec's "a command registered as taking no arguments
/// MUST reject a call carrying arguments", satisfied without a hand-written
/// check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
pub struct NoArgs;

/// A single filter/select pattern string, shared by every Phase-2A command
/// that takes one (`nav.quick_filter`, `select.pattern`,
/// `select.pattern_deselect`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PatternArgs {
    /// The glob/substring pattern to match against the active view.
    pub pattern: String,
}

/// Identifies one hotlist entry by its stored label (`hotlist.go`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct HotlistTargetArgs {
    /// The hotlist entry's label, as added via `hotlist.add`.
    pub name: String,
}

/// Which pane a pane-targeted command acts on.
///
/// Group 4's P3 audit fix: `docs/ARCHITECTURE.md` §7.1 binds `Alt+F1`/
/// `Alt+F2` (drive/mount menu) and `Ctrl+Left`/`Ctrl+Right` (open dir under
/// cursor) to *the same command*, distinguished only by target pane — one
/// id with a pane argument, rather than two ids, so the two chords in each
/// pair are genuinely "the same command" per the founding doc.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PaneSide {
    /// The left pane.
    Left,
    /// The right pane.
    Right,
}

/// A single pane-side argument, shared by `panel.drive_menu` and
/// `nav.open_in_other_pane` (see [`PaneSide`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PaneArgs {
    /// The targeted pane.
    pub pane: PaneSide,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_args_only_deserializes_from_json_null() {
        assert!(
            serde_json::from_value::<NoArgs>(serde_json::Value::Null).is_ok(),
            "null must deserialize into NoArgs"
        );
        assert!(
            serde_json::from_value::<NoArgs>(serde_json::json!({})).is_err(),
            "an empty object must NOT deserialize into NoArgs — a caller passing any \
             value, even `{{}}`, is carrying arguments"
        );
        assert!(
            serde_json::from_value::<NoArgs>(serde_json::json!("x")).is_err(),
            "a string must not deserialize into NoArgs"
        );
    }

    #[test]
    fn pattern_args_round_trips_through_json() {
        let args = PatternArgs {
            pattern: "*.rs".into(),
        };
        let value = serde_json::to_value(&args).expect("PatternArgs should serialize");
        let round_tripped: PatternArgs =
            serde_json::from_value(value).expect("PatternArgs should deserialize");
        assert_eq!(round_tripped, args);
    }

    #[test]
    fn hotlist_target_args_round_trips_through_json() {
        let args = HotlistTargetArgs {
            name: "projects".into(),
        };
        let value = serde_json::to_value(&args).expect("HotlistTargetArgs should serialize");
        let round_tripped: HotlistTargetArgs =
            serde_json::from_value(value).expect("HotlistTargetArgs should deserialize");
        assert_eq!(round_tripped, args);
    }

    #[test]
    fn pane_args_serializes_as_lowercase_snake_case() {
        let left = serde_json::to_value(PaneArgs {
            pane: PaneSide::Left,
        })
        .expect("PaneArgs should serialize");
        assert_eq!(left, serde_json::json!({"pane": "left"}));

        let right = serde_json::to_value(PaneArgs {
            pane: PaneSide::Right,
        })
        .expect("PaneArgs should serialize");
        assert_eq!(right, serde_json::json!({"pane": "right"}));
    }

    #[test]
    fn pane_args_round_trips_through_json() {
        for pane in [PaneSide::Left, PaneSide::Right] {
            let args = PaneArgs { pane };
            let value = serde_json::to_value(args).expect("PaneArgs should serialize");
            let round_tripped: PaneArgs =
                serde_json::from_value(value).expect("PaneArgs should deserialize");
            assert_eq!(round_tripped, args);
        }
    }
}
