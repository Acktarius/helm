use helm_platform::elevation::*;
use helm_testkit::{ElevationScript, FakeElevationPort, FakeVfs, FaultRule, OpKind};
use helm_vfs::{VPath, VfsError, VfsProvider};
use std::sync::Arc;
use std::time::Duration;

#[derive(Default)]
struct Events(Vec<Event>);
impl Channel for Events {
    fn control(&mut self) -> Control {
        Control::Continue
    }
    fn event(&mut self, event: Event) -> std::io::Result<()> {
        self.0.push(event);
        Ok(())
    }
}

#[test]
fn approval_bypasses_the_denial_but_keeps_identity_and_no_replace() {
    let root = if cfg!(windows) {
        r"C:\fixture"
    } else {
        "/fixture"
    };
    let vfs = Arc::new(
        FakeVfs::builder()
            .dir("/protected")
            .file_with_content("/source", b"data".to_vec())
            .build()
            .with_native_root(root.into()),
    );
    let dest = VPath::parse("/protected/out").unwrap();
    vfs.schedule(
        FaultRule::fail(
            OpKind::Write,
            VfsError::AccessDenied {
                path: dest.display(),
            },
        )
        .on_path(&dest),
    );
    assert!(matches!(
        vfs.write(&dest, Default::default()),
        Err(VfsError::AccessDenied { .. })
    ));
    let port = FakeElevationPort::new(vfs.clone());
    let src = vfs.to_os_path(&VPath::parse("/source").unwrap()).unwrap();
    let path = vfs.to_os_path(&dest).unwrap();
    let action = Action::CopyFile {
        source: Source {
            identity: port.fingerprint(&src).unwrap(),
            path: src,
        },
        destination: Destination {
            parent: port.fingerprint(path.parent().unwrap()).unwrap(),
            path,
            replace: None,
        },
    };
    let mut review = Review {
        origin: 1,
        user: port.requester().unwrap(),
        actions: vec![action],
    };
    let mut events = Events::default();
    let m = review.launch(2, 0).unwrap();
    port.script(ElevationScript {
        consent: Consent::ConsentDeclined,
        ..Default::default()
    });
    assert_eq!(port.launch(&m, &mut events), Consent::ConsentDeclined);
    assert!(vfs.metadata(&dest).is_err());
    let m = review.launch(3, 0).unwrap();
    assert_eq!(port.launch(&m, &mut events), Consent::Approved);
    assert_eq!(vfs.read_bounded_no_follow(&dest, 10).unwrap(), b"data");
    assert_eq!(port.requests()[1], (m.clone(), m.digest().unwrap()));
    assert_eq!(
        events.0.last(),
        Some(&Event::Item {
            index: 0,
            outcome: Outcome::Done
        })
    );
    port.launch(&review.launch(4, 0).unwrap(), &mut events);
    assert!(matches!(
        events.0.last(),
        Some(Event::Item {
            outcome: Outcome::DestinationOccupied,
            ..
        })
    ));
    vfs.set_attributes(
        &VPath::parse("/source").unwrap(),
        &helm_vfs::SetAttributesRequest {
            mtime: Some(21),
            ..Default::default()
        },
    )
    .unwrap();
    port.launch(&review.launch(5, 0).unwrap(), &mut events);
    assert!(matches!(
        events.0.last(),
        Some(Event::Item {
            outcome: Outcome::Changed { .. },
            ..
        })
    ));
    review.actions.push(review.actions[0].clone());
    port.script(ElevationScript {
        crash_after: Some(1),
        outcomes: vec![Some(Outcome::StillDenied)],
        ..Default::default()
    });
    assert!(matches!(
        port.launch(&review.launch(6, 0).unwrap(), &mut events),
        Consent::LaunchFailed { .. }
    ));
    assert_eq!(
        events.0.last(),
        Some(&Event::Item {
            index: 0,
            outcome: Outcome::StillDenied
        })
    );
    port.script(ElevationScript {
        latency: Duration::from_secs(121),
        ..Default::default()
    });
    assert_eq!(
        port.launch(&review.launch(7, 0).unwrap(), &mut events),
        Consent::HelperRefused {
            reason: Refusal::Expired
        }
    );
    port.set_availability(Err(Unavailable::HelperMissing));
    assert_eq!(port.requester(), Err(Unavailable::HelperMissing));
}
