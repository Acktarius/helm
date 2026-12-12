# 0193. Elevated retry uses a one-shot, digest-bound helper

- **Status**: Accepted
- **Date**: 2026-12-12
- **Area**: helm-platform / helm-ops / packaging
- **Related**: [Archived change](../../openspec/changes/archive/2026-12-12-elevated-operation-retry/proposal.md)

## Context

A protected folder can stop an otherwise valid local job. Users need to
review the failed steps and approve them without giving the panes, archive
parsers or queue service administrator rights. Trust the OS consent boundary
and the installed helper. Assume other users can race shared folders, a
same-user process can edit user data, and filenames can mislead a reader.
An already compromised kernel, administrator or Helm process is outside
this boundary.

## Decision

1. Only retry failed local steps. A typed access denial, known operation and
   stage, original conflict answer and proof of no partial effect must survive
   in the journal. After a proven move copy, retry only source removal.
   Missing evidence disables the offer. Scans, trash, archives, network
   shares, devices and streams stay outside this path.
2. Run a linked job. Keep a parked origin waiting until success, or issue a
   fresh decision generation on failure. Preserve a finished origin's counts.
   Compute eligibility on bounded failure queries and keep listing work unchanged.
3. Show exact actions in windows of 128, escaping controls and bidi overrides.
   Hash one canonical record with BLAKE3 for dry run and `--expect-digest`.
   Include origin ID, requester and ordered action kinds, absolute paths,
   attribute values, conflict choices and full source, destination parent
   and overwrite fingerprints (volume, file ID, kind, size, modification time
   and link count). Exclude all launch fields. Apply rebuilds the record,
   compares the review digest before any prompt and stops on mismatch.
   Embed that record unchanged without taking new fingerprints. Add version,
   elevated job ID, creation time, fresh 128-bit nonce and 120-second deadline.
   The helper checks a separate BLAKE3 digest of those exact channel bytes,
   including the embedded record. Split at 4,096
   actions or 1 MiB. Each part requires its own consent.
4. Launch the adjacent helper once through Windows UAC (runas) or Linux
   pkexec (auth_admin without retention). Require administrator protection
   of its file and ancestors. Only debug builds with dev-elevation may relax
   the location check. Restrict Windows DLL search to System32. Ignore
   working directory and environment input except the pkexec caller UID.
5. Pass the launch digest as an argument and the manifest through inherited
   standard streams or one local first-instance pipe with a random name.
   Check the server PID and SID on Windows. Reject stale, reused, malformed
   or mismatched requests. Never load instructions from a journal or file
   in the helper. Bound replies to 4 KiB, coalesce progress and check
   pause, cancel and disconnect between steps and copy chunks. Require a
   live go-ahead after consent so cancelling during the prompt is effective.
6. Resolve each component from the volume root without following links,
   mount redirects or reparse points. Verify opened identities, type,
   size, time and link count before use. Confine mutations to verified
   handles. Allow only mkdir, regular-file copy, rename, single file or
   empty directory removal and attribute edits. Refuse multiply linked
   regular files for replacement or attribute edits. Stage and flush
   copies in the target directory. Publish without replacement unless the
   user chose overwrite and the exact reviewed destination is protected
   against substitution. Refuse if the OS cannot uphold that condition.
   New Linux entries take the parent's owner and group. Windows inherits
   the parent ACL and uses the elevated token's default owner.
7. Record request, consent, times and individual results in queue history.
   Keep the audit separate from helper input. It is user-editable. Never
   relaunch after interruption. Preserve received outcomes and mark the
   rest unknown. Report any known leftover staging path. Elevated changes
   block undo.
8. Default safety.offer_elevated_retry to true. Disable the command with
   the offer. Already elevated and noninteractive sessions cannot retry.
   Defer macOS pending a supported signed consent mechanism.

## Alternatives considered

Running all of Helm elevated or keeping a privileged service expands the
trusted code and the lifetime of privileges. A user-readable secret cannot
authenticate Helm against another process with the same rights. A digest
fixed by process creation binds the bytes in transit. It does not authenticate
the caller or replace the user's review.

## Consequences

The helper needs separate installation, signing and real consent tests.
Portable installations cannot rely on a protected sibling. Administrator
approval can still end in access denied. Helm never takes ownership of an
existing file or changes its ACL to force success.

## References

- [Platform boundary](../ARCHITECTURE.md)
- [Recycle Bin consent](0160-let-windows-request-consent-for-recycling.md)
- [Linux rename flags](https://man7.org/linux/man-pages/man2/rename.2.html)
- [Windows rename information](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-file_rename_info)
