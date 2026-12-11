# 0188. Reuse archive codecs and own bounded ISO reads

- **Status**: Accepted
- **Date**: 2026-12-10
- **Area**: helm-vfs
- **Related**: [Archive formats and encryption](../../openspec/changes/archive/2026-12-11-archive-formats-and-encryption/),
  [ADR-0187](0187-unpack-and-archive-test-are-engine-jobs-with-strict-containment.md)

## Context

Compressed tar needs streaming encoders and decoders. ZIP and 7z passwords need
compatible archive codecs and a password owner that clears its buffer on drop.
ISO browsing needs sector reads for individual directories, including on images
too large to load into memory. Archive bytes are untrusted input.

## Decision

[ADR-0190](0190-bound-xz-decoder-memory.md) revises the direct XZ codec version below.

Use the codec versions already resolved through `zip` 8.6.0 as direct `helm-vfs`
dependencies. Enable `aes256` on the existing `sevenz-rust` and keep its default
`compress` feature. Use `zeroize` in the archive password type, with redacted
formatting and explicit ownership of the buffer that Helm clears. The direct
dependencies let Helm declare the capabilities it uses in its own manifest.

| Dependency | Locked version | Features and use | License | Minimum Rust |
| --- | --- | --- | --- | --- |
| [`lzma-rust2`](https://docs.rs/crate/lzma-rust2/0.16.5/source/Cargo.toml) | 0.16.5 | Defaults off, with `std`, `encoder`, `xz` for pure-Rust xz reads and writes. ZIP already enables these and `optimization`. | Apache-2.0 | 1.85 |
| [`zstd`](https://docs.rs/crate/zstd/0.13.3/source/Cargo.toml) | 0.13.3 | Defaults off. Uses the existing C backend through `zstd-sys`. | MIT | 1.64 |
| [`bzip2`](https://docs.rs/crate/bzip2/0.6.1/source/Cargo.toml) | 0.6.1 | Default pure-Rust `libbz2-rs-sys` backend. | MIT OR Apache-2.0 | 1.82 |
| [`zeroize`](https://docs.rs/crate/zeroize/1.9.0/source/Cargo.toml) | 1.9.0 | Default `alloc` for zeroizing an owned buffer. | Apache-2.0 OR MIT | 1.85 |
| [`sevenz-rust`](https://docs.rs/crate/sevenz-rust/0.6.1/source/Cargo.toml) | 0.6.1 | Default `compress` plus `aes256` for 7z. | Apache-2.0 | 1.70 |

Implement a read-only ISO 9660 and Joliet parser in `helm-vfs` against
[ECMA-119, including the Joliet annex](https://ecma-international.org/publications-and-standards/standards/ecma-119/).
Use a private seekable byte source backed by a local OS file or a non-local buffer
capped at 128 MiB. Read directories on demand, refuse more than 65,536 records
per directory, and check offsets, lengths, extent chains, and directory loops
before following them. Stream multi-extent files in order. Report UDF descriptor
presence separately from ISO file contents. The Helm fixture and fuzz suites
must exercise this provider at its byte-source boundary.

## Alternatives considered

The comparison uses published sources and upstream tests as of 2026-12-10.
Helm's ISO corpus is scheduled in task 2.3. No candidate was run against it.

| ISO reader | License and release evidence | Joliet and multi-extent | Fuzz and malformed input evidence |
| --- | --- | --- | --- |
| [`cdfs` 0.2.3](https://docs.rs/crate/cdfs/0.2.3) | MIT OR Apache-2.0. Latest published release inspected is from October 2023. | Joliet fixtures and a supplementary root are present. The packaged file reader uses one extent per file and the default root prefers Rock Ridge when present. [Joliet tests](https://docs.rs/crate/cdfs/0.2.3/source/tests/joliet.rs), [root selection](https://docs.rs/crate/cdfs/0.2.3/source/src/lib.rs), [file reader](https://docs.rs/crate/cdfs/0.2.3/source/src/directory_entry/isofile.rs). | Published tests cover sample images. No fuzz result was established. |
| [`hadris-iso` 2.5.0](https://docs.rs/crate/hadris-iso/2.5.0) | MIT. Actively released in 2026. Its reader adds several Hadris crates. | The upstream test selects a Joliet namespace and streams a multi-extent file through the allocation-free reader. [Reader test](https://github.com/hxyulin/hadris/blob/d94747a8f859168c0bd7f0af42c0d6eefac9a71b/crates/optical/hadris-iso/tests/no_alloc_reader.rs). | Upstream fuzzes image open, directory walking, name lookup, and file reads. The harness imposes its own directory depth and work limits. Helm would still need to enforce its own directory cap, UDF notice, and typed errors at the provider boundary. [Fuzz target](https://github.com/hxyulin/hadris/blob/d94747a8f859168c0bd7f0af42c0d6eefac9a71b/fuzz/fuzz_targets/iso_read.rs). |
| [`iso9660` 0.1.1](https://docs.rs/crate/iso9660/0.1.1) | MIT OR Apache-2.0. Latest published release inspected is from April 2023. | The published reader chooses the primary descriptor and reads one extent per file. [Volume selection](https://docs.rs/crate/iso9660/0.1.1/source/src/lib.rs), [file reader](https://docs.rs/crate/iso9660/0.1.1/source/src/directory_entry/isofile.rs). | No fuzz target was found in the release source tree. No fuzz result was established. |

Hadris is the viable library alternative. The scope of Helm's reader is small
enough to keep sector validation, bounded work, and typed refusals in one
provider, with no external ISO parser or adapter to maintain. Helm takes on the
cost of implementing and testing ISO parsing itself.

## Consequences

- A Windows Cargo resolution probe copied the workspace manifests and lockfile,
  applied the proposed dependency entries in the copy, and compared the
  `cargo tree -p helm-vfs -d` results. It found zero new or removed package
  versions in the lockfile and zero new duplicate versions in the VFS graph.
  The lockfile dependency edges will still change when the manifest edits land.
- The `sevenz-rust/aes256` branch adds edges to `aes` 0.8.4, `cbc` 0.1.2 and
  `rand` 0.8.7. Its newly reachable transitives on this host are
  `block-padding` 0.3.3, `cipher` 0.4.4, `getrandom` 0.2.17, `inout` 0.1.4,
  `ppv-lite86` 0.2.21, `proc-macro2` 1.0.107, `quote` 1.0.47,
  `rand_chacha` 0.3.1, `rand_core` 0.6.4, `syn` 2.0.119,
  `unicode-ident` 1.0.24, and `zerocopy` and `zerocopy-derive` 0.8.55.
  All were already locked. `sha2` 0.10.9 was already an unconditional
  dependency of `sevenz-rust`. The AES branch reuses the already duplicated
  `aes` 0.8/0.9, `cbc` 0.1/0.2, and `rand` 0.8/0.9/0.10 families.
- Helm refuses encrypted 7z creation with `ArchiveEncryptionUnsupported` before
  opening the destination. A probe used the locked writer's AES-256 and LZMA2
  settings on a one-byte member named `a`. 7-Zip 25.01 extracted the exact byte
  with the fixture password in both modes. Its password-free list showed `a`
  and exited 0 even with `set_encrypt_header(true)`. The writer falls back
  to a plain header when its encoded header plus 20 bytes is at least as large
  as the raw header. The 7-Zip-created reference fixtures behaved as expected:
  members-only listed both names, and the header-encrypted fixture exited 2
  without listing either name. Both reference fixtures extracted exact bytes
  with the password. Encrypted 7z reads and plain 7z writes remain supported.
  [7z 0.6.1 writer source](https://docs.rs/crate/sevenz-rust/0.6.1/source/src/writer.rs).
- The upstream 7z `Password` derives `Debug` and holds a plain UTF-16LE
  buffer. Keep it local to each backend operation and out of logs. Helm's
  zeroization applies to the password buffers it owns.
  [7z 0.6.1 password source](https://docs.rs/crate/sevenz-rust/0.6.1/source/src/password.rs).
- `cargo deny check` is conditional on a repository policy. Helm has no tracked
  Cargo Deny configuration at the time of this decision.

## References

- [ZIP 8.6.0 feature graph](https://docs.rs/crate/zip/8.6.0/features)
- [ISO provider design](../../openspec/changes/archive/2026-12-11-archive-formats-and-encryption/design.md)
