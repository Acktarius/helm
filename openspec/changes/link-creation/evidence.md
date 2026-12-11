
# Link creation verification

On Windows NTFS the Forge product loop used a temporary tree and a durable
queue. It created a junction, a hard link and a relative symbolic link,
checked node identity and relative text, then ran a separate CLI Undo for
each. The link disappeared each time and the original file retained its
contents. Windows allowed symbolic links. The privilege refusal branch,
Linux and macOS have no native evidence from this run.

This host has the OpenSSH client only. No real OpenSSH server was available
for the argument-order experiment. Remote symbolic links remain disabled.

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
That protocol test leaves the public capability disabled. The shared write conformance tests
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
the moved node before unlinking it. Native Linux verification remains open.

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
