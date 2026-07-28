//! The in-memory filesystem model behind [`FakeVfs`](super::FakeVfs).
//!
//! This module owns the *semantics*: what `mkdir`, `delete`, `rename`, `read`
//! and `write` mean, and which typed [`VfsError`] each failure produces. The
//! provider surface in [`super`] is a thin shell over it, the fixture loader
//! in [`super::fixture`] only builds trees, and the fault machinery in
//! [`super::faults`] only decides *when* an operation is allowed to reach
//! here. Every rule below is the contract documented on
//! [`helm_vfs::VfsProvider`]; if the two ever disagree, the trait wins.
//!
//! # Staging is the whole atomic-publish mechanism
//!
//! In-flight writes live in [`Tree::staged`], a map keyed by an opaque
//! [`StageId`] that **no lookup path consults** — not [`Tree::metadata`], not
//! [`Tree::children`], not [`Tree::open_read`]. A staged write is therefore
//! not "hidden from `list`"; it is unreachable by any operation at all, which
//! is the only version of the promise that survives someone calling
//! `metadata` instead of `list`.
//!
//! That also means a leaked staging slot is invisible to every *operation*,
//! so [`Tree::staged_writes`] exposes it out of band for
//! [`FakeVfs::inspect`](super::FakeVfs::inspect). On a real filesystem the
//! same leftover would be a directory entry a listing could show; here it
//! cannot be, which is a property of this model and not a proof about disks.

use std::collections::BTreeMap;

use helm_vfs::{
    DeleteMode, DirEntry, FileType, Metadata, ReadHandle, RenameOptions, Result as VfsResult,
    StagingTag, VPath, VfsError, VfsName,
};

use super::handles::FakeReadSource;

/// Key identifying a node: its path segments. The root is the empty vector.
///
/// Segment-wise rather than string-wise on purpose: `/a` is a prefix of
/// `/a/b` but not of `/ab`, and only a segment comparison gets that right for
/// every name — including the non-UTF-8 ones this harness must round-trip.
pub(crate) type Key = Vec<VfsName>;

/// Opaque handle to one in-flight (staged, unpublished) write.
///
/// Allocated from a monotonic counter, which is what makes iterating
/// [`Tree::staged`] yield handles in the order they were opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct StageId(u64);

/// One in-flight write: where it would land, and what it has accepted.
///
/// The destination is recorded at [`Tree::begin_write`] so that a leaked slot
/// can *name itself* during inspection. A bare byte count answers "how much
/// leaked" but not "leaked where", and the second question is the one a
/// crash-safety assertion is actually asking.
#[derive(Debug)]
pub(crate) struct Staged {
    pub(crate) dest: Key,
    pub(crate) bytes: Vec<u8>,
    /// The [`StagingTag`] this write was opened under, if any.
    ///
    /// The fake has no filenames to fold a tag into, so it simply remembers
    /// it — but it must remember it, or `discard_incomplete` could not be
    /// modelled here and the engine's recovery path would be testable only
    /// against a real disk. `helm-testkit` exists so that core logic is not.
    pub(crate) tag: Option<StagingTag>,
}

/// The bytes of a file node.
#[derive(Debug, Clone)]
pub(crate) enum FileBody {
    /// A fixture that declared a *size* but no content (`file("/a.txt", 12)`).
    ///
    /// Reads yield that many zero bytes, generated on the fly: a fixture may
    /// declare a gigabyte without the harness allocating one, and the answer
    /// is still deterministic and identical on every platform. Writing to
    /// such a node replaces it with [`Self::Bytes`].
    Declared(u64),
    /// Explicit content — from `file_with_content` or from a completed write.
    Bytes(Vec<u8>),
}

impl FileBody {
    fn size(&self) -> u64 {
        match self {
            Self::Declared(size) => *size,
            Self::Bytes(bytes) => bytes.len() as u64,
        }
    }
}

/// What a node is.
#[derive(Debug, Clone)]
pub(crate) enum NodeKind {
    Dir,
    File(FileBody),
}

/// One node in the fake tree.
#[derive(Debug, Clone)]
pub(crate) struct Node {
    pub(crate) kind: NodeKind,
    pub(crate) is_hidden: bool,
}

impl Node {
    pub(crate) fn dir(is_hidden: bool) -> Self {
        Self {
            kind: NodeKind::Dir,
            is_hidden,
        }
    }

    pub(crate) fn file(body: FileBody, is_hidden: bool) -> Self {
        Self {
            kind: NodeKind::File(body),
            is_hidden,
        }
    }

    pub(crate) fn is_dir(&self) -> bool {
        matches!(self.kind, NodeKind::Dir)
    }

