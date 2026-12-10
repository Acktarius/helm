## Context

See `proposal.md` — Why. Relevant current state, checked in the code on 2026-12-03:

- `helm-vfs` depends on `zip` 8, `tar` 0.4, `flate2` 1, `sevenz-rust` 0.6.1 and optional
  `unrar` 0.5.8. `zip` 8.6 is built with default features, so `aes` 0.9, `pbkdf2`, `hmac`,
  `sha1`, `zeroize`, `bzip2` (pure-Rust `libbz2-rs-sys`), `lzma-rust2` and `zstd`
  (`zstd-sys`, C) are **already compiled into every build**. `sevenz-rust` is built
  without its AES feature.
- `TarArchiveProvider` reads the whole archive file, gunzips it, and parses every member
  including its data into a `Vec<TarMember>` on **every** `list`, `metadata` and `read`.
  `ZipArchiveProvider` and `SevenZArchiveProvider` also load the whole archive file into
  memory per call. The zip/7z behaviour is pre-existing; this change fixes only the tar
  path (see Non-Goals).
- `VfsProvider` has no seek or ranged read. `archive::inspect` (Find in archives) already
  handles this: it opens a `std::fs::File` through `to_os_path` when the parent is local,
  and otherwise buffers up to `max_buffered_archive_bytes` (128 MiB).
- Encrypted zip/7z members map to `VfsError::Unsupported`. Listing zip never needs a
  password (`ignore_encryption_flag`).
- The precedent for "core refuses with a typed error, frontend asks, then re-dispatches"
  is `ApiErrorKind::HostKeyUntrusted`. The precedent for a password over the
  headless protocol is `connections.attempt.begin {"password":…}` on the workspace stdin.
  `conflict-policy` requires that a parked job be resolved by a command, not a callback.
- The archived `archive-unpack-and-7z-pack` change added `JobRequest::Unpack`/`TestArchive`,
  `.7z` pack, the `helm-cli unpack` and `archive-test` one-shots, and `.7z` packing
  through `helm-cli workspace` with `exec file.pack`. The standalone `helm-cli pack`
  command in the encryption spec has no existing CLI entry point.

## Goals / Non-Goals

**Goals:**
- Browse `.tar.xz`, `.tar.zst`, `.tar.bz2` and `.iso` with memory that does not grow with
  archive size, and with cancellable, visible first-open cost (P1).
- Pack the three compressed tar formats with the existing staging, cancellation and
  conflict guarantees.
- Read encrypted zip (ZipCrypto, AES) and 7z (AES, including encrypted headers). Create
  AES-256 zip, and AES-256 7z when the crate supports it.
- One password flow for every entry point (enter, F3, quick view, copy out, unpack, test,
  pack), drivable headless (P2), with no secret ever persisted or logged.
- Every new parser fuzzed and every failure typed (P4). Platform parts (the OS file
  source, the password store) sit behind ports that tests replace with fakes.

**Non-Goals:**
- Persisting archive passwords in the OS keychain (`credentials-keychain`). Archives are
  identified by path, size and modified time, which is weak identity for a long-lived
  secret. A "Save in keychain" option needs its own identity and consent design and is
  deferred.
- Creating ZipCrypto archives. It is broken cryptography; Helm reads it only.
- Encrypted RAR (stays a typed refusal; `unrar` remains opt-in per ADR-0031), PKWARE
  "strong encryption" zip, and per-member different passwords inside one zip.
- UDF (common on Windows install media and Blu-ray), Rock Ridge names/permissions,
  El Torito boot images, multi-session discs, and `.img`/`.bin`/`.cue`/`.nrg`/`.dmg`/
  `.vhd(x)`. Creating ISO images.
- Standalone `.xz`/`.zst`/`.bz2`/`.gz` single-file decompression as a "folder" (no member
  names). Deferred; Unpack can cover it later.
- Mutating `.tar.xz`/`.tar.zst`/`.tar.bz2` in place (read-only, like 7z). `file.pack`
  writes fresh archives.
