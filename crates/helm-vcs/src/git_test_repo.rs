use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

pub(super) struct Repo {
    pub root: PathBuf,
    pub cancel: AtomicBool,
}

impl Repo {
    pub fn new() -> Option<Self> {
        if !crate::installed() {
            eprintln!("Skipping real Git test: Git is unavailable");
            return None;
        }
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "helm-git-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let repo = Self {
            root,
            cancel: AtomicBool::new(false),
        };
        repo.git(&["init", "-q"]);
        Some(repo)
    }

    pub fn git(&self, args: &[&str]) {
        crate::git(&self.root, args, &self.cancel).unwrap();
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}
