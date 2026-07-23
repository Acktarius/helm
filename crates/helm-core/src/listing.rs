//! Listing engine: enumerate → in-memory table → windowed query.

use helm_api::{Row, WindowResult};
use helm_vfs::{ListOptions, VPath, VfsProvider};

use crate::error::{CoreError, Result};

/// In-memory listing table built from a [`VfsProvider`] enumeration.
///
/// Rows are stored in stable Phase-0 order: directories first, then files,
/// lexicographic by name within each group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListingTable {
    rows: Vec<Row>,
}

impl ListingTable {
    /// Build a table from already-ordered rows (tests / property strategies).
    pub fn from_rows(rows: Vec<Row>) -> Self {
        Self { rows }
    }

    /// Enumerate `path` via `provider` into a stably ordered in-memory table.
    pub fn enumerate(provider: &dyn VfsProvider, path: &VPath) -> Result<Self> {
        let stream = provider.list(path, ListOptions::default())?;
        let mut rows = Vec::new();
        for entry in stream {
            let entry = entry.map_err(CoreError::from)?;
            rows.push(Row {
                name: entry.name,
                size: entry.metadata.size,
                is_dir: entry.metadata.is_dir,
                mtime: entry.metadata.mtime,
            });
        }
        sort_stable(&mut rows);
        Ok(Self { rows })
    }

    /// Return a bounded contiguous window of the listing.
    ///
    /// `rows.len()` never exceeds `len`. Order matches the full table.
    pub fn query_window(&self, offset: u64, len: u32) -> WindowResult {
        let total = self.rows.len() as u64;
        let start = offset as usize;
        if start >= self.rows.len() || len == 0 {
            return WindowResult {
                rows: Vec::new(),
                total,
            };
        }
        let end = start.saturating_add(len as usize).min(self.rows.len());
        WindowResult {
            rows: self.rows[start..end].to_vec(),
            total,
        }
    }
}

/// Enumerate `path` and return a bounded window — the CLI entry point.
pub fn list_window(
    provider: &dyn VfsProvider,
    path: &VPath,
    offset: u64,
    len: u32,
) -> Result<WindowResult> {
    Ok(ListingTable::enumerate(provider, path)?.query_window(offset, len))
}

fn sort_stable(rows: &mut [Row]) {
    rows.sort_by(|a, b| match (a.is_dir, b.is_dir) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a.name.cmp(&b.name),
    });
}
