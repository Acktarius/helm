//! Shared filename pattern matching (quick-filter semantics).
//!
//! Case-insensitive substring when the pattern has no wildcards; `*` / `?`
//! glob against the whole name otherwise. Used by the listing filter and by
//! find.

/// Whether `pattern` selects glob mode (`*` or `?` present).
pub(crate) fn is_glob_pattern(pattern: &str) -> bool {
    pattern.contains('*') || pattern.contains('?')
}

/// One compiled name pattern, matched against many casefolded display names.
///
/// Pattern state is prepared once; glob mode reuses a scratch `char` buffer
/// so matching does not allocate per entry.
pub(crate) struct NameMatcher {
    casefolded_pattern: String,
    pattern_chars: Option<Vec<char>>,
    name_chars: Vec<char>,
}

impl NameMatcher {
    /// Compile `pattern` (original casing). Casefolding and glob detection
    /// happen here, once.
    pub(crate) fn new(pattern: &str) -> Self {
        let casefolded_pattern = pattern.to_lowercase();
        let pattern_chars = is_glob_pattern(pattern).then(|| casefolded_pattern.chars().collect());
        Self {
            casefolded_pattern,
            pattern_chars,
            name_chars: Vec::new(),
        }
    }

    /// Build from an already-casefolded pattern and an explicit glob flag —
    /// the listing filter path casefolds once in `set_filter` and reuses it.
    pub(crate) fn from_casefolded(casefolded_pattern: &str, is_glob: bool) -> Self {
        Self {
            casefolded_pattern: casefolded_pattern.to_owned(),
            pattern_chars: is_glob.then(|| casefolded_pattern.chars().collect()),
            name_chars: Vec::new(),
        }
    }

    /// Whether `casefolded_name` (already lowercased) matches this pattern.
    pub(crate) fn matches(&mut self, casefolded_name: &str) -> bool {
        match self.pattern_chars.as_ref() {
            Some(pattern) => {
                self.name_chars.clear();
                self.name_chars.extend(casefolded_name.chars());
                glob_match(pattern, &self.name_chars)
            }
            None => casefolded_name.contains(&self.casefolded_pattern),
        }
    }
}

/// Whole-string glob match: `pattern`/`name` are assumed already casefolded
/// `char`s. `*` matches any run (including empty); `?` matches exactly one
/// char. The match must cover the entire `name`.
pub(crate) fn glob_match(pattern: &[char], name: &[char]) -> bool {
    let (mut pi, mut ni) = (0usize, 0usize);
    let mut star: Option<(usize, usize)> = None;

    while ni < name.len() {
        // `*` is tested BEFORE the literal-equality arm: a pattern `*` meeting
        // a literal `*` in the NAME must not degrade to a one-char literal.
        if pi < pattern.len() && pattern[pi] == '*' {
            star = Some((pi + 1, ni));
            pi += 1;
        } else if pi < pattern.len() && (pattern[pi] == '?' || pattern[pi] == name[ni]) {
            pi += 1;
            ni += 1;
        } else if let Some((sp, sn)) = star {
            pi = sp;
            ni = sn + 1;
            star = Some((sp, ni));
        } else {
            return false;
        }
    }
    pattern[pi..].iter().all(|&c| c == '*')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn substring_is_case_insensitive() {
        let mut m = NameMatcher::new("Read");
        assert!(m.matches("readme.md"));
        assert!(m.matches("readme"));
        assert!(!m.matches("notes.txt"));
    }

    #[test]
    fn glob_is_whole_name() {
        let mut m = NameMatcher::new("*.rs");
        assert!(m.matches("main.rs"));
        assert!(!m.matches("main.rs.bak"));
    }

    #[test]
    fn empty_pattern_matches_everything() {
        let mut m = NameMatcher::new("");
        assert!(m.matches("anything"));
        assert!(m.matches(""));
    }
}
