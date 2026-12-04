use std::sync::atomic::AtomicUsize;

use super::*;

static LAUNCHES: AtomicUsize = AtomicUsize::new(0);

fn next_status(_: &Path, _: &AtomicBool) -> std::io::Result<&'static str> {
    LAUNCHES.fetch_add(1, Ordering::Relaxed);
    Ok("new")
}

#[test]
fn requests_during_a_slow_scan_queue_one_replacement_and_discard_the_old_result() {
    let (wake, ready) = mpsc::channel();
    let mut scans = Scans::new(next_status).with_waker(Arc::new(move || {
        wake.send(()).expect("scan completion");
    }));
    let root = PathBuf::from("fixture");
    // Reserve the running slot and hold its completion until all requests arrive.
    scans.next_generation += 1;
    let old = scans.next_generation;
    scans.running = Some((root.clone(), old));
    scans.entries.entry(root.clone()).or_default().generation = old;

    let batches = ["create", "modify", "rename", "delete"];
    for _ in batches {
        scans.request(&root, true);
    }
    let newest = scans.next_generation;
    assert_eq!(newest, old + batches.len() as u64);
    let expected_worktrees = vec![&root];
    assert_eq!(scans.queued.iter().collect::<Vec<_>>(), expected_worktrees);

    scans
        .send
        .send((root.clone(), old, Ok("obsolete")))
        .expect("old scan");
    assert!(scans.settle().is_empty());
    assert!(matches!(scans.state(&root), ScanState::Pending));

    ready
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("replacement");
    assert_eq!(scans.settle(), vec![root.clone()]);
    assert_eq!(scans.successful_generation(&root), newest);
    assert!(matches!(
        scans.state(&root),
        ScanState::Ready { status: &"new", .. }
    ));
    assert_eq!(LAUNCHES.load(Ordering::Relaxed), expected_worktrees.len());
}