    fn size(&self) -> u64 {
        match &self.kind {
            NodeKind::Dir => 0,
            NodeKind::File(body) => body.size(),
        }
    }

    pub(crate) fn metadata(&self) -> Metadata {
        Metadata {
            file_type: if self.is_dir() {
                FileType::Dir
            } else {
                FileType::File
            },
            is_hidden: self.is_hidden,
            size: self.size(),
            // The fake reports no mtime: a deterministic harness has no clock
            // of its own, and `TestClock` drives time where it matters.
            mtime: None,
        }
    }
}

/// Render a [`Key`] the way [`VPath::display`] would, for error messages.
fn display_key(key: &[VfsName]) -> String {
    VPath::from_segments(key.to_vec()).display()
}

/// The whole in-memory medium: published nodes plus unpublished staging.
#[derive(Debug)]
pub(crate) struct Tree {
    nodes: BTreeMap<Key, Node>,
    /// Content accepted by write handles that have not published yet.
    ///
    /// Deliberately a separate map from `nodes`: see the module docs. Ordered
    /// rather than hashed, so inspecting it yields open order on every run —
    /// a crash test whose expected leftovers permute between runs gets re-run
    /// until green and then ignored.
    staged: BTreeMap<StageId, Staged>,
    next_stage: u64,
}

impl Tree {
    /// Build a tree from an already-assembled node map, ensuring a root.
    pub(crate) fn new(mut nodes: BTreeMap<Key, Node>) -> Self {
        nodes.entry(Key::new()).or_insert_with(|| Node::dir(false));
        Self {
            nodes,
            staged: BTreeMap::new(),
            next_stage: 0,
        }
    }

    /// Number of writes accepted but not yet published or discarded.
    ///
    /// Medium inspection for the abandonment tests: it proves a staging slot
    /// was *released*, not merely unreachable.
    pub(crate) fn staged_write_count(&self) -> usize {
        self.staged.len()
    }

    /// Every in-flight write, in the order its handle was opened.
    pub(crate) fn staged_writes(&self) -> impl Iterator<Item = &Staged> {
        self.staged.values()
    }

