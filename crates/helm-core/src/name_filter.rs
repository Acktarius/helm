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
    ///
    /// Test-only since the find engine moved to [`FindNameMatcher`] (the
    /// listing quick filter builds via [`Self::from_casefolded`]).
    #[cfg(test)]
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

/// One compiled find name-pattern alternative (OR'd with the others).
#[derive(Clone)]
enum FindNamePattern {
    /// Plain substring (stored casefolded when the matcher is insensitive).
    Substring(String),
    /// The whole name, literally (`exact` mode; casefolded when insensitive).
    Exact(String),
    /// Whole-name glob as `char`s (casefolded when insensitive).
    Glob(Vec<char>),
    /// Compiled regex, matched substring-style (`is_match`) against the
    /// ORIGINAL display name; case handling is baked in at compile time.
    Regex(regex::Regex),
}

/// Find name matcher: `;`-separated multi-pattern with OR semantics,
/// optional case sensitivity, and one [`helm_api::FindNameMode`] for every
/// part.
///
/// Unlike [`NameMatcher`] (which takes a pre-casefolded name from the
/// listing filter), `matches` takes the ORIGINAL text (a name, or a
/// `/`-separated relative path) and casefolds internally when the matcher
/// is case-insensitive — regexes must see the original text.
///
/// # Unicode
///
/// * `text` / `wildcard` / `exact`, case-insensitive: pattern and text are
///   compared after [`str::to_lowercase`] — Unicode's full lowercase
///   mapping (with the final-sigma rule), not case folding: `ẞ` equals `ß`,
///   but `ß` never equals `ss`, and nothing is locale-specific (no Turkic
///   `İ`/`i` rule).
/// * Wildcard `?` matches exactly one `char` (Unicode scalar value) of the
///   compared text — never a byte. Case-insensitively that is the
///   lowercased text, where `İ` (U+0130) is two `char`s (`i` + U+0307).
/// * `regex`: the `regex` crate's syntax on the original text; `(?i)`-style
///   case-insensitivity uses its Unicode *simple* case folding (`ẞ` ≡ `ß`,
///   `K` ≡ Kelvin sign, `İ` ≡ nothing else). A part matches anywhere in the
///   text unless anchored.
///
/// `Clone` so each find worker thread matches with its own scratch buffer.
#[derive(Clone)]
pub(crate) struct FindNameMatcher {
    parts: Vec<FindNamePattern>,
    case_sensitive: bool,
    /// Scratch for glob matching so matching does not allocate per entry.
    name_chars: Vec<char>,
    /// Scratch for casefolding ASCII names without allocating per entry.
    folded: String,
}

impl FindNameMatcher {
    /// Compile `pattern` for find. Each non-empty trimmed `;` part is an
    /// independent alternative; an overall-empty pattern matches everything
    /// (same as [`NameMatcher`]). With `regex: true` every part compiles as
    /// a regular expression — an invalid part is a typed
    /// [`CoreError::InvalidNameRegex`] naming the offending part.
    ///
    /// Test-only shorthand since the find engine moved to [`Self::with_mode`].
    #[cfg(test)]
    pub(crate) fn new(
        pattern: &str,
        case_sensitive: bool,
        regex: bool,
    ) -> Result<Self, crate::error::CoreError> {
        let mode = if regex {
            helm_api::FindNameMode::Regex
        } else {
            helm_api::FindNameMode::Text
        };
        Self::with_mode(pattern, case_sensitive, mode)
    }

