use std::io::{self, BufReader, Cursor};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::git_test_repo::Repo;
use crate::ignore_query::{await_batch, exchange_batch};
use crate::IgnoreQuery;

#[test]
fn fake_git_batch_distinguishes_nested_rules_negation_and_tracked_files() {
    let paths = ["nested/drop.log", "nested/keep.log", "nested/tracked.log"];
    let fixture = b"nested/.gitignore\x001\0*.log\0./nested/drop.log\0\
                    nested/.gitignore\x002\0!keep.log\0./nested/keep.log\0\
                    \0\0\0./nested/tracked.log\0";
    let input: Vec<_> = paths
        .iter()
        .map(|name| format!("./{name}").into_bytes())
        .collect();
    let mut sent = Vec::new();
    let mut stdout = BufReader::new(Cursor::new(fixture));
    assert_eq!(
        exchange_batch(&mut sent, &mut stdout, &input).unwrap(),
        [true, false, false]
    );
    assert_eq!(
        sent,
        b"./nested/drop.log\0./nested/keep.log\0./nested/tracked.log\0"
    );
}

#[test]
fn cancelled_wait_does_not_need_a_reply_from_git() {
    let (_unanswered, pending_reply) = std::sync::mpsc::sync_channel::<io::Result<Vec<bool>>>(1);
    assert_eq!(
        await_batch(pending_reply, &AtomicBool::new(true))
            .unwrap_err()
            .kind(),
        io::ErrorKind::Interrupted
    );
}

#[test]
fn real_git_serves_multiple_batches_and_cancels_the_session() {
    let Some(repo) = Repo::new() else { return };
    let root = &repo.root;
    std::fs::create_dir(root.join("nested")).unwrap();
    std::fs::write(root.join(".gitignore"), "target/\n").unwrap();
    std::fs::create_dir(root.join("target")).unwrap();
    std::fs::write(root.join("nested/.gitignore"), "*.log\n!keep.log\n").unwrap();
    std::fs::write(root.join("nested/tracked.log"), "tracked").unwrap();
    repo.git(&["add", "-f", "nested/tracked.log"]);
    std::fs::write(root.join(".git/info/exclude"), "info.tmp\n").unwrap();
    std::fs::write(root.join("global-rules"), "global.tmp\n").unwrap();
    repo.git(&["config", "core.excludesFile", "global-rules"]);

    let mut query = IgnoreQuery::open(root).unwrap();
    let first = ["target", "nested", "info.tmp", "global.tmp"].map(Path::new);
    assert_eq!(
        query.check(&first, &repo.cancel).unwrap(),
        [true, false, true, true]
    );
    let second = ["nested/drop.log", "nested/keep.log", "nested/tracked.log"].map(Path::new);
    assert_eq!(
        query.check(&second, &repo.cancel).unwrap(),
        [true, false, false]
    );

    let large: Vec<_> = (0..4096)
        .map(|i| format!("nested/long-name-{i:04}.log"))
        .collect();
    let paths: Vec<_> = large.iter().map(Path::new).collect();
    assert_eq!(
        query.check(&paths, &repo.cancel).unwrap(),
        vec![true; paths.len()]
    );
    repo.cancel.store(true, Ordering::Release);
    assert_eq!(
        query.check(&second, &repo.cancel).unwrap_err().kind(),
        io::ErrorKind::Interrupted
    );
    assert!(query.check(&second, &AtomicBool::new(false)).is_err());
}
