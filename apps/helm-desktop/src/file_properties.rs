//! System Properties-dialog handoff, off the workspace lock.
//!
//! Core decides the route (`Query::PropertiesRoute`) and the shell performs it:
//! the frontend's Properties router invokes [`show_system_properties`] with the
//! exact paths core reported. Nothing here touches the workspace, so a file
//! manager that takes seconds to answer cannot stall navigation or the panel
//! poll — the native call runs on a blocking worker with the platform port's
//! own bounded timeout.
//!
//! The two failures are reported apart, because they mean different things to
//! the person waiting: [`PropertiesHandoffKind::Refused`] is Helm's own bound
//! and the platform was never asked ("choose fewer"), while
//! [`PropertiesHandoffKind::Unavailable`] means the route is absent or did not
//! answer ("Helm's own dialog opens instead"). Both end at Helm's dialog; only
//! the reason differs.

use std::path::PathBuf;

use helm_platform::file_properties::{OsSystemProperties, PropertiesError, SystemProperties};
use serde::Serialize;

/// Which kind of failure stopped the handoff.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum PropertiesHandoffKind {
    /// Helm refused before asking: an empty, oversized or inexact set.
    Refused,
    /// The platform route is absent, unreachable, or did not answer in time.
    Unavailable,
}

/// A handoff that did not happen, as the frontend receives it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PropertiesHandoffError {
    pub kind: PropertiesHandoffKind,
    /// The platform's own reason, unreworded. The frontend composes the
    /// visible sentence from `kind` plus this.
    pub message: String,
}

impl From<PropertiesError> for PropertiesHandoffError {
    fn from(error: PropertiesError) -> Self {
        match error {
            PropertiesError::Refused(message) => Self {
                kind: PropertiesHandoffKind::Refused,
                message,
            },
            PropertiesError::Unavailable(message) => Self {
                kind: PropertiesHandoffKind::Unavailable,
                message,
            },
        }
    }
}

/// Hand the exact paths to `service`. Injectable so tests can assert what
/// actually crossed to the platform.
pub(crate) fn hand_off(
    service: &dyn SystemProperties,
    paths: Vec<String>,
) -> Result<(), PropertiesHandoffError> {
    service
        .show_paths(paths.into_iter().map(PathBuf::from).collect())
        .map_err(PropertiesHandoffError::from)
}

/// Show the operating system's Properties dialog for `paths`.
///
/// `Ok` means the platform accepted the request — never that a window is on
/// screen, which no platform reports. Any error sends the frontend to Helm's
/// own dialog with the reason shown.
#[tauri::command]
pub async fn show_system_properties(paths: Vec<String>) -> Result<(), PropertiesHandoffError> {
    tauri::async_runtime::spawn_blocking(move || hand_off(&OsSystemProperties, paths))
        .await
        .unwrap_or_else(|error| {
            Err(PropertiesHandoffError {
                kind: PropertiesHandoffKind::Unavailable,
                message: format!("the properties request ended without an answer: {error}"),
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use helm_platform::file_properties::{FakeSystemProperties, MAX_ITEMS};

    #[test]
    fn the_exact_chosen_paths_are_what_reaches_the_platform() {
        let platform = FakeSystemProperties::available();
        let paths = vec![
            "/tmp/exact ü & name.txt".to_owned(),
            "/tmp/second 'quoted'.txt".to_owned(),
        ];

        hand_off(&platform, paths.clone()).expect("an available route accepts the request");

        assert_eq!(
            platform.requested(),
            vec![paths.iter().map(PathBuf::from).collect::<Vec<_>>()]
        );
    }

    #[test]
    fn an_absent_route_reports_unavailable_and_asks_the_platform_nothing() {
        let platform = FakeSystemProperties::unavailable("no file manager on this seat");

        let error = hand_off(&platform, vec!["/tmp/one.txt".to_owned()])
            .expect_err("an absent route cannot accept");

        assert_eq!(error.kind, PropertiesHandoffKind::Unavailable);
        assert!(error.message.contains("no file manager on this seat"));
        assert!(platform.requested().is_empty());
    }

    #[test]
    fn an_oversized_set_is_refused_before_the_platform_is_asked() {
        let platform = FakeSystemProperties::available();
        let paths: Vec<String> = (0..=MAX_ITEMS)
            .map(|i| format!("/tmp/file{i}.txt"))
            .collect();

        let error = hand_off(&platform, paths).expect_err("Helm's own bound refuses");

        assert_eq!(
            error.kind,
            PropertiesHandoffKind::Refused,
            "a refusal must not read as an unavailable route: {error:?}"
        );
        assert!(error.message.contains(&MAX_ITEMS.to_string()), "{error:?}");
        assert!(
            platform.requested().is_empty(),
            "nothing may reach the platform when Helm refuses"
        );
    }
}
