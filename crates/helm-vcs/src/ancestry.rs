//! Pure-filesystem Git and SVN working-copy root discovery (no subprocess spawns).

use std::path::{Path, PathBuf};

/// Repository kind discovered from working-copy metadata on disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VcsRootKind {
    Git,
    Svn,
}

/// Cached Git and SVN ancestor roots for a local directory or file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VcsAncestry {
    pub git_root: Option<PathBuf>,
    pub svn_root: Option<PathBuf>,
}

impl VcsAncestry {
    /// Returns the nearest (deepest) working-copy kind when nested repos overlap.
    pub fn nearest_kind(&self) -> Option<VcsRootKind> {
        match (&self.git_root, &self.svn_root) {
            (Some(git), Some(svn)) => {
                let git_depth = git.components().count();
                let svn_depth = svn.components().count();
                if svn_depth > git_depth {
                    Some(VcsRootKind::Svn)
                } else {
                    Some(VcsRootKind::Git)
                }
            }
            (Some(_), None) => Some(VcsRootKind::Git),
            (None, Some(_)) => Some(VcsRootKind::Svn),
            (None, None) => None,
        }
    }
}

fn starting_directory(path: &Path) -> &Path {
    if path.is_dir() {
        path
    } else {
        path.parent().unwrap_or(path)
    }
}

/// Find the enclosing Git working-tree root without spawning `git`.
pub fn git_ancestor_root(path: &Path) -> Option<PathBuf> {
    if path
        .components()
        .any(|c| c.as_os_str() == std::ffi::OsStr::new(".git"))
    {
        return None;
    }
    let dir = starting_directory(path);
    for ancestor in dir.ancestors() {
        if std::fs::symlink_metadata(ancestor.join(".git")).is_ok() {
            return Some(ancestor.to_path_buf());
        }
    }
    None
}

/// Find the enclosing Subversion working-copy root (`.svn/wc.db`) without spawning `svn`.
pub fn svn_ancestor_root(path: &Path) -> Option<PathBuf> {
    if path
        .components()
        .any(|c| c.as_os_str() == std::ffi::OsStr::new(".svn"))
    {
        return None;
    }
    let dir = starting_directory(path);
    for ancestor in dir.ancestors() {
        if ancestor.join(".svn").join("wc.db").is_file() {
            return Some(ancestor.to_path_buf());
        }
    }
    None
}

/// Probe both Git and SVN ancestor roots in pure Rust.
pub fn detect_ancestry(path: &Path) -> VcsAncestry {
    VcsAncestry {
        git_root: git_ancestor_root(path),
        svn_root: svn_ancestor_root(path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(label: &str) -> Self {
            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "helm-vcs-ancestry-{label}-{}-{n}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("create test dir");
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn git_and_svn_ancestor_roots_find_nested_files_and_reject_metadata_dirs() {
        let dir = TestDir::new("basic");
        let plain = dir.path().join("plain/sub");
        fs::create_dir_all(&plain).expect("plain");
        assert_eq!(git_ancestor_root(&plain), None);
        assert_eq!(svn_ancestor_root(&plain), None);

        let git_repo = dir.path().join("git-repo");
        let git_sub = git_repo.join("src/mod");
        let git_meta = git_repo.join(".git/objects");
        fs::create_dir_all(&git_sub).expect("git sub");
        fs::create_dir_all(&git_meta).expect("git meta");
        let git_file = git_sub.join("lib.rs");
        fs::write(&git_file, "fn a() {}").expect("git file");
        assert_eq!(git_ancestor_root(&git_repo), Some(git_repo.clone()));
        assert_eq!(git_ancestor_root(&git_sub), Some(git_repo.clone()));
        assert_eq!(git_ancestor_root(&git_file), Some(git_repo.clone()));
        assert_eq!(git_ancestor_root(&git_meta), None);

        let linked = dir.path().join("linked-wt");
        let linked_sub = linked.join("pkg");
        fs::create_dir_all(&linked_sub).expect("linked sub");
        fs::write(
            linked.join(".git"),
            "gitdir: ../git-repo/.git/worktrees/w1\n",
        )
        .expect("git file");
        assert_eq!(git_ancestor_root(&linked_sub), Some(linked.clone()));

        let svn_wc = dir.path().join("svn-wc");
        let svn_sub = svn_wc.join("trunk/src");
        let svn_meta = svn_wc.join(".svn");
        fs::create_dir_all(&svn_sub).expect("svn sub");
        fs::create_dir_all(&svn_meta).expect("svn meta");
        fs::write(svn_meta.join("wc.db"), b"sqlite").expect("wc.db");
        let svn_file = svn_sub.join("main.c");
        fs::write(&svn_file, "int main() {}").expect("svn file");
        assert_eq!(svn_ancestor_root(&svn_wc), Some(svn_wc.clone()));
        assert_eq!(svn_ancestor_root(&svn_sub), Some(svn_wc.clone()));
        assert_eq!(svn_ancestor_root(&svn_file), Some(svn_wc.clone()));
        assert_eq!(svn_ancestor_root(&svn_meta), None);
    }

    #[test]
    fn nearest_kind_picks_deepest_ancestor_for_nested_git_and_svn() {
        let dir = TestDir::new("nested");
        let outer_svn = dir.path().join("outer-svn");
        fs::create_dir_all(outer_svn.join(".svn")).expect("outer svn");
        fs::write(outer_svn.join(".svn/wc.db"), b"db").expect("wc.db");
        let inner_git = outer_svn.join("vendor/inner-git");
        fs::create_dir_all(inner_git.join(".git")).expect("inner git");
        let leaf = inner_git.join("sub");
        fs::create_dir_all(&leaf).expect("leaf");

        let ancestry = detect_ancestry(&leaf);
        assert_eq!(ancestry.svn_root, Some(outer_svn.clone()));
        assert_eq!(ancestry.git_root, Some(inner_git.clone()));
        assert_eq!(ancestry.nearest_kind(), Some(VcsRootKind::Git));

        let outer_git = dir.path().join("outer-git");
        fs::create_dir_all(outer_git.join(".git")).expect("outer git");
        let inner_svn = outer_git.join("legacy/inner-svn");
        fs::create_dir_all(inner_svn.join(".svn")).expect("inner svn");
        fs::write(inner_svn.join(".svn/wc.db"), b"db").expect("wc.db");
        let svn_leaf = inner_svn.join("docs");
        fs::create_dir_all(&svn_leaf).expect("svn leaf");

        let ancestry2 = detect_ancestry(&svn_leaf);
        assert_eq!(ancestry2.git_root, Some(outer_git));
        assert_eq!(ancestry2.svn_root, Some(inner_svn));
        assert_eq!(ancestry2.nearest_kind(), Some(VcsRootKind::Svn));
    }
}
