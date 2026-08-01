//! Public discovery exports stay reachable through `helm_platform::discovery`.

use std::time::Duration;

use helm_platform::discovery::{
    DiscoveryProbe, FakeDiscovery, MdnsDiscoveryProbe, SERVICE_TYPE_SFTP_SSH, SERVICE_TYPE_SMB,
};

#[test]
fn discovery_exports_are_injectable() {
    let fake: Box<dyn DiscoveryProbe> = Box::new(FakeDiscovery::new());
    let snapshot = fake.browse(Duration::from_millis(1));
    assert!(snapshot.services.is_empty());
    assert!(snapshot.errors.is_empty());

    let _native: Box<dyn DiscoveryProbe> = Box::new(MdnsDiscoveryProbe::new());
    assert!(SERVICE_TYPE_SMB.ends_with("._tcp.local."));
    assert!(SERVICE_TYPE_SFTP_SSH.ends_with("._tcp.local."));
}
