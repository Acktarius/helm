//! Real-filesystem stress-tree generator for enumerate/sort/filter benches.
//!
//! Emits a flat directory of deterministically-named, zero-byte files.
//! Deliberately minimal — a plain `File::create` loop — so generation cost
//! never distorts what a bench is measuring. The 100k-entry scale this is
//! meant for runs only from benches (task 7.x); unit tests here only smoke
//! a small count.

use std::io;
use std::path::Path;

/// Create `entries` deterministically-named, zero-byte files directly under
/// `dir` (creating `dir` itself if needed).
///
/// Names are `stress_{i:06}.dat` for `i` in `0..entries` — stable across
/// runs/OSes, sortable lexicographically in numeric order for the common
/// case, and cheap to generate (no content, no subdirectories).
pub fn materialize_stress_tree(dir: &Path, entries: usize) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for i in 0..entries {
        let path = dir.join(format!("stress_{i:06}.dat"));
        std::fs::File::create(&path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn materialize_stress_tree_smoke_count() {
        let dir = tempfile::tempdir().expect("tempdir");
        materialize_stress_tree(dir.path(), 200).expect("materialize_stress_tree must succeed");

        let count = std::fs::read_dir(dir.path()).expect("read_dir").count();
        assert_eq!(count, 200);
    }
}
