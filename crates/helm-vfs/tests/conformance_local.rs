//! `LocalProvider` against the shared write-side conformance suite.
//!
//! The write side does not exist yet (task group 6), so `LocalProvider`
//! reports every write-side capability as `false` and every case that needs one
//! reports a **named skip**. That is not a placeholder: it is the `false` half
//! of "capability flags are obligations" checked against a real filesystem —
//! each unimplemented operation must refuse with
//! [`VfsError::Unsupported`](helm_vfs::VfsError::Unsupported) having changed
//! nothing on disk — and it pins the registration shape so group 6 flips flags
//! and shortens the skip list rather than inventing a harness.
//!
//! Group 6 also has to revisit the [`Expectations`] below. They are the
//! contract's defaults today, which is honest while nothing that branches on
//! them runs; the moment `write` is implemented, the case-collision case starts
//! running and a case-insensitive host will fail it until the declaration says
//! so. That failure is the suite doing its job.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use helm_testkit::conformance::{self, Expectations, ProviderInstance, ProviderUnderTest};
use helm_vfs::LocalProvider;

#[test]
fn local_provider_refuses_every_unimplemented_write_operation_and_names_every_skip() {
    // Each case's temporary directory, recorded as the factory hands it out,
    // so the assertions below can prove both halves of "a fresh provider per
    // case, over a directory it owns and removes".
    let roots: Arc<Mutex<Vec<PathBuf>>> = Arc::new(Mutex::new(Vec::new()));
    let recorder = Arc::clone(&roots);

    let under_test = ProviderUnderTest::new("LocalProvider", Expectations::default(), move || {
        let dir = tempfile::tempdir().expect("temporary directory for one conformance case");
        recorder
            .lock()
            .expect("root recorder")
            .push(dir.path().to_path_buf());
        // `dir` is handed to the instance, not dropped here: its `Drop`
        // removes the tree once the case is over, which is what makes "no test
        // writes outside a directory it owns" a property of the harness rather
        // than a convention each test has to remember.
        ProviderInstance::owning(Box::new(LocalProvider::new(dir.path().to_path_buf())), dir)
    });

    let report = conformance::run(&under_test);

    assert_eq!(
        report.passed_case_names(),
        vec!["capability_flags_are_obligations"],
        "until the write side lands, the capability obligations are the only thing \
         `LocalProvider` can be held to\n{}",
        report.render()
    );

    let expected_skips: Vec<&str> = conformance::cases()
        .iter()
        .map(|case| case.name())
        .filter(|name| *name != "capability_flags_are_obligations")
        .collect();
    report.assert_conformant_with_skips(&expected_skips);

    let roots = roots.lock().expect("root recorder");
    assert_eq!(
        roots.len(),
        conformance::cases().len(),
        "the factory must be called once per case — a shared provider lets one case pass \
         on another's leftovers"
    );
    let mut unique = roots.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), roots.len(), "each case needs its own root");
    for root in unique {
        assert!(
            !root.exists(),
            "the temporary root {} outlived its case",
            root.display()
        );
    }
}
