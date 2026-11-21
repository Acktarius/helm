//! Multi-rename live preview: pure transforms over ordered basenames.
//!
//! Computes destination names and status (`Ok` / `Unchanged` / `Collision` /
//! `Invalid`) from [`MultiRenameRules`]. No VFS writes.

use std::collections::{HashMap, HashSet};

/// Case transform applied after search/replace and `[C]` expansion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CaseTransform {
    #[default]
    None,
    Upper,
    Lower,
    Title,
}

/// Rules driving one multi-rename preview pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiRenameRules {
    pub search: String,
    pub replace: String,
    pub counter_start: u64,
    pub counter_step: u64,
    pub counter_width: usize,
    pub case: CaseTransform,
}

impl Default for MultiRenameRules {
    fn default() -> Self {
        Self {
            search: String::new(),
            replace: String::new(),
            counter_start: 1,
            counter_step: 1,
            counter_width: 1,
            case: CaseTransform::None,
        }
    }
}

/// Per-row preview status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewStatus {
    Ok,
    Unchanged,
    Collision,
    Invalid,
}

/// One preview row: source basename → proposed destination + status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewRow {
    pub source: String,
    pub destination: String,
    pub status: PreviewStatus,
}

/// Compute a multi-rename preview for `sources` in selection order.
///
/// `existing` is an optional set of sibling basenames already present under
/// the parent directory. Names that appear in `sources` are participants and
/// do not count as blocking occupants.
pub fn preview(
    sources: &[&str],
    existing: Option<&[&str]>,
    rules: &MultiRenameRules,
) -> Vec<PreviewRow> {
    let folders = vec![0; sources.len()];
    preview_in_folders(sources, &folders, &[existing.unwrap_or(&[])], rules)
}

/// [`preview`] for sources from several folders (fed find results, UX-10):
/// `folders[i]` indexes the folder `sources[i]` lives in, and
/// `existing[folder]` that folder's current basenames. Two names collide
/// only in the same folder; the `[C]` counter runs across every source in
/// order, as in a one-folder rename.
pub fn preview_in_folders(
    sources: &[&str],
    folders: &[usize],
    existing: &[&[&str]],
    rules: &MultiRenameRules,
) -> Vec<PreviewRow> {
    let destinations: Vec<String> = sources
        .iter()
        .enumerate()
        .map(|(i, src)| transform(src, rules, i as u64))
        .collect();
    let folder_of = |i: usize| folders.get(i).copied().unwrap_or(0);

    let mut dest_counts: HashMap<(usize, &str), usize> = HashMap::new();
    for (i, dest) in destinations.iter().enumerate() {
        *dest_counts
            .entry((folder_of(i), dest.as_str()))
            .or_insert(0) += 1;
    }

    let participants: HashSet<(usize, &str)> = sources
        .iter()
        .enumerate()
        .map(|(i, source)| (folder_of(i), *source))
        .collect();
    let blocking: HashSet<(usize, &str)> = existing
        .iter()
        .enumerate()
        .flat_map(|(folder, names)| names.iter().map(move |name| (folder, *name)))
        .filter(|key| !participants.contains(key))
        .collect();

    sources
        .iter()
        .zip(destinations.iter())
        .enumerate()
        .map(|(i, (source, destination))| {
            let status = row_status(source, (folder_of(i), destination), &dest_counts, &blocking);
            PreviewRow {
                source: (*source).to_owned(),
                destination: destination.clone(),
                status,
            }
        })
        .collect()
}

fn transform(source: &str, rules: &MultiRenameRules, index: u64) -> String {
    let after_sr = if rules.search.is_empty() {
        source.to_owned()
    } else {
        replace_all_literal(source, &rules.search, &rules.replace)
    };
    let value = rules
        .counter_start
        .saturating_add(rules.counter_step.saturating_mul(index));
    let token = format!("{value:0width$}", width = rules.counter_width);
    let expanded = after_sr.replace("[C]", &token);
    apply_case(&expanded, rules.case)
}

fn replace_all_literal(haystack: &str, search: &str, replace: &str) -> String {
    let mut out = String::new();
    let mut rest = haystack;
    while let Some(i) = rest.find(search) {
        out.push_str(&rest[..i]);
        out.push_str(replace);
        rest = &rest[i + search.len()..];
    }
    out.push_str(rest);
    out
}

fn apply_case(s: &str, case: CaseTransform) -> String {
    match case {
        CaseTransform::None => s.to_owned(),
        CaseTransform::Upper => s.to_uppercase(),
        CaseTransform::Lower => s.to_lowercase(),
        CaseTransform::Title => title_case(s),
    }
}

fn title_case(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => {
            let mut out: String = first.to_uppercase().collect();
            out.extend(chars.flat_map(|c| c.to_lowercase()));
            out
        }
    }
}

