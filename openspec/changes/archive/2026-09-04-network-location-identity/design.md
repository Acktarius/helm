## Context

`network-listing-budgets` made OS-mounted SMB shares list. This change makes them
readable and closes the last synchronous pre-listing network probe. The presentation
problems share one root cause:
**a GVfs mount directory name is a protocol artefact, and Helm treats it as a human
name.**

`gvfs_smb_share_entries` (`crates/helm-platform/src/drives.rs:433`) sets
`label: name.to_owned()` where `name` is the directory name Cinnamon created —
`smb-share:server=atheneum.local.,share=storage`. That single string reaches the
pane header, the Locations overlay, and the tab strip, because every one of them
reads `Location::label`, which is copied straight from `DriveEntry::label`.

The breadcrumb problem is separate and structural: `breadcrumbs`
(`crates/helm-core/src/workspace/chrome.rs:81`) emits one crumb per path segment
starting at `/`. That is correct for a local path and actively unhelpful for a
mount that lives at `/run/user/1000/gvfs/<name>`.

Two constraints shape everything below:

1. **Location identity is derived from the root path, not the label**
   (`location_id` in `crates/helm-core/src/locations.rs`). Relabelling therefore
   cannot split or renumber a Location — which is what makes the label safe to
   change at the platform layer rather than patching each consumer.
2. **The cached Location registry is already the workspace's answer to "what kind
   of thing is this path"**. `provider_identity` uses it for the pane header, and
   `network-listing-budgets` added `classify_listing_budget` using the same
   longest-prefix match via the shared `longest_prefix_location` helper. Breadcrumb
   rooting is the third consumer of that same question and must use the same
   helper, or the header, the budget, and the trail can disagree.
3. **Provider calls cannot be forcibly cancelled.** Wrapping `metadata()` in a
   timeout would return control to the caller but leave one blocked thread behind
   per attempt. The existing `ListingSession` already contains this limitation,
   exposes it honestly as Stalled, and lets the user cancel the session.

## Goals / Non-Goals

**Goals:**

- A mounted share reads as `storage on atheneum` everywhere it is named.
- A breadcrumb trail starts where the user's mental model starts: the share.
- The Locations overlay lists only places worth opening, once each.
- A failed auto-reconnect is a dismissible sentence, not a permanent diagnostic.
- Navigating into a dead network share never blocks before listing state exists.

**Non-Goals:**

- Listing thresholds, cancel semantics, and the working indicator — all owned by
  `network-listing-budgets`.
- Restored-tab startup budget hydration, which deserves a separate startup-latency
  change.
- Mounting shares. Discovery still hints; the OS still mounts.
- Renaming Locations by hand, or persisting user-chosen labels. The label is
  derived, not configurable.
- SFTP connection labels, which already carry human identity.

## Decisions

### D1 — Parse the label at the platform layer, not at each consumer

`gvfs_smb_share_entries` produces the human label; everything downstream inherits
it unchanged.

*Why here.* Three surfaces read this string today and a fourth (the tab strip)
joins them in this change. Formatting at each one guarantees they drift, and it
puts GVfs mount-name knowledge in the desktop frontend, which has no business
knowing what `smb-share:` means. The platform layer already owns "what does this
mount look like to a person" — it is the layer that read `/proc/mounts` to find it.

*Safety.* `location_id` derives from the normalized root, so relabelling cannot
change a Location's identity, split one in two, or orphan a persisted reference.
That is what makes a one-line change at the source safe rather than sweeping.

*Failure mode.* An unparseable name falls back to the raw directory name. A missing
drive is a worse bug than an ugly label, and this parser will meet mount names from
GVfs versions nobody here has seen.

*Alternative considered.* A presentation helper in `helm-core` that every consumer
calls. Rejected: it is the same drift risk one layer up, and it leaves
`DriveEntry::label` holding a value no one should display.

### D2 — Root breadcrumbs at the covering Location, reusing the existing match

`breadcrumbs` gains access to the cached Location registry and first chooses the
longest-prefix Location of any kind. When that winner is Network or Remote, the
trail starts at its label; when it is System or Local, the trail keeps the current
filesystem root. Paths with no covering Location also keep the filesystem root.

*Why reuse.* `provider_identity` already answers "which Location covers this path"
for the pane header, and `network-listing-budgets` extracted
`longest_prefix_location` so `classify_listing_budget` could ask the same question
without a second implementation. This is the third caller. A separate
implementation would let the header say "storage on atheneum" while the trail
starts somewhere else — a disagreement that would be baffling to debug.

*What does not change.* Crumb **targets** stay full cumulative logical paths.
Rooting is display-only, so navigation is untouched and no existing breadcrumb test
that asserts a target needs revisiting.

*Consequence.* `pane_chrome` already fetches `cached_drive_locations()` for
`provider_identity`, so this adds no new I/O and no new lock hold — the data is in
hand at the point breadcrumbs are built.

