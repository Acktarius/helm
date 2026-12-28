# 0222. SFTP sends ahead and keeps what is not confirmed yet

- **Status**: Accepted; amends ADR-0036
- **Date**: 2026-12-28
- **Area**: helm-vfs
- **Related**: ADR-0036, ADR-0034

## Context

Helm waited for the server's answer after every 64 KB, for downloads and
uploads alike. The speed of a transfer therefore depended on the distance to
the server more than on the link. The wait was there so that a dropped
connection could resume at a known offset (ADR-0036).

`russh` 0.60 also had published security advisories, and the newer
`russh-sftp` can keep several requests under way.

## Decision

1. **Several requests are under way at once**: 4 reads or 16 writes for each
   file, and small packets leave at once (`TCP_NODELAY`).
2. **The write offset counts confirmed bytes only.** Helm keeps a copy of
   everything sent after it, up to 8 MiB for each file. After a dropped connection
   it reopens the staging file at the confirmed offset and sends that copy again.
3. **Nothing is published or read back for checking** before the server has
   confirmed every byte.
4. **A slow link gets fewer requests.** Every answer must arrive within the
   library's 10 seconds. If a session has to be replaced while its link is still
   up, the next one uses 1 read and 4 writes.
5. **Server certificates are refused**, as before: Helm only checks plain host
   keys against `known_hosts`.

## Alternatives considered

- **Larger chunks, one at a time.** Helps, but still waits a full round trip for
  every chunk.
- **Several connections for each file.** Faster on a very quick network, but many
  servers limit connections, and resuming gets much harder.
- **Resume from the last sent byte.** The server may never have received it, which
  would leave a hole in the file.

## Consequences

- Each upload holds up to 8 MiB more memory.
- After a drop, up to 8 MiB may be sent twice.
- An upload error such as a full disk may be reported a few chunks later than
  the chunk that caused it. The file is still never published.
- A server that vanishes without closing the link also counts as slow, until the
  next connect.
