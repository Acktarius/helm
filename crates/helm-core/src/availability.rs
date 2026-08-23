//! Pure availability projections from cached classification and connection facts.

use helm_api::LocationAvailability;

use crate::LocationKind;

/// Project a cached Location classification without probing or status machinery.
pub fn location_availability(kind: LocationKind) -> LocationAvailability {
    match kind {
        LocationKind::System | LocationKind::Local | LocationKind::Remote => {
            LocationAvailability::Available
        }
        LocationKind::Network => LocationAvailability::Unknown,
    }
}

/// Project cached mounted/connected identity into reachability.
///
/// Disconnected means only that no matching mounted Location exists; without a
/// cached negative reachability fact its availability remains unknown.
pub fn connection_availability(connected: bool) -> LocationAvailability {
    if connected {
        LocationAvailability::Available
    } else {
        LocationAvailability::Unknown
    }
}