    /// Direct children of `key`, in the harness's stable display order:
    /// directories first, then files, lexicographic within each group.
    pub(crate) fn children(&self, path: &VPath) -> VfsResult<Vec<DirEntry>> {
        let parent = path.segments();
        let node = self.require(parent, path)?;
        if !node.is_dir() {
            return Err(VfsError::NotADirectory {
                path: path.display(),
            });
        }

        let parent_len = parent.len();
        let mut entries: Vec<DirEntry> = self
            .nodes
            .iter()
            .filter(|(child, _)| child.len() == parent_len + 1 && child[..parent_len] == *parent)
            .map(|(child, node)| DirEntry {
                name: child[parent_len].clone(),
                metadata: node.metadata(),
            })
            .collect();

        entries.sort_by(|a, b| match (a.metadata.is_dir(), b.metadata.is_dir()) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.name.cmp(&b.name),
        });
        Ok(entries)
    }

    pub(crate) fn metadata(&self, path: &VPath) -> VfsResult<Metadata> {
        Ok(self.require(path.segments(), path)?.metadata())
    }

    /// Open `path` for reading, snapshotting its content as of now.
    pub(crate) fn open_read(&self, path: &VPath) -> VfsResult<ReadHandle> {
        let node = self.require(path.segments(), path)?;
        match &node.kind {
            NodeKind::Dir => Err(VfsError::IsADirectory {
                path: path.display(),
            }),
            NodeKind::File(body) => Ok(ReadHandle::new(Box::new(FakeReadSource::new(body)))),
        }
    }

    /// Create exactly one directory. See [`helm_vfs::VfsProvider::mkdir`].
    pub(crate) fn mkdir(&mut self, path: &VPath) -> VfsResult<()> {
        let key = path.segments().to_vec();
        if self.nodes.contains_key(&key) {
            // Covers the root, which always exists.
            return Err(VfsError::AlreadyExists {
                path: path.display(),
            });
        }
        self.require_parent_dir(&key)?;
        self.nodes.insert(key, Node::dir(false));
        Ok(())
    }

    /// Delete `path`. See [`helm_vfs::VfsProvider::delete`].
    pub(crate) fn delete(&mut self, path: &VPath, mode: DeleteMode) -> VfsResult<()> {
        let key = path.segments().to_vec();
        if key.is_empty() {
            return Err(VfsError::InvalidInput {
                message: "cannot delete the provider root".to_owned(),
            });
        }
        let node = self.require(&key, path)?;

        if node.is_dir() && matches!(mode, DeleteMode::Single) && self.has_children(&key) {
            return Err(VfsError::DirectoryNotEmpty {
                path: path.display(),
            });
        }

        self.remove_subtree(&key);
        Ok(())
    }

    /// Move `from` to `to`. See [`helm_vfs::VfsProvider::rename`] for the
    /// full contract, including why an existing destination is refused by
    /// default rather than silently replaced.
    pub(crate) fn rename(
        &mut self,
        from: &VPath,
        to: &VPath,
        opts: RenameOptions,
    ) -> VfsResult<()> {
        let from_key = from.segments().to_vec();
        let to_key = to.segments().to_vec();

        if from_key == to_key {
            // POSIX: renaming a path onto itself changes nothing and succeeds.
            // Checked before existence so the no-op stays a no-op, but after
            // nothing else — a missing path is still NotFound below.
            self.require(&from_key, from)?;
            return Ok(());
        }
        if from_key.is_empty() {
            return Err(VfsError::InvalidInput {
                message: "cannot rename the provider root".to_owned(),
            });
        }
        if to_key.len() > from_key.len() && to_key[..from_key.len()] == from_key[..] {
            return Err(VfsError::InvalidInput {
                message: format!(
                    "cannot move {} into its own descendant {}",
                    from.display(),
                    to.display()
                ),
            });
        }

        let source_is_dir = self.require(&from_key, from)?.is_dir();
        self.require_parent_dir(&to_key)?;

        if let Some(existing) = self.nodes.get(&to_key) {
            let replaceable = opts.overwrite && !existing.is_dir() && !source_is_dir;
            if !replaceable {
                return Err(VfsError::AlreadyExists { path: to.display() });
            }
            // A replaceable destination is a single file node by definition.
            self.nodes.remove(&to_key);
        }

        let moved: Vec<(Key, Node)> = self
            .nodes
            .iter()
            .filter(|(key, _)| key.len() >= from_key.len() && key[..from_key.len()] == from_key[..])
            .map(|(key, node)| {
                let mut rekeyed = to_key.clone();
                rekeyed.extend_from_slice(&key[from_key.len()..]);
                (rekeyed, node.clone())
            })
            .collect();
        self.remove_subtree(&from_key);
        self.nodes.extend(moved);
        Ok(())
    }

    /// Open `path` for writing, allocating a staging slot.
    ///
    /// Nothing about `path` changes here — that is the point.
    pub(crate) fn begin_write(
        &mut self,
        path: &VPath,
        tag: Option<StagingTag>,
    ) -> VfsResult<StageId> {
        let key = path.segments().to_vec();
        if let Some(existing) = self.nodes.get(&key) {
            if existing.is_dir() {
                return Err(VfsError::IsADirectory {
                    path: path.display(),
                });
            }
        }
        self.require_parent_dir(&key)?;

        let id = StageId(self.next_stage);
        self.next_stage += 1;
        self.staged.insert(
            id,
            Staged {
                dest: key,
                bytes: Vec::new(),
                tag,
            },
        );
        Ok(id)
    }

    /// Release every staging slot for `dest` opened under `tag`.
    ///
    /// The in-memory counterpart of removing an orphaned staging file. Matches
    /// on destination **and** tag together: a slot for the same destination
    /// under a different tag belongs to somebody else's in-flight write, and
    /// the trait obliges us to leave it alone.
    pub(crate) fn discard_tagged(&mut self, dest: &VPath, tag: &StagingTag) {
        let key = dest.segments();
        self.staged
            .retain(|_, staged| !(staged.dest == key && staged.tag.as_ref() == Some(tag)));
    }

    /// Append accepted bytes to a staging slot.
    pub(crate) fn stage_bytes(&mut self, id: StageId, buf: &[u8]) -> VfsResult<usize> {
        let staged = self.staged.get_mut(&id).ok_or_else(|| VfsError::Other {
            message: "write handle used after it completed".to_owned(),
        })?;
        staged.bytes.extend_from_slice(buf);
        Ok(buf.len())
    }

    /// Publish a staging slot at `path`, atomically.
    ///
    /// The slot is consumed whatever the outcome: a publish that fails
    /// validation leaves neither a destination nor a staged remnant, which is
    /// what "a failed write leaves the medium as it was" means here.
    pub(crate) fn publish(&mut self, id: StageId, path: &VPath) -> VfsResult<()> {
        let staged = self.staged.remove(&id).ok_or_else(|| VfsError::Other {
            message: "write handle completed twice".to_owned(),
        })?;

        let key = path.segments().to_vec();
        // Re-validate: the medium may have changed while bytes were flowing.
        if let Some(existing) = self.nodes.get(&key) {
            if existing.is_dir() {
                return Err(VfsError::IsADirectory {
                    path: path.display(),
                });
            }
        }
        self.require_parent_dir(&key)?;

        let is_hidden = self
            .nodes
            .get(&key)
            .map_or_else(|| default_hidden(&key), |node| node.is_hidden);
        self.nodes
            .insert(key, Node::file(FileBody::Bytes(staged.bytes), is_hidden));
        Ok(())
    }

    /// Drop a staging slot without publishing anything.
    pub(crate) fn discard(&mut self, id: StageId) {
        self.staged.remove(&id);
    }

    fn require(&self, key: &[VfsName], path: &VPath) -> VfsResult<&Node> {
        self.nodes.get(key).ok_or_else(|| VfsError::NotFound {
            path: path.display(),
        })
    }

    fn require_parent_dir(&self, key: &[VfsName]) -> VfsResult<()> {
        let Some((_, parent)) = key.split_last() else {
            return Ok(()); // the root has no parent to validate
        };
        match self.nodes.get(parent) {
            None => Err(VfsError::NotFound {
                path: display_key(parent),
            }),
            Some(node) if !node.is_dir() => Err(VfsError::NotADirectory {
                path: display_key(parent),
            }),
            Some(_) => Ok(()),
        }
    }

    fn has_children(&self, key: &[VfsName]) -> bool {
        self.nodes
            .keys()
            .any(|other| other.len() > key.len() && other[..key.len()] == *key)
    }

    fn remove_subtree(&mut self, key: &[VfsName]) {
        self.nodes
            .retain(|other, _| !(other.len() >= key.len() && other[..key.len()] == *key));
    }
}

