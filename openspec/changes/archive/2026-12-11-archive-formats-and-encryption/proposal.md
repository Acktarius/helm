## Why

Helm browses `.zip`, `.tar`, `.tar.gz`/`.tgz`, `.7z` and (opt-in) `.rar`. The archived
[`archive-unpack-and-7z-pack`](../2026-12-10-archive-unpack-and-7z-pack/proposal.md) change added
Unpack, Test archive and `.7z` creation. Two gaps remain that Total Commander, 7-Zip and
Directory Opus users hit daily:

- **Common formats are not enterable.** Source releases and Linux packages ship as
  `.tar.xz`, `.tar.zst` and `.tar.bz2`; installers and disc images ship as `.iso`. Today
  these show as plain files.
- **Password-protected archives are a dead end.** Encrypted zip and 7z members return
  `VfsError::Unsupported`, so the user cannot view, copy, unpack or test them, and cannot
  create an encrypted archive. `archive-unpack-and-7z-pack` explicitly defers encryption
  to "a separate password-prompt change". This is that change.

The existing tar provider also decompresses the whole archive into memory on every
`list`, `metadata` and `read`. Adding three more compressed tar formats on that path
would break P1 for any archive larger than a few hundred megabytes, so the compressed tar
read path is rebuilt on a bounded member index as part of this change.

## What Changes

- **Compressed tar browse:** `.tar.xz`/`.txz`, `.tar.zst`/`.tzst` and `.tar.bz2`/`.tbz2`
  become enterable archive kinds (extension + magic sniff, one kind each, like `.tar.gz`).
  All tar variants (including existing `.tar` and `.tar.gz`) list and read through a
  **member index** built by one streaming, cancellable decode pass on first use, with a
  member-count and index-memory cap and typed refusal when a cap is hit. Member reads
  decode forward from the stream start (or a shared forward cursor) and never buffer the
  whole archive. New compressed kinds are read-only for in-archive mutations;
  `.tar`/`.tar.gz` keep their existing rewrite-on-commit mutations.
- **Compressed tar pack:** `file.pack` accepts `.tar.xz`/`.txz`, `.tar.zst`/`.tzst` and
  `.tar.bz2`/`.tbz2` destinations, streaming tar into the encoder into the staged
  destination.
- **ISO image browse:** a read-only `.iso` provider for ISO 9660 with Joliet names
  (Joliet preferred when present). It reads sectors on demand from a seekable local file,
  with a bounded in-memory fallback for non-local parents. UDF-only images and Rock Ridge
  names are refused or reported honestly (deferred). No ISO creation.
- **Password-protected archives (read):** ZipCrypto and WinZip AES (128/192/256) zip
  members, 7z AES-256 members and **header-encrypted 7z** become readable with a password.
  A missing password is a typed `ArchivePasswordRequired` refusal. Frontends answer it
  with `archive.unlock`, then repeat the original request; this is the same pattern as
  `HostKeyUntrusted`. A wrong password is a typed `ArchivePasswordRejected`.
- **Password-protected archives (write):** `file.pack` can encrypt `.zip` with AES-256
  (never ZipCrypto), and `.7z` with AES-256 plus optional encrypted file names. 7z
  encryption ships only if the 7z crate chosen by `archive-unpack-and-7z-pack` passes a
  round-trip test against 7-Zip. Otherwise it is refused with a typed error and deferred.
- **Jobs park on passwords:** Unpack, Test archive, Copy/Move out of an archive and the
  viewer park or fail typed with a password question. The answer goes through
  `archive.unlock`, so no secret enters the job journal. A restarted queue asks again.
- **Session-only password memory:** passwords live in a bounded in-memory store in
  `helm-core`, zeroized on drop, with redacted `Debug`. They are never written to settings,
  session, queue journal, history, events, logs or the OS keychain. One new setting,
  `archive.remember_passwords` (`while_open` default | `until_exit`), and one palette
  command, `archive.forget_passwords`.
- **Headless:** `--password-stdin` on the archive one-shots (`unpack`, `archive-test`,
  `pack`), `--encrypt aes256` / `--encrypt-names` on `pack`, workspace directives
  `exec archive.unlock {...}` and `query archive-index <path>`, all with `--json` output
  and typed error kinds.
