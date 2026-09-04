## 1. Human labels for mounted shares

- [x] 1.1 Parse the GVfs SMB mount name's own `server=` / `share=` fields into a human label in `gvfs_smb_share_entries` (`crates/helm-platform/src/drives.rs`), stripping a trailing mDNS dot from the host, and prove an unparseable name still enumerates with the raw name as its label rather than being dropped
- [x] 1.2 Prove the entry's `root` and the resulting `Location`'s id are unchanged by relabelling, so saved sessions, hotlist entries and tab restore keep resolving — identity derives from the normalized root, not the label
- [x] 1.3 Prove the human label reaches the pane header and the Locations overlay through the existing `DriveEntry::label` -> `Location::label` path, with no formatting added at either consumer

## 2. Breadcrumbs rooted at the share

- [x] 2.1 Root `breadcrumbs` (`crates/helm-core/src/workspace/chrome.rs`) at the longest-prefix cached `Location`, using its label as the first crumb, **reusing `longest_prefix_location`** rather than writing a second prefix match — the pane header, the listing budget and the trail must never disagree about which Location covers a path
- [x] 2.2 Prove every crumb's target is still the full cumulative logical path, so rooting is display-only and no navigation changes; and that a path under no Location still starts at the filesystem root
- [x] 2.3 Prove the deepest Location wins when two nest, and that classification adds no filesystem probing — `pane_chrome` already holds `cached_drive_locations()` for `provider_identity`, so this must add no new I/O
- [x] 2.4 Update the `PaneChromeSnapshot.breadcrumbs` doc comment and refresh the schema snapshot; trace the in-repo consumers (`helm-tui`, `helm-cli`, desktop frontend) for any that assumed the first crumb is always `/`

## 3. Non-blocking network preflight

- [x] 3.1 Refactor `open_session` / `open_resolved_session` so the existing budget classification decides whether metadata preflight is required: Local keeps the synchronous directory check; Network and Remote open the background `ListingSession` without calling `provider.metadata()` first
- [x] 3.2 Prove with a blocking fake provider that network navigation returns after starting the listing, reaches the existing stalled state under the injected clock, and remains cancellable; assert the blocking metadata method was never entered
- [x] 3.3 Preserve the local contract with regressions for nonexistent and non-directory targets: return a typed error and leave path, listing, cursor, selection, and history untouched
- [x] 3.4 Prove a network missing/non-directory/provider failure becomes a failed listing rather than false success, and document the deliberate local/network navigation difference in the workspace-session spec

## 4. Locations overlay noise

- [x] 4.1 Exclude `fuse.portal`, `fuse.squashfuse`, `fuse.dwarfs`, and AppImage-generated `fuse.<bundle>.AppImage` filesystem types from drive enumeration by extending the existing `is_linux_pseudo_fs` predicate (`drives.rs`), renaming it if the widened meaning no longer reads right, and prove a fixture containing portal and AppImage mounts alongside a real ext4 mount yields only the ext4 root
- [x] 4.2 Confirm `is_linux_gvfs_fuse` stays a separate predicate — it identifies the GVfs *root* whose children are the real shares, which is a different question and must not be folded into the exclusion
- [x] 4.3 Drop a discovered SMB candidate from the locations menu when its `location_id` names a Location already in the list (`apps/helm-desktop/frontend/src/overlays/locations.ts`), keying on the id core returned rather than a fresh string comparison, and prove an uncorrelated service is still offered

## 5. Auto-reconnect reporting

- [ ] 5.1 Replace the `auto-reconnect failed nickname={nickname}: {reason}` diagnostic (`crates/helm-core/src/workspace/session_persist.rs`) with product language naming the connection and the reason, and prove no `nickname=` or equivalent field syntax reaches the surface
- [ ] 5.2 Report a missing credential as a connection needing credentials rather than as a failure — it is the normal state after a fresh install or a cleared keychain
- [ ] 5.3 Render a compact desktop status-bar notice with **Open Connections** and **Dismiss**; opening uses the existing Connections overlay route, dismissal lasts for the current launch, and Settings -> General retains the full diagnostic
- [ ] 5.4 Prove both actions are keyboard reachable, dismissal does not reappear during the launch, and opening Connections does not trigger an automatic retry

## 6. Product loop

- [ ] 6.1 Author the executable product-loop steps in `e2e.json`: open a mounted network share and assert the pane header and breadcrumb trail use the human share name, correlated discovery is not duplicated, the reconnect notice actions work, and a blocking network metadata fake cannot freeze navigation; no `smb-share:` or `server=` may appear in visible pane chrome
- [ ] 6.2 Product-loop acceptance — run the loop end to end against the real app and record a green `forge e2e run`
