use super::*;

fn status(_: &Path, _: &AtomicBool) -> std::io::Result<helm_vcs::Status> {
    Ok(helm_vcs::Status::default())
}

#[test]
fn an_ignore_batch_finishing_after_a_new_scan_does_not_publish() {
    let (events, invalidations) = mpsc::channel();
    let markers = GitMarkers::new(events);
    let (completed, ready) = mpsc::channel();
    let root = PathBuf::from("fixture");
    let path = root.join("visible");
    let tab = TabId::new(1);
    let name = VfsName::from("candidate");
    {
        let mut cache = markers.shared.lock();
        cache.scans = Scans::new(status).with_waker(Arc::new(move || {
            completed.send(()).expect("status completed");
        }));
        cache.tabs.insert(tab, path.clone());
        cache.directories.push_back((
            path.clone(),
            Directory::Worktree {
                root: root.clone(),
                path: path.clone(),
                git_dir: None,
            },
        ));
        cache.scans.request(&root, false);
    }
    let generation = |refresh| {
        if refresh {
            markers.request_rescan(&root);
        }
        ready
            .recv_timeout(Duration::from_secs(5))
            .expect("status ready");
        let mut cache = markers.shared.lock();
        assert_eq!(cache.scans.settle(), vec![root.clone()]);
        cache.scans.successful_generation(&root)
    };
    let old = generation(false);
    markers.shared.lock().checked.insert(
        path.clone(),
        Checked {
            generation: old,
            pending: true,
            names: HashMap::new(),
        },
    );
    let current = generation(true);
    assert!(current > old);
    let batch = vec![name.clone()];
    let flags = vec![true; batch.len()];
    publish_checked(
        &markers.shared,
        &markers.cancel,
        &root,
        &path,
        old,
        batch,
        flags,
    );
    assert!(markers.shared.lock().checked[&path].names.is_empty());
    assert!(invalidations.try_recv().is_err());

    // The same result is delivered for a batch tied to the current scan.
    markers
        .shared
        .lock()
        .checked
        .get_mut(&path)
        .expect("cached check")
        .generation = current;
    publish_checked(
        &markers.shared,
        &markers.cancel,
        &root,
        &path,
        current,
        vec![name.clone()],
        vec![true],
    );
    assert_eq!(
        markers.shared.lock().checked[&path].names.get(&name),
        Some(&true)
    );
    assert!(
        matches!(invalidations.try_recv(), Ok(TaggedEvent::GitMarkersChanged { tab: changed, .. }) if changed == tab)
    );
}