- **Desktop and TUI:** masked password prompt, pack dialog encryption fields, "Indexing
  archive…" progress in the pane's loading state, ISO/UDF notices.

## Capabilities

### New Capabilities

- `archive-encryption`: password prompt contract (typed required/rejected refusals,
  `archive.unlock`), session-only password memory and its setting, encrypted reads (zip
  ZipCrypto/AES, 7z AES including encrypted headers), encrypted pack, job behaviour, and
  CLI password input.

### Modified Capabilities

- `archive-provider`: sniff recognizes `.tar.xz`/`.txz`, `.tar.zst`/`.tzst`,
  `.tar.bz2`/`.tbz2` and `.iso`; tar providers read through a bounded, cancellable member
  index; encrypted members return typed password refusals instead of `Unsupported`; a new
  read-only ISO 9660 + Joliet provider; fuzz targets cover the new parsers.
- `archive-pack`: compressed tar destinations, and encrypted `.zip`/`.7z` pack options.
- `operation-engine`: jobs park on a typed archive password question that is answered by
  command and never journals the secret.
- `frontend-api`: additive error kinds, `archive.unlock` / `archive.forget_passwords`,
  `ArchiveIndexStatus` query, pack encryption arguments, write-only secret fields.
- `settings-store`: `archive.remember_passwords`.

## Impact

- `crates/helm-vfs`: new `ArchiveKind` variants; a shared compressed-tar index and forward
  cursor replacing the in-memory tar read path; `iso` provider; an internal seekable
  `ArchiveByteSource` (OS file through `to_os_path`, bounded buffer otherwise); an
  `ArchivePasswordSource` port; `VfsError::ArchivePasswordRequired` /
  `ArchivePasswordRejected`; pack encoders; fuzz targets `tar_xz_list`, `tar_zst_list`,
  `tar_bz2_list`, `iso_list`.
- Dependencies (ADR required): direct use of `lzma-rust2`, `zstd` and `bzip2`.
  Zstandard and bzip2 reuse ZIP's codec versions. Helm's XZ reader uses 0.26.0
  for its decoder memory cap ([ADR-0190](../../../../docs/adr/0190-bound-xz-decoder-memory.md)).
  Zip AES and ZipCrypto come from `zip` 8 default features, already compiled. 7z AES
  needs the AES feature of the selected 7z crate (`sevenz-rust` `aes256` or the
  `sevenz-rust2` equivalent). For ISO, the ADR evaluates `cdfs`, `hadris-iso` and
  `iso9660` against an in-house reader (the default plan). `zeroize` (already in the tree)
  becomes a direct dependency of `helm-core`/`helm-vfs`.
- `crates/helm-core`: session password store implementing `ArchivePasswordSource`; mount
  wiring; `archive.unlock`, `archive.forget_passwords`; setting; Find stays unchanged (it
  still counts encrypted archives as skipped).
- `crates/helm-ops`: password park/answer path for Unpack, TestArchive, Copy/Move from
  archives and Pack; journal records carry no secret.
- `crates/helm-api`: additive shapes and snapshots.
- `apps/helm-cli`, `apps/helm-desktop`, `apps/helm-tui`: as listed under What Changes.
- Docs: `docs/user-guide.md`, `docs/tc-migration.md`, `docs/running-helm.md`,
  `docs/agent-settings-guide.md`, `docs/tech-stack.md` (archive row), new ADR,
  `docs/roadmap.md` link status.
- **Ordering:** lands after `archive-unpack-and-7z-pack`. The MODIFIED pack requirement
  here includes that change's `.7z` edit, and the encrypted Unpack/Test behaviour builds
  on its `archive-unpack` capability.

## Decision record

[ADR-0188](../../../../docs/adr/0188-reuse-archive-codecs-and-own-bounded-iso-reads.md) records the codec selection, the bounded ISO reader and the interoperability requirement for encrypted 7z creation. [ADR-0190](../../../../docs/adr/0190-bound-xz-decoder-memory.md) records the XZ decoder memory limit.
