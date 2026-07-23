//! Virtual path type with parse/display round-trip.

use std::fmt;

/// Error returned when a string cannot be parsed as a [`VPath`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VPathError {
    message: String,
}

impl VPathError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for VPathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for VPathError {}

/// Virtual path that can cross provider boundaries.
///
/// Canonical form is absolute (`/`-rooted), with no empty segments and no
/// trailing slash (except the root path `/`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VPath {
    /// Path segments after the leading `/`. Empty means the root.
    segments: Vec<String>,
}

impl VPath {
    /// Parse an absolute virtual path string into a [`VPath`].
    ///
    /// Accepts a leading `/`, collapses duplicate `/`, and strips a trailing
    /// `/` (except for root). Rejects relative paths and empty input.
    pub fn parse(input: &str) -> Result<Self, VPathError> {
        if input.is_empty() {
            return Err(VPathError::new("empty path"));
        }
        if !input.starts_with('/') {
            return Err(VPathError::new("path must be absolute (start with '/')"));
        }

        let segments: Vec<String> = input
            .split('/')
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();

        Ok(Self { segments })
    }

    /// Display this path in canonical absolute form.
    pub fn display(&self) -> String {
        if self.segments.is_empty() {
            return "/".to_owned();
        }
        let mut out = String::from("/");
        out.push_str(&self.segments.join("/"));
        out
    }

    /// Borrow the path segments (empty for root).
    pub fn segments(&self) -> &[String] {
        &self.segments
    }
}

impl fmt::Display for VPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn parse_root() {
        let p = VPath::parse("/").expect("root");
        assert_eq!(p.display(), "/");
        assert!(p.segments().is_empty());
    }

    #[test]
    fn parse_nested_and_display() {
        let p = VPath::parse("/home/irena/backup.zip/photos").expect("path");
        assert_eq!(p.display(), "/home/irena/backup.zip/photos");
        assert_eq!(
            p.segments(),
            &[
                "home".to_owned(),
                "irena".to_owned(),
                "backup.zip".to_owned(),
                "photos".to_owned()
            ]
        );
    }

    #[test]
    fn trailing_slash_normalizes() {
        let p = VPath::parse("/foo/bar/").expect("path");
        assert_eq!(p.display(), "/foo/bar");
    }

    #[test]
    fn reject_relative() {
        assert!(VPath::parse("foo/bar").is_err());
    }

    #[test]
    fn reject_empty() {
        assert!(VPath::parse("").is_err());
    }

    /// Strategy for valid [`VPath`] values used in the round-trip property.
    fn arb_vpath() -> impl Strategy<Value = VPath> {
        prop::collection::vec(
            prop::string::string_regex("[A-Za-z0-9._-]{1,16}").expect("segment regex"),
            0..8,
        )
        .prop_map(|segments| VPath { segments })
    }

    proptest! {
        #[test]
        fn parse_display_round_trip(p in arb_vpath()) {
            let displayed = p.display();
            let parsed = VPath::parse(&displayed).expect("display must be parseable");
            prop_assert_eq!(parsed, p);
        }
    }
}