    /// Compile `pattern` with every `;` part read the `mode` way: `text`
    /// (substring, or a whole-text wildcard when the part has `*`/`?`),
    /// `wildcard` (always a whole-text wildcard), `exact` (the whole text,
    /// `*`/`?` literal) or `regex`.
    pub(crate) fn with_mode(
        pattern: &str,
        case_sensitive: bool,
        mode: helm_api::FindNameMode,
    ) -> Result<Self, crate::error::CoreError> {
        use helm_api::FindNameMode;
        let mut parts = Vec::new();
        for raw in pattern.split(';') {
            let part = raw.trim();
            if part.is_empty() {
                continue;
            }
            let compiled = if mode == FindNameMode::Regex {
                let re = regex::RegexBuilder::new(part)
                    .case_insensitive(!case_sensitive)
                    .build()
                    .map_err(|err| crate::error::CoreError::InvalidNameRegex {
                        pattern: part.to_owned(),
                        reason: err.to_string(),
                    })?;
                FindNamePattern::Regex(re)
            } else {
                let prepared = if case_sensitive {
                    part.to_owned()
                } else {
                    part.to_lowercase()
                };
                match mode {
                    FindNameMode::Exact => FindNamePattern::Exact(prepared),
                    FindNameMode::Wildcard => FindNamePattern::Glob(prepared.chars().collect()),
                    _ if is_glob_pattern(part) => FindNamePattern::Glob(prepared.chars().collect()),
                    _ => FindNamePattern::Substring(prepared),
                }
            };
            parts.push(compiled);
        }
        Ok(Self {
            parts,
            case_sensitive,
            name_chars: Vec::new(),
            folded: String::new(),
        })
    }

    /// Whether the original `display_name` matches any alternative.
    pub(crate) fn matches(&mut self, display_name: &str) -> bool {
        if self.parts.is_empty() {
            return true;
        }
        // Disjoint field borrows: casefolding fills `folded` and glob
        // matching fills `name_chars` while `parts` stays shared.
        let Self {
            parts,
            case_sensitive,
            name_chars,
            folded,
        } = self;
        let non_ascii_folded;
        let name: &str = if *case_sensitive {
            display_name
        } else if display_name.is_ascii() {
            // Same result as `str::to_lowercase` for ASCII, into a reused
            // buffer: a walk casefolds every name it lists.
            folded.clear();
            folded.push_str(display_name);
            folded.make_ascii_lowercase();
            folded.as_str()
        } else {
            non_ascii_folded = display_name.to_lowercase();
            &non_ascii_folded
        };
        parts.iter().any(|part| match part {
            FindNamePattern::Substring(needle) => name.contains(needle.as_str()),
            FindNamePattern::Exact(whole) => name == whole,
            FindNamePattern::Glob(pattern) => {
                name_chars.clear();
                name_chars.extend(name.chars());
                glob_match(pattern, name_chars)
            }
            FindNamePattern::Regex(re) => re.is_match(display_name),
        })
    }
}

/// Find's basename exclusion patterns (`exclude_files` / `exclude_folders`):
/// each pattern is a wildcard over the WHOLE name — `*` any run, `?` one
/// character, everything else literal (no substring match, no regex, no
/// path) — and a name is excluded when any pattern matches. Case follows the
/// name query's rule, casefolded exactly as [`FindNameMatcher`] does.
///
/// `Clone` so each find worker thread matches with its own scratch buffers.
#[derive(Clone)]
pub(crate) struct BasenameExclusions {
    patterns: Vec<Vec<char>>,
    case_sensitive: bool,
    name_chars: Vec<char>,
    folded: String,
}

impl BasenameExclusions {
    /// Compile `patterns` (validated upstream: non-blank basenames).
    pub(crate) fn new(patterns: &[String], case_sensitive: bool) -> Self {
        Self {
            patterns: patterns
                .iter()
                .map(|pattern| {
                    if case_sensitive {
                        pattern.chars().collect()
                    } else {
                        pattern.to_lowercase().chars().collect()
                    }
                })
                .collect(),
            case_sensitive,
            name_chars: Vec::new(),
            folded: String::new(),
        }
    }