*Risk accepted.* `PaneChromeSnapshot.breadcrumbs` no longer always starts at `/`.
Consumers that assumed that need updating; all are in-repo and the frontend
renders the trail generically.

### D3 — Extend the existing filter rather than adding a new exclusion list

`fuse.portal`, `fuse.squashfuse` and `fuse.dwarfs` join `is_linux_pseudo_fs`.

*Why not a separate list.* There is already one predicate answering "should this
mount be offered as a drive". A second one beside it means two places to look and
two places to forget. The existing name is slightly narrow for the widened
meaning — worth renaming as part of the change if it reads wrong.

*Note.* `is_linux_gvfs_fuse` deliberately stays separate: it identifies the GVfs
*root*, whose children are the real shares. That is a different question and must
not be folded in.

### D4 — Dedupe correlated discovery in the overlay, not in core

`correlate_smb_network_location` already returns the matching Location id. The
locations menu drops a discovered candidate whose `location_id` names a Location
already in its list.

*Why the overlay.* Core's job is to report what it found and what it correlates to;
that is honest and useful to any consumer. Which of two correlated entries a
*menu* shows is a presentation decision, and the menu is where both lists are
already merged (`composeLocationStrip`).

*Alternative considered.* Filtering in `discover`. Rejected: it would make the
discovery result depend on the Location registry's freshness, so a stale registry
would silently hide a real service.

### D5 — Auto-reconnect failure becomes product copy plus a dismissal

The message stops being `format!("auto-reconnect failed nickname={nickname}: {reason}")`.
Its status-bar presentation gains **Open Connections** and **Dismiss** actions.

*Why it matters more than it looks.* This is the one message in the change with no
functional bug behind it — and it is the one a user sees on every launch after a
single failed reconnect, in red, with no way to clear it. A missing credential
after a fresh install is a normal state, not a fault, and reporting it as an error
teaches users to ignore the status bar.

*Scope discipline.* The action opens the existing Connections overlay; it does not
retry by itself. Re-prompting, retry policy, or a connection-health surface are
separate product decisions. Dismissal affects only this launch's status-bar notice;
Settings -> General retains the full diagnostic.

### D6 — Network opens skip metadata preflight instead of timing it out

`open_session` already classifies each logical target through the local/network
listing-budget classifier. It keeps the synchronous `provider.metadata()` preflight
for local targets and skips it for Network and Remote targets. Those targets enter
`ListingSession` immediately; its background `provider.list()` supplies success,
provider failure, or the existing Slow/Stalled states.

*Why this boundary.* The metadata call exists to make a failed local navigation leave
the current tab untouched. That is useful for fast local storage, but impossible to
guarantee on a provider call that may never return without freezing the command.
Network responsiveness wins: a bad network target may replace the tab with a failed
listing, and the existing history command remains the way back.

*Alternative considered.* Run metadata on a new thread and wait for a deadline.
Rejected because Rust cannot stop the provider call after the deadline; every retry
against a dead mount would leak another blocked thread. Moving metadata into the
listing worker is also redundant because `provider.list()` already rejects missing
and non-directory targets.

## Risks / Trade-offs

- **The parser meets a mount name it does not expect** → falls back to the raw
  name, which is today's behaviour. The change can only improve or tie, never drop
  a drive.
- **Breadcrumb rooting hides real path structure** → the full logical path stays in
  `PaneChromeSnapshot.path` and every crumb target, so nothing that needs the true
  path loses it. Users who want the raw path have it in the tooltip and the address.
- **A Location appears mid-session and re-roots an open tab's trail** → the trail
  is derived per `pane_chrome` call, so it simply becomes more useful. Targets are
  unchanged, so nothing the user could click changes meaning.
- **Widening the mount filter hides something a user wanted** → the three types
  named are application plumbing, not storage. If a real case emerges, the fix is
  to narrow the predicate, and the fallback (a mount that is not offered) is
  recoverable by typing the path.
- **Deduping discovery hides a genuinely distinct share** → only when correlation
  is wrong. Correlation is best-effort by design, so the dedupe must key on the
  `location_id` core actually returned, never on a fresh string comparison in the
  overlay.
- **Network and local failed navigation differ** → the split is deliberate and
  classified by the same cached fact already used for listing budgets. Local keeps
  fail-before-replace; network gets a responsive failed or stalled pane with history
  available.

## Migration Plan

No data migration and no persisted-format change. Location ids are unaffected by
relabelling (D1), so saved sessions, hotlist entries and tab restore keep working
against the same ids. The schema snapshot changes for documentation only.

Rollback is a straight revert; nothing outside the repo consumes these surfaces.

## Open Questions

None. The label format is `<share> on <server>`, breadcrumb rooting is limited to
Network and Remote Locations, and tab-title relabelling is out of scope.