/// Whether a freshly created file at `key` counts as hidden.
///
/// The fake follows the Unix convention its fixtures are written in — a
/// leading dot — so that a file written as `.config` lists the same way a
/// fixture-declared `.config` does. Real per-platform hidden semantics live
/// in the providers, not here.
fn default_hidden(key: &[VfsName]) -> bool {
    key.last()
        .is_some_and(|name| name.display().starts_with('.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> Tree {
        Tree::new(BTreeMap::new())
    }

    fn vp(path: &str) -> VPath {
        VPath::parse(path).expect("valid test path")
    }

    /// Prefix matching is segment-wise: `/a` must not be treated as a parent
    /// of `/ab`. A string-prefix implementation passes every test that uses
    /// unrelated names and then deletes the wrong subtree in the field.
    #[test]
    fn subtree_removal_does_not_match_a_name_sharing_a_prefix() {
        let mut tree = tree();
        tree.mkdir(&vp("/a")).expect("mkdir /a");
        tree.mkdir(&vp("/ab")).expect("mkdir /ab");

        tree.delete(&vp("/a"), DeleteMode::Recursive)
            .expect("recursive delete");

        assert!(tree.metadata(&vp("/a")).is_err());
        assert!(
            tree.metadata(&vp("/ab")).is_ok(),
            "/ab shares a string prefix with /a but is not inside it"
        );
    }

    #[test]
    fn a_directory_is_not_populated_by_a_sibling_with_a_shared_prefix() {
        let mut tree = tree();
        tree.mkdir(&vp("/a")).expect("mkdir /a");
        tree.mkdir(&vp("/ab")).expect("mkdir /ab");

        tree.delete(&vp("/a"), DeleteMode::Single)
            .expect("/a is empty, so a non-recursive delete must succeed");
    }

    #[test]
    fn a_file_written_with_a_leading_dot_is_hidden_like_a_fixture_one() {
        let mut tree = tree();
        let dest = vp("/.config");
        let stage = tree.begin_write(&dest, None).expect("begin");
        tree.stage_bytes(stage, b"x").expect("stage");
        tree.publish(stage, &dest).expect("publish");

        assert!(tree.metadata(&dest).expect("metadata").is_hidden);
    }

    /// Overwriting must not silently un-hide (or hide) the destination: the
    /// existing node's flag wins over the name-derived default.
    #[test]
    fn overwriting_preserves_the_destinations_hidden_flag() {
        let mut nodes = BTreeMap::new();
        nodes.insert(
            vec![VfsName::from("plain.txt")],
            Node::file(FileBody::Declared(3), true),
        );
        let mut tree = Tree::new(nodes);

        let dest = vp("/plain.txt");
        let stage = tree.begin_write(&dest, None).expect("begin");
        tree.publish(stage, &dest).expect("publish");

        assert!(
            tree.metadata(&dest).expect("metadata").is_hidden,
            "an overwrite must not reset flags the fixture set"
        );
    }
}
