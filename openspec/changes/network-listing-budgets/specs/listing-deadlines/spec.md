## MODIFIED Requirements

### Requirement: Listing session enforces deadline policy
`ListingSession` SHALL apply a configurable threshold policy backed by an
injected `Clock`. The policy SHALL define an **indicator** threshold after which
an enumeration that has made no progress is marked slow, and a **stall**
threshold after which an enumeration that has made no progress is marked stalled
and a caller-visible cancel becomes appropriate. Default values SHALL be an
indicator threshold of 500 ms for every provider, and a stall threshold of 1 s
for local budgets and 5 s for network budgets.

Both thresholds SHALL be measured from the enumeration's **last progress** — the
later of enumeration start and the most recent landed batch — not from
enumeration start alone. A provider that yields some entries and then stops
responding is as stalled as one that never yielded any, and the caller needs the
same indicator and the same cancel in both cases.

Elapsed time alone SHALL NOT fail an enumeration. An enumeration that has made no
progress SHALL remain in the stalled phase indefinitely until rows land, the
provider stream ends, the provider reports an error, or the caller cancels. Tests
MUST prove these thresholds using the injected clock, not host wall-clock.

#### Scenario: Slow phase before first batch
- **WHEN** a provider yields no listing batches and the injected clock advances past the indicator threshold
- **THEN** the session reports a slow enumeration phase while still incomplete

#### Scenario: Stalled phase after the stall threshold
- **WHEN** a provider yields no listing batches and the injected clock advances past the stall threshold
- **THEN** the session reports a stalled enumeration phase while still incomplete, and does not fail

#### Scenario: Slowness alone never fails an enumeration
- **WHEN** a provider yields no listing batches and the injected clock advances far beyond every threshold
- **THEN** the session remains stalled and incomplete, reports no listing error, and continues to accept rows if the provider later yields them

#### Scenario: Slow empty directory completes as empty
- **WHEN** a provider's stream ends without yielding any entry, after the injected clock has advanced past every threshold
- **THEN** the session ends complete with zero rows and no listing error

#### Scenario: Enumeration that stops mid-listing is marked stalled
- **WHEN** a provider lands one or more batches and then yields nothing while the injected clock advances past the stall threshold
- **THEN** the session reports the stalled phase, retains the rows already landed, remains incomplete, and records no listing error

#### Scenario: Progress resets the thresholds
- **WHEN** a provider lands a batch while the session is marked slow or stalled
- **THEN** the session returns to streaming, and the thresholds are measured afresh from that batch

#### Scenario: Late first batch is kept
- **WHEN** a provider yields its first entry only after the injected clock has advanced past the stall threshold
- **THEN** the entry lands in the session's table and the session proceeds to complete normally

### Requirement: Open does not block on provider list
Starting a listing session MUST return to the caller without waiting indefinitely
for `VfsProvider::list` or the first stream item. The initial `list` call and
stream pulls SHALL run under the session worker subject to the same threshold
policy.

#### Scenario: Hung list does not stall open
- **WHEN** the provider's `list` hangs until cancelled under the test harness
- **THEN** `ListingSession::open` (or equivalent) returns promptly with a live session handle, and the hang is observed as slow then stalled on the session rather than as a blocked open call

## ADDED Requirements

### Requirement: Listing budgets are provider-aware
The workspace SHALL resolve a listing budget for each session it opens, choosing
a **network** budget when the resolved VFS provider kind is a remote kind, or
when the longest-prefix cached `Location` covering the logical path has kind
`Network` or `Remote`; otherwise it SHALL choose the **local** budget.

The Location-prefix rule is required because an OS-mounted network share (GVfs,
CIFS) is served by the local provider and is indistinguishable from a local path
by provider kind alone. Classification SHALL read only the already-cached
Location registry and MUST NOT probe the filesystem or refresh locations.

#### Scenario: OS-mounted network share gets the network budget
- **WHEN** a session is opened on a path under a cached Location of kind `Network` that is served by the local provider
- **THEN** the session applies the network stall threshold, not the local one

#### Scenario: Remote provider gets the network budget
- **WHEN** a session is opened on a path served by a remote provider kind
- **THEN** the session applies the network stall threshold

#### Scenario: Ordinary local path gets the local budget
- **WHEN** a session is opened on a path covered by no network Location and served by the local provider
- **THEN** the session applies the local stall threshold

#### Scenario: Classification with no cached locations falls back to local
- **WHEN** a session is opened before any drive snapshot has been cached
- **THEN** classification yields the local budget rather than failing or probing

## REMOVED Requirements

### Requirement: First-batch timeout fails closed
**Reason**: The 200 ms first-batch deadline failed every listing whose provider
had not produced an entry in time. OS-mounted network shares routinely exceed it
on first open, so healthy shares were reported as `listing timed out before
enumeration finished` with zero rows and no retry. It also failed slow but empty
directories, which have no first batch to land by construction.

**Migration**: Slowness is now reported through the slow and stalled phases and
the caller may cancel explicitly. Callers that treated a listing timeout as
"stop waiting" SHALL instead observe the stalled phase and offer cancellation;
callers that treated it as an error SHALL now only see a listing error when the
provider itself fails.

### Requirement: Hard abort keeps partial rows
**Reason**: The 30 s hard deadline aborted in-flight enumerations and marked them
failed, silently truncating large but healthy listings over slow links. It also
never achieved its stated purpose of freeing a wedged worker: the pump thread
blocks inside the provider's stream, and the batch loop exiting only drops the
receiver, which a wedged provider observes at its next send and therefore never
reaches.

**Migration**: Directory enumeration no longer self-aborts on elapsed time.
Cancellation is explicit — either the caller cancels, or dropping the session
raises the cancel flag as before. The find engine retains its own separate
no-progress deadline, which is unchanged by this removal.