- Compression-level choices in the pack dialog (library defaults; recorded in the ADR).
- Fixing the pre-existing whole-file loads in the zip and 7z providers, and the
  in-memory build in `pack.rs` for zip. These are noted as DEFERRED with their own P1
  follow-up. The tar pack path becomes streaming because the new encoders share it.
- Find in archives prompting for passwords. Find keeps counting encrypted archives as
  skipped, and it does not use unlocked passwords. This avoids surprising content search
  behind a prompt the user answered for a different purpose.
- A persistent on-disk tar index cache.

## Decisions

1. **Compressed tar reads use a member index built by one streaming pass.**
   - On the first `list`/`metadata`/`read` of a tar-family mount, the provider decodes
     the stream once through the parent's `read`. It parses headers (ustar, GNU long
     names, PAX path/size/mtime) and records each member's path, type, size, mtime and
     **decompressed data offset**. Member data is decoded and discarded, never stored.
     The index lives with the mount. Each later `list` checks the archive file's
     size and mtime with one parent `metadata` call and rebuilds the index on a mismatch.
   - Caps: at most 1,000,000 members and 256 MiB of index memory (names plus fixed
     record). When a cap is hit, the build fails with typed `ArchiveIndexLimit { limit }`.
     The provider does not show a partial listing, because later members could belong to
     any directory and a partial tree would lie. Unpack and Test archive do not need the
     index (they make one sequential pass), so they still work on such archives.
   - The decode pass reads 64 KiB chunks and checks cancellation between chunks. The
     build is shared: every waiter (a listing worker, a viewer, a job) holds a lease.
     When the last lease drops (listing cancelled, tab navigated away), the build stops
     at the next chunk boundary and leaves no partial index. Progress (compressed bytes
     consumed out of the archive size, members found) is published as
     `ArchiveIndexStatus`.
   - XZ index and member decoders check a 128 MiB memory budget before allocating
     each block's decoder, including across concatenated streams. If an index
     worker unwinds, all joined callers receive a typed I/O error and the next
     request can retry.
   - *Rationale:* tar has no central directory. A header-only pass is the least work
     that gives a correct tree, and it keeps memory proportional to member count rather
     than archive size.
   - *Alternative rejected:* decompressing the inner tar to a temp file on open (what
     some tools do). It writes up to the full uncompressed size to disk without asking,
     and it fails on full or quota-limited disks. It stays a possible later opt-in.
   - *Alternative rejected:* format seek tables (xz block index, zstd seekable frames).
     Only some archives have them (multi-threaded xz yes, default zstd no), so they are a
     later optimisation, not the contract.

2. **Member reads decode forward, with a shared forward cursor per mount.**
   - A read of member *m* reuses the mount's cursor if the cursor is at or before *m*'s
     offset. Otherwise it restarts the decoder at the stream start, then skips forward.
     Cost is O(offset of *m*) decoded bytes, chunked and cancellable. For plain `.tar`
     with an OS path, reads seek directly.
   - *Consequence, stated in the user guide:* F3 on the last member of a 10 GB `.tar.xz`
     decodes about 10 GB. Copying many members out of a compressed tar in name order can
     restart the decoder per member. Unpack (one pass) is the recommended bulk path. A
     copy-planner hint that orders reads by archive offset is DEFERRED.
   - Existing `.tar`/`.tar.gz` **mutations** keep the rewrite-on-commit path unchanged.
     Only reads move to the index.

