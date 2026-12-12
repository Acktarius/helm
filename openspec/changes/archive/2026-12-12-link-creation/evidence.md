
# Link creation verification

On Windows NTFS the Forge product loop used a temporary tree and a durable
queue. It created a junction, a hard link and a relative symbolic link,
checked node identity and relative text, then ran a separate CLI Undo for
each. The link disappeared each time and the original file retained its
contents. Windows allowed symbolic links. The Windows privilege refusal branch
and macOS were not exercised.

## SFTP argument order

Under Ubuntu 22.04 on WSL, the OpenSSH 8.9p1 SFTP server (Ubuntu package
`1:8.9p1-3ubuntu0.18`) ran over standard input and output in a temporary
directory. The test negotiated SFTP v3 and sent both SSH_FXP_SYMLINK
orders against an existing file. Sending `alias`, then `../shared/data`,
returned status 4 and created no alias. Sending `../shared/data`, then
`alias`, returned status 0. Both SSH_FXP_READLINK and the filesystem
returned exactly `../shared/data`. Reading the alias returned the original
bytes. Helm now advertises symbolic links and uses target-first order for
OpenSSH banners. The test exercised the real subsystem directly, without
a network listener or SSH authentication.

## Decision record draft

Keep capability flags independent, require the same provider instance and
publish junctions from a journal-tagged sibling with a no-replace rename.
The queue owns collisions and cancellation. An immediate call would bypass
those guarantees. Overwrite support would need a separate backup contract.
Undo checks the recorded node identity and stored target or hard-link count
and removes only that entry. A filename alone cannot identify a replacement.

## Checks and review

The embedded SFTP server did not announce the hard-link extension. Its
capabilities excluded hard links. The draft-order fixture returned exactly
`../shared/data` over SSH_FXP_READLINK after the symbolic-link request.
The shared write conformance tests
passed for the local provider, FakeVfs and unsupported providers. The
desktop production build and 84 dialog, history and queue tests passed.
The 85 context-menu tests and contrast gate passed. The Windows CLI loop
also preserved an occupied name under fail and rename, removed only the
renamed hard link on Undo and rejected a junction inside its own target. No Tauri webview or macOS run is claimed.

Grok identified a staging-name mismatch and junction target rewriting.
The provider now uses the journal tag, stages a sibling, refuses linked
ancestors and checks the target directory identity against the destination
ancestors. A second review also prompted independent CLI result reporting,
explicit link history and retry support, and distinct target and destination
labels. Unix Undo now moves the entry into a private directory and checks
the moved node before unlinking it.

The queue tests covered an occupant arriving after scan, rejecting an
overwrite offer, cancelling a parked job, mixed volumes and kinds, a typed
privilege refusal, retry selection, and a provider with no guard. Reopening
a paused two-link Undo resumed at the second link. A last hard-link name
remained readable after Undo refused it.

A recovered link job uses the last journaled destination, including a
renamed sibling. If the destination exists without a completed guard,
Helm reports the path for inspection. It cannot safely assume ownership of
that entry, undo it or publish another suffix.

The [Total Commander FAQ](https://www.ghisler.com/efaqfile.htm) describes
Ctrl+Shift+F5 as shortcut creation. Helm uses it for filesystem links. The
architecture guide therefore records the difference in its deviations table.

## Final Windows verification

Grok 4.7 with high reasoning and fast mode disabled approved the implementation
after rechecking mapped drives, empty junction stages, interrupted Unix Undo
and the renamed destination in journal replay. The subsequent workspace
checks led to a core entry point for local link options, a CLI layering fix,
removal of a platform path reference in the runner, and TUI test updates.

All 25 link contract tests passed, including the shortcut-driven TUI dialog,
alternate-name replay and recovery of both empty and published junction stages.
The checked-in Forge CLI loop passed. Workspace Clippy with warnings denied,
formatting and strict OpenSpec validation passed.

The non-soak workspace and CLI runs initially reported seven failures.
The scoped rerun passed the three corrected architecture and history checks
and two transient navigation tests. Two tests failed again, including when
run alone on a source export of the unmodified base commit `019e2ac2`:

- `failure_above_interrupted_cursor_retains_its_actual_identity` observed
  Paused instead of AwaitingDecision in an interrupted copy.
- `file_color_settings_preview_dims_an_ignored_file_like_the_pane` timed
  out waiting for Git markers in the TUI.

Neither baseline failure was changed or suppressed. The full suite remains
red on the pre-merge branch.

## Linux verification

Ubuntu 22.04 on WSL 2 used its native filesystem with four CPUs, 5,930 MiB
of RAM and 1,024 MiB of swap. A temporary tree and a durable CLI queue
exercised absolute and relative symbolic links and a hard link. The stored
paths matched the absolute source and `../source/sample`. The hard link
had the same device and inode as the source, with two names. Each separate
`helm-cli undo` removed only its link and left the source bytes intact.

The fail policy returned `AlreadyExists`. Rename created `sample (2)` and
Undo removed that name while preserving the occupant. The check returned
`junction.status = unavailable` and an attempted junction failed.

All three CLI link tests passed. Local and SFTP write conformance, Linux
Undo replay after detaching a link, and the provider tests for stored
relative text and extension negotiation passed. The focused Windows run
also passed all 18 selected CLI and provider tests. Grok 4.7 approved
the SFTP change after the OpenSSH experiment.

A broader Linux build could not compile the core integration binary.
`managed_unified_root` and `recorded_drag_export` reference `dunce`,
a Windows-only dependency in that crate. These files and the dependency
declaration were unchanged from the base.

The full Linux provider run passed 235 unit tests and 320 integration
tests, with two ignored. The sole failure,
`scoped_recovery_permission_error_is_typed_and_preserves_everything`,
also failed in isolation at the same assertion on an unmodified export
of `019e2ac2`. Both core link unit tests passed.