    /// Whether any pattern matches the whole `display_name`. Allocation-free
    /// for ASCII names (and free of any work without patterns).
    pub(crate) fn matches(&mut self, display_name: &str) -> bool {
        if self.patterns.is_empty() {
            return false;
        }
        let Self {
            patterns,
            case_sensitive,
            name_chars,
            folded,
        } = self;
        let non_ascii_folded;
        let name: &str = if *case_sensitive {
            display_name
        } else if display_name.is_ascii() {
            folded.clear();
            folded.push_str(display_name);
            folded.make_ascii_lowercase();
            folded.as_str()
        } else {
            non_ascii_folded = display_name.to_lowercase();
            &non_ascii_folded
        };
        name_chars.clear();
        name_chars.extend(name.chars());
        patterns
            .iter()
            .any(|pattern| glob_match(pattern, name_chars))
    }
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

    #[test]
    fn find_matcher_empty_pattern_matches_everything() {
        let mut m = FindNameMatcher::new("", false, false).expect("compile");
        assert!(m.matches("anything"));
        // Whitespace / empty `;` parts are ignored — still "match all".
        let mut m = FindNameMatcher::new(" ; ; ", true, false).expect("compile");
        assert!(m.matches("anything"));
    }

    /// ASCII names casefold in a reused buffer, others through
    /// `str::to_lowercase`; either way the result is what it always was.
    #[test]
    fn find_matcher_casefolds_ascii_and_unicode_names_alike() {
        let mut m = FindNameMatcher::new("readme", false, false).expect("compile");
        assert!(m.matches("README.md"));
        assert!(m.matches("ReadMe.txt"));
        assert!(
            !m.matches("notes.md"),
            "the reused buffer must not keep an earlier name"
        );
        // Word-final capital sigma folds to `ς`, which a char-by-char
        // lowercase would miss.
        let mut m = FindNameMatcher::new("οδος", false, false).expect("compile");
        assert!(m.matches("ΟΔΟΣ"));
        let mut m = FindNameMatcher::new("*.TXT", false, false).expect("compile");
        assert!(m.matches("Straße.txt"));
    }

    #[test]
    fn find_matcher_multi_pattern_or() {
        let mut m = FindNameMatcher::new("*.rs; README*", false, false).expect("compile");
        assert!(m.matches("main.rs"));
        assert!(m.matches("readme.md"));
        assert!(!m.matches("notes.txt"));
    }

    #[test]
    fn find_matcher_case_sensitivity() {
        let mut insensitive = FindNameMatcher::new("report", false, false).expect("compile");
        assert!(insensitive.matches("REPORT.TXT"));
        let mut sensitive = FindNameMatcher::new("report", true, false).expect("compile");
        assert!(!sensitive.matches("REPORT.TXT"));
        assert!(sensitive.matches("report.txt"));
        let mut sensitive_glob = FindNameMatcher::new("*.TXT", true, false).expect("compile");
        assert!(sensitive_glob.matches("REPORT.TXT"));
        assert!(!sensitive_glob.matches("report.txt"));
    }

    #[test]
    fn find_matcher_regex_substring_style_and_case() {
        let mut m = FindNameMatcher::new(r"^foo\d+\.txt$", false, true).expect("compile");
        assert!(m.matches("FOO12.TXT"), "regex folds case by default");
        assert!(m.matches("foo1.txt"));
        assert!(!m.matches("foo1.log"));
        // No whole-name anchoring: a bare pattern matches as a substring.
        let mut m = FindNameMatcher::new(r"oo\d", true, true).expect("compile");
        assert!(m.matches("xfoo1.txt"));
        let mut m = FindNameMatcher::new(r"^foo\d+\.txt$", true, true).expect("compile");
        assert!(
            !m.matches("FOO12.TXT"),
            "case-sensitive regex must not fold"
        );
    }

    #[test]
    fn find_matcher_invalid_regex_is_a_typed_error_naming_the_part() {
        let result = FindNameMatcher::new("ok.*; [", false, true);
        match result {
            Err(crate::error::CoreError::InvalidNameRegex { pattern, reason }) => {
                assert_eq!(pattern, "[");
                assert!(!reason.is_empty());
            }
            Err(other) => panic!("expected InvalidNameRegex, got {other:?}"),
            Ok(_) => panic!("an invalid regex part must fail construction"),
        }
    }
}