fn row_status(
    source: &str,
    (folder, destination): (usize, &str),
    dest_counts: &HashMap<(usize, &str), usize>,
    blocking: &HashSet<(usize, &str)>,
) -> PreviewStatus {
    if destination.is_empty() {
        return PreviewStatus::Invalid;
    }
    let dup = dest_counts
        .get(&(folder, destination))
        .copied()
        .unwrap_or(0)
        > 1;
    if dup || blocking.contains(&(folder, destination)) {
        return PreviewStatus::Collision;
    }
    if destination == source {
        PreviewStatus::Unchanged
    } else {
        PreviewStatus::Ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use helm_testkit::FakeVfs;
    use helm_vfs::{ListOptions, VPath, VfsProvider};

    fn rules(
        search: &str,
        replace: &str,
        start: u64,
        step: u64,
        width: usize,
        case: CaseTransform,
    ) -> MultiRenameRules {
        MultiRenameRules {
            search: search.to_owned(),
            replace: replace.to_owned(),
            counter_start: start,
            counter_step: step,
            counter_width: width,
            case,
        }
    }

    /// Derive expected padded counter tokens from the same start/step/width
    /// the rules use — never hard-code padded strings from a brief.
    fn counter_token(start: u64, step: u64, width: usize, index: u64) -> String {
        let value = start + step * index;
        format!("{value:0width$}", width = width)
    }

    fn apply_sr_and_counter(source: &str, rules: &MultiRenameRules, index: u64) -> String {
        let after_sr = if rules.search.is_empty() {
            source.to_owned()
        } else {
            // Same non-overlapping literal replace the production code must use.
            let mut out = String::new();
            let mut rest = source;
            while let Some(i) = rest.find(&rules.search) {
                out.push_str(&rest[..i]);
                out.push_str(&rules.replace);
                rest = &rest[i + rules.search.len()..];
            }
            out.push_str(rest);
            out
        };
        let token = counter_token(
            rules.counter_start,
            rules.counter_step,
            rules.counter_width,
            index,
        );
        after_sr.replace("[C]", &token)
    }

    fn title_case(s: &str) -> String {
        let mut chars = s.chars();
        match chars.next() {
            None => String::new(),
            Some(first) => {
                let mut out: String = first.to_uppercase().collect();
                out.extend(chars.flat_map(|c| c.to_lowercase()));
                out
            }
        }
    }

    fn sibling_basenames(vfs: &FakeVfs, parent: &str) -> Vec<String> {
        let path = VPath::parse(parent).expect("parent path");
        vfs.list(&path, ListOptions::default())
            .expect("list")
            .map(|r| r.expect("entry").name.display().to_owned())
            .collect()
    }

    /// UX-10: fed find results span folders. The same new name in two
    /// folders is not a collision; the same new name twice in one folder,
    /// or onto an occupant of that folder, is.
    #[test]
    fn preview_in_folders_checks_collisions_per_folder() {
        let r = rules("a", "b", 1, 1, 1, CaseTransform::None);
        let rows = preview_in_folders(
            &["a.txt", "a.txt", "x.a", "x.b"],
            &[0, 1, 1, 1],
            &[&[], &["b.txt"]],
            &r,
        );
        let statuses: Vec<PreviewStatus> = rows.iter().map(|row| row.status).collect();
        assert_eq!(
            statuses,
            vec![
                PreviewStatus::Ok,
                PreviewStatus::Collision,
                PreviewStatus::Collision,
                PreviewStatus::Collision,
            ]
        );
    }

    #[test]
    fn search_replace_all_non_overlapping_occurrences() {
        let source = "xxYYxxYYzz";
        let r = rules("xx", "A", 1, 1, 1, CaseTransform::None);
        let expected = apply_sr_and_counter(source, &r, 0);
        assert_ne!(expected, source, "fixture must change the name");

        let rows = preview(&[source], None, &r);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].source, source);
        assert_eq!(rows[0].destination, expected);
        assert_eq!(rows[0].status, PreviewStatus::Ok);
    }

    #[test]
    fn counter_expands_bracket_c_in_selection_order() {
        let sources = ["a.txt", "b.txt"];
        let r = rules(".txt", "_[C].txt", 1, 1, 2, CaseTransform::None);
        let expected: Vec<String> = sources
            .iter()
            .enumerate()
            .map(|(i, src)| apply_sr_and_counter(src, &r, i as u64))
            .collect();
        assert_ne!(
            expected[0], expected[1],
            "fixture must produce distinct destinations"
        );

        let rows = preview(&sources, None, &r);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].destination, expected[0]);
        assert_eq!(rows[1].destination, expected[1]);
        assert_eq!(rows[0].status, PreviewStatus::Ok);
        assert_eq!(rows[1].status, PreviewStatus::Ok);
    }

    #[test]
    fn case_transforms_apply_after_search_replace_and_counter() {
        let source = "ab.txt";
        let r_base = rules("ab", "cd_[C]", 7, 1, 1, CaseTransform::None);
        let expanded = apply_sr_and_counter(source, &r_base, 0);

        let upper = preview(
            &[source],
            None,
            &rules("ab", "cd_[C]", 7, 1, 1, CaseTransform::Upper),
        );
        assert_eq!(upper[0].destination, expanded.to_uppercase());

        let lower = preview(
            &[source],
            None,
            &rules("ab", "cd_[C]", 7, 1, 1, CaseTransform::Lower),
        );
        assert_eq!(lower[0].destination, expanded.to_lowercase());

        let title_expected = title_case(&expanded);
        assert_ne!(title_expected, expanded.to_uppercase());
        assert_ne!(title_expected, expanded.to_lowercase());

        let title = preview(
            &[source],
            None,
            &rules("ab", "cd_[C]", 7, 1, 1, CaseTransform::Title),
        );
        assert_eq!(title[0].destination, title_expected);
    }

    #[test]
    fn duplicate_destinations_are_collision() {
        // Identical source basenames → identical destinations under identity rules.
        let sources = ["twin.txt", "twin.txt"];
        let r = rules("", "", 1, 1, 1, CaseTransform::None);
        let expected = apply_sr_and_counter(sources[0], &r, 0);
        assert_eq!(expected, apply_sr_and_counter(sources[1], &r, 1));

        let rows = preview(&sources, None, &r);
        assert_eq!(rows[0].destination, expected);
        assert_eq!(rows[1].destination, expected);
        assert_eq!(rows[0].status, PreviewStatus::Collision);
        assert_eq!(rows[1].status, PreviewStatus::Collision);
    }

    #[test]
    fn empty_destination_is_invalid() {
        let source = "delete_me";
        let r = rules("delete_me", "", 1, 1, 1, CaseTransform::None);
        let expected = apply_sr_and_counter(source, &r, 0);
        assert!(expected.is_empty(), "fixture must yield empty destination");

        let rows = preview(&[source], None, &r);
        assert_eq!(rows[0].destination, expected);
        assert_eq!(rows[0].status, PreviewStatus::Invalid);
    }

    #[test]
    fn unchanged_when_transform_leaves_name() {
        let source = "same.txt";
        let r = rules("", "", 1, 1, 1, CaseTransform::None);
        let expected = apply_sr_and_counter(source, &r, 0);
        assert_eq!(expected, source);

        let rows = preview(&[source], None, &r);
        assert_eq!(rows[0].destination, expected);
        assert_eq!(rows[0].status, PreviewStatus::Unchanged);
    }

    #[test]
    fn existing_non_participant_destination_is_collision() {
        let vfs = FakeVfs::builder()
            .dir("/")
            .file("/a.txt", 1)
            .file("/b.txt", 1)
            .file("/occupied.txt", 1)
            .build();
        let existing = sibling_basenames(&vfs, "/");
        assert!(
            existing.iter().any(|n| n == "occupied.txt"),
            "FakeVfs parent must contain the blocking sibling"
        );
        assert!(
            existing.iter().any(|n| n == "a.txt"),
            "source must exist in parent listing"
        );
        let existing_refs: Vec<&str> = existing.iter().map(String::as_str).collect();

        let sources = ["a.txt"];
        let r = rules("a.txt", "occupied.txt", 1, 1, 1, CaseTransform::None);
        let expected = apply_sr_and_counter(sources[0], &r, 0);
        assert_eq!(expected, "occupied.txt");
        assert!(
            !sources.contains(&expected.as_str()),
            "occupied.txt must not be a rename participant"
        );

        let rows = preview(&sources, Some(&existing_refs), &r);
        assert_eq!(rows[0].destination, expected);
        assert_eq!(rows[0].status, PreviewStatus::Collision);
    }

    #[test]
    fn existing_participant_names_do_not_block_identity_preview() {
        // Without participant exclusion, identity destinations that already
        // exist under the parent would be marked Collision. Both sources are
        // participants, so Unchanged must win.
        let vfs = FakeVfs::builder()
            .dir("/")
            .file("/a.txt", 1)
            .file("/b.txt", 1)
            .build();
        let existing = sibling_basenames(&vfs, "/");
        let existing_refs: Vec<&str> = existing.iter().map(String::as_str).collect();
        let sources = ["a.txt", "b.txt"];
        assert!(
            existing_refs.contains(&"a.txt") && existing_refs.contains(&"b.txt"),
            "both participants must appear in FakeVfs listing"
        );

        let r = rules("", "", 1, 1, 1, CaseTransform::None);
        let rows = preview(&sources, Some(&existing_refs), &r);
        assert_eq!(rows[0].destination, "a.txt");
        assert_eq!(rows[1].destination, "b.txt");
        assert_eq!(rows[0].status, PreviewStatus::Unchanged);
        assert_eq!(rows[1].status, PreviewStatus::Unchanged);
    }
}
