# system-file-properties Specification

## Purpose
TBD - created by archiving change system-file-properties. Update Purpose after archive.
## Requirements
### Requirement: Bounded handoff to the operating system's properties dialog
Helm SHALL be able to ask the operating system to show its own Properties dialog
for a chosen set of files, behind an injectable platform service alongside the
existing clipboard, drag and application-launch adapters. The request SHALL carry
exact OS paths, SHALL be bounded by item count with the count checked before
collection, and SHALL refuse an oversized set with an actionable message rather
than truncating it. Paths SHALL be converted to the platform's required form
using platform APIs, never by string-concatenating a scheme onto a displayed
name. The service MUST NOT read file contents, mutate any file or permission, or
require elevation.

#### Scenario: Ordinary local files reach the system dialog
- **WHEN** a chosen set whose every entry has an OS-accessible path is handed off
- **THEN** the platform service receives exactly those paths, unchanged, and
  reports that the request was accepted

#### Scenario: Awkward names survive the handoff
- **WHEN** the chosen set contains names with spaces, `&`, quotes or non-ASCII
  characters
- **THEN** the paths delivered to the platform are byte-for-byte the originals,
  with no shell interpretation and no lossy display form substituted

#### Scenario: An oversized set is refused, not trimmed
- **WHEN** a handoff is requested for more items than the bound allows
- **THEN** Helm refuses with a message naming the limit, and no dialog is
  requested for any of them

### Requirement: Platform support is reported, never assumed
The service SHALL answer whether the system properties route is actually
available on the running system, and that answer SHALL reflect a real check
rather than a compile-time assumption. Where the platform facility is absent,
unreachable, or refuses the request, the service SHALL report it as unavailable
with a reason, and MUST NOT report success.

#### Scenario: Absent desktop facility reports unavailable
- **WHEN** no implementation of the platform's properties facility can be reached
- **THEN** the service reports the route unavailable with a reason, and no
  success is reported to the caller

#### Scenario: An unresponsive desktop cannot wedge Helm
- **WHEN** the platform facility accepts the request but does not answer
- **THEN** the call is bounded by a timeout, navigation and listing queries
  remain available throughout, and the timeout is reported as unavailable

### Requirement: Helm does not own the system dialog
Helm SHALL treat the handoff as a request, not a window it manages. It MUST NOT
claim to control the resulting dialog's position, focus, or lifetime, and MUST
NOT block on the dialog being closed. A handoff that was accepted SHALL be
reported as accepted, and nothing further about the dialog SHALL be asserted.

#### Scenario: Accepted handoff does not wait for the user
- **WHEN** the system dialog request is accepted
- **THEN** the command completes without waiting for the dialog to be dismissed,
  and Helm remains fully usable
