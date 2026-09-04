## Why

A mounted SMB share is browsable but unreadable. Cinnamon mounts `smb://host/share`
as a GVfs directory literally named `smb-share:server=atheneum.local.,share=storage`,
and `gvfs_smb_share_entries` takes that name verbatim as the human label
(`crates/helm-platform/src/drives.rs:435`). That one string then becomes the pane
header, the Locations overlay title, and the tab title — wrapping onto two lines
and pushing the rest of the pane chrome out of view.

The breadcrumb is worse: `breadcrumbs` builds one crumb per path segment starting
at `/` (`crates/helm-core/src/workspace/chrome.rs:81`), so a share reads
`/ run / user / 1000 / gvfs / smb-share:server=atl…` — four segments of GVfs
plumbing before anything meaningful, then a clipped identifier. A user cannot tell
where they are.

Around it, the Locations overlay carries avoidable noise: portal and AppImage FUSE
mounts appear as browsable drives because `is_linux_pseudo_fs`
(`drives.rs:369`) filters kernel pseudo-filesystems but not `fuse.portal` or
`fuse.squashfuse`; an already-mounted share is listed twice, once under NETWORK and
again under DISCOVERED, even though `correlate_smb_network_location`
(`crates/helm-core/src/locations.rs:411`) has already matched them; and a failed
auto-reconnect leaves a permanent developer-shaped line in the status bar
(`format!("auto-reconnect failed nickname={nickname}: {reason}")`,
`crates/helm-core/src/workspace/session_persist.rs:68`) with no way to dismiss or
act on it.

The companion change `network-listing-budgets` made network shares *list*. This one
makes them *readable*. It also closes F104: `open_resolved_session` synchronously
calls `provider.metadata()` before the background listing exists, so a wedged
network mount can still freeze navigation without ever showing the working,
stalled, or cancel states that change added.

## What Changes

- Network Locations get a human label parsed from the GVfs mount name — `server=`
  and `share=` are already in the string — instead of the raw directory name.
- **BREAKING (internal):** `PaneChromeSnapshot.breadcrumbs` may start at a Location
  root rather than always at `/`. Consumers that assumed the first crumb is always
  `/` need updating; the cumulative navigation targets are unchanged.
- Breadcrumbs for a path under a Location root start at that Location, with its
  human label as the first crumb, hiding the mount plumbing above it. This applies
  only to Network and Remote Locations; ordinary local paths still start at `/`.
- Portal (`fuse.portal`) and AppImage (`fuse.squashfuse`, `fuse.dwarfs`) mounts
  stop being offered as browsable drives.
- A discovered SMB service that correlates with an already-mounted network Location
  is presented once, not twice.
- Auto-reconnect failure is reported in product language with Open Connections and
  Dismiss actions, rather than as a permanent `nickname=` diagnostic.
- Network-backed navigation no longer performs a blocking metadata preflight.
  It opens the existing background listing immediately, where a dead provider is
  visible and cancellable. Local navigation keeps its current preflight contract.

## Capabilities

### New Capabilities
<!-- none: this change re-cuts existing presentation rather than introducing a new capability -->

### Modified Capabilities
- `platform-drives`: GVfs SMB share entries carry a parsed human label, and portal
  / AppImage FUSE mounts are excluded from enumeration.
- `locations`: a network Location's label is its human name; a discovered service
  that correlates with an existing Location is not offered as a separate candidate.
- `file-panel`: breadcrumbs for a path under a Location root begin at that Location
  rather than at the filesystem root.
- `frontend-api`: `PaneChromeSnapshot.breadcrumbs` is documented as Location-rooted
  where one applies, not always filesystem-rooted.
- `desktop-connections`: auto-reconnect failure is product-language and dismissible.
- `workspace-session`: network-backed navigation opens without a synchronous metadata
  preflight while local failed navigation remains non-destructive.

## Impact

**Code**

- `crates/helm-platform/src/drives.rs` — `gvfs_smb_share_entries` label parsing,
  `is_linux_pseudo_fs` exclusions
- `crates/helm-core/src/workspace/chrome.rs` — `breadcrumbs` becomes Location-aware
- `crates/helm-core/src/workspace/mod.rs` — network opens bypass blocking metadata
  preflight and enter the background listing lifecycle immediately
- `crates/helm-core/src/locations.rs` — discovered/Location correlation surfaced so
  the overlay can dedupe
- `crates/helm-core/src/workspace/session_persist.rs` — auto-reconnect failure copy
- `crates/helm-api/src/lib.rs` — breadcrumb doc comment; schema snapshot
- `apps/helm-desktop/frontend/src/overlays/locations.ts` — dedupe correlated
  discovered rows
- `apps/helm-desktop/frontend/src/overlays/diagnostics.*` — status-bar copy and
  dismissal
- `apps/helm-desktop/frontend/src/main.tsx` — reconnect notice actions

**Contracts**

The public API schema snapshot changes (breadcrumb documentation only; no field
shape changes). Every consumer is in-repo: `helm-tui`, `helm-cli`, and the desktop
frontend.

**Not affected**

Listing thresholds, cancel semantics, and the working indicator — all owned by
`network-listing-budgets`. Restored-tab startup budget hydration is also deferred.

## Decision record

This change is recorded as ADR-0094
(`docs/adr/0094-network-opens-skip-metadata-preflight.md`).