3. **ISO 9660 + Joliet via an internal seekable byte source.**
   - Sniff: `.iso` extension plus `CD001` at byte 32769 (volume descriptor at sector 16).
     Prefer the Joliet supplementary descriptor when present, otherwise primary names
     with the `;1` version suffix stripped. Support multi-extent files (over 4 GiB),
     directory records spanning sectors, the hidden flag mapped to `is_hidden`, and
     recording time with its GMT offset as mtime.
   - Directories are read on demand per `list`, so there is no whole-image index. Each
     directory has a bounded record count (65,536 entries per directory; a larger one is
     refused typed). Reads seek into the image.
   - An internal `ArchiveByteSource` port supplies seekable reads. Production uses
     `std::fs::File` when `to_os_path` resolves. Otherwise it buffers the image up to
     128 MiB (Find's existing cap). A larger non-local image gets typed
     `ArchiveNeedsLocalFile { size, cap }` ("Copy the image to a local folder first").
     Tests inject a fake source that counts reads and seeks, so they can assert work.
   - When UDF descriptors (`NSR02`/`NSR03`) are present, the listing still shows the
     ISO 9660/Joliet tree. Archive status carries `udf_present: true`, and frontends say
     "This image also has a UDF file system that Helm does not read; some files may be
     missing". This is common on Windows install ISOs, whose ISO 9660 tree is only a stub.
   - *Crate choice:* the default plan is a small in-house read-only parser
     (`helm-vfs::archive::iso`). ECMA-119 and Joliet are small, fixed formats, and owning
     the parser gives fuzz coverage and typed errors without an unmaintained dependency.
     The ADR evaluates `cdfs`, `hadris-iso` and `iso9660` (licence, maintenance, Joliet,
     multi-extent, behaviour on the fuzz corpus). A crate replaces the in-house plan only
     if it meets all of these.
   - *Not added:* a seek/ranged-read method on `VfsProvider`. That is a cross-provider
     contract change (SFTP, nested archives) and is deferred. The byte source stays an
     internal detail of archive providers.

4. **Passwords flow through a port, a typed refusal and a command.**
   - `helm-vfs` defines `ArchivePasswordSource`:
     `password_for(&ArchiveKey) -> Option<ArchivePassword>` and `rejected(&ArchiveKey)`.
     `ArchiveKey` is the archive's absolute `VPath` (including any outer archive), plus
     its size and mtime. `ArchivePassword` wraps `Zeroizing<String>`, has no `Clone`
     outside the store, and has a redacted `Debug`/`Display`. Providers receive the
     source at mount time.
   - Provider behaviour: no password available → `VfsError::ArchivePasswordRequired
     { archive, scope: Headers | Members, method }`. A password that fails verification
     → `rejected()` is called, then `VfsError::ArchivePasswordRejected { archive }`. An
     unsupported cipher → `ArchiveEncryptionUnsupported { method }`.
   - Verification per method: ZipCrypto has a 1-byte check, so a false accept is caught
     by the CRC at end of member. WinZip AES has a 2-byte verifier plus HMAC. 7z AES has
     no verifier, so a wrong password shows as header CRC failure (encrypted headers) or
     as decode/CRC failure. A late failure surfaces as `ArchivePasswordRejected` when the
     method cannot tell corruption from a wrong key. Because copy and unpack publish
     through staging, wrong bytes are never published.
   - `helm-core` owns `ArchivePasswordStore`, which implements the port: at most 64
     entries, least-recently-used eviction, zeroized on removal. `archive.unlock { archive,
     password }` validates the password eagerly where the format allows it (zip AES
     verifier, 7z header decrypt). It stores the password only when validation succeeds
     or validation is impossible. Frontends then repeat the original navigation or read.
     `archive.forget_passwords` clears the store.
   - *Rationale:* this mirrors `HostKeyUntrusted`, keeps `VfsProvider` synchronous with
     no callbacks, satisfies "resolved by a command, never by a callback", and lets one
     answer serve the enter, F3 and copy paths.

5. **Session-only memory with one setting.**
   - `archive.remember_passwords`:
     - `while_open` (default) forgets an archive's password when its last mount is
       unmounted and no job holds it.
     - `until_exit` keeps it until Helm exits or `archive.forget_passwords` runs.
   - Nothing reaches disk in either mode. The UI labels are "While the archive is open"
     and "Until Helm closes". The explanation reads: "Passwords are kept only in memory and
     are never saved to disk."
   - *Rationale:* rule 4 of `docs/settings-ux.md` (safe default, opt-in for more
     exposure). A keychain mode is a Non-Goal.

6. **Jobs ask through a parked question; secrets never enter the journal.**
   - When a job item needs a password the store does not hold, the job parks with
     `ParkedQuestion::ArchivePassword { archive, method, attempt }`. The answers are
     `Retry` (after the frontend has called `archive.unlock`), `SkipEncrypted` (that
     archive's encrypted members become typed per-item skips) or `Cancel`.
   - The journal stores the question and the non-secret answer only. After a restart the
     store is empty, so a resumed job parks again. A wrong password re-parks with
     `attempt + 1`, without limit or lockout (offline archives gain nothing from a
     lockout). The engine holds a reference to the password for the job's lifetime, so
     `while_open` does not drop it mid-job.
   - Pack encryption: `file.pack` carries `encryption: { method: "aes256", encrypt_names:
     bool }` plus a **write-only** `password` field. `password` deserializes but is never
     serialized into events, snapshots, journal or history. The secret moves into the
     job's in-memory slot. A restarted pending encrypted pack parks with
     `ArchivePassword { purpose: Create }`, and the frontend asks for the password twice.
   - `encrypt_names` with `.zip` is refused before any write (zip cannot hide names).
     Encryption with a tar destination is refused (tar has no encryption).

7. **Headless input never puts a secret on argv or in the environment.**
   - The one-shots `unpack`, `archive-test` and `pack` accept `--password-stdin`, which
     reads one UTF-8 line from stdin (trailing `\r\n`/`\n` stripped; empty refused;
     at most 1,024 bytes). There is no `--password VALUE` and no environment variable,
     which keeps the agent-settings-guide rule "Helm commands take no password
     arguments" true.
   - The workspace session uses `exec archive.unlock {"archive":…,"password":…}` on its
     stdin, matching `connections.attempt.begin`. `query archive-index <path>` reports
     index status.
   - `--json` errors carry the typed kind (`archive_password_required`,
     `archive_password_rejected`, `archive_index_limit`, `archive_needs_local_file`).
     Each has a distinct documented exit code through `CliError::exit_code`.

8. **Dependencies.** The ADR records the following:
   - `lzma-rust2` (xz read/write, pure Rust), `zstd` (C `zstd-sys`, already in the tree
     through `zip`) and `bzip2` (pure-Rust `libbz2-rs-sys` backend) become direct
     `helm-vfs` dependencies. Zstandard and bzip2 reuse the versions `zip` 8 resolves.
     XZ uses 0.26.0 for its per-block memory check (ADR-0190).
   - 7z AES uses the selected 7z crate's AES feature, and the ADR lists the transitive
     crates it adds (`aes`, `cbc`, `sha2` versions).
   - ISO: in-house, unless a crate meets the criteria in Decision 3.
   - `docs/tech-stack.md` archive row updated.

## Risks / Trade-offs

- [First open of a large compressed tar costs a full decode] → It runs on the listing
  worker with visible progress, is cancellable within one 64 KiB chunk, and is cached
  for the mount. The pane shows "Indexing archive… 42%" instead of the generic stall text
  while index progress advances.
- [Random member reads in compressed tar are O(offset)] → The forward cursor makes
  in-order access linear. The limit is documented, and Unpack is recommended for bulk
  extraction. Offset-ordered copy is DEFERRED.
- [Decompression bombs during indexing] → Index and decoder memory have separate bounds. Time is
  bounded only by cancellation. This trade is stated in the user guide.
- [ZipCrypto false accept] → The CRC check at end of member, plus staged publish, means
  wrong bytes never land at a destination. The viewer shows a typed error at the point
  of failure.
- [Non-ASCII ZipCrypto passwords from legacy tools that used an OEM code page] → Helm
  tries UTF-8 only. Mismatches are reported as rejected, and the limitation is
  documented. A code-page fallback is an open question.
- [AES zip is not openable by Windows Explorer's built-in zip support] → The pack
  dialog's explanation sentence says so ("Windows Explorer cannot open AES-encrypted zip
  files; 7-Zip and most archivers can").
- [Secrets in memory] → They are zeroized on drop and eviction, have redacted `Debug`,
  and never appear in logs or crash text. Tests scan the journal, the session file,
  emitted events and captured `tracing` output for a fixture password. Swap and core
  dumps are out of Helm's control and are stated as a platform limit.
- [Windows install ISOs look nearly empty (UDF)] → A UDF notice explains this. UDF
  support is a named follow-up.
- [7z crate may lack AES write] → Encrypted 7z pack is gated behind a round-trip test.
  If the crate lacks support, encrypted 7z pack is a typed refusal and the gap is
  recorded.
