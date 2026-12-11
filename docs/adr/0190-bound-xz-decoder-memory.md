# 0190. Bound XZ decoder memory

- **Status**: Accepted
- **Date**: 2026-12-10
- **Area**: helm-vfs
- **Related**: [Archive formats and encryption](../../openspec/changes/archive/2026-12-11-archive-formats-and-encryption/),
  [ADR-0188](0188-reuse-archive-codecs-and-own-bounded-iso-reads.md)

## Context

The version chosen in ADR-0188 has no memory limit for the streaming XZ reader.
An XZ stream can specify a separate dictionary size for each block.

## Decision

Use the pure-Rust `lzma-rust2` 0.26.0 reader for compressed tar. Set a 128 MiB
decoder memory budget, in line with the existing Zstandard window budget.
`XzReader::new_mem_limit` checks the dictionary and estimated LZMA2 decoder
overhead before allocating each block's decoder. The same reader checks
concatenated streams using the same budget.

Keep the existing `std`, `encoder`, and `xz` features with defaults off.
The license remains Apache-2.0 and the minimum Rust version remains 1.85.

## Alternatives considered

- The previous reader would need a separate parser to enforce the policy on
  every block before decoding. The supported API handles both in one pass.
- Native liblzma also supports bounded decoding. The existing Rust codec now
  supplies that option without a new native build dependency.

## Consequences

- ZIP 8.6.0 still resolves `lzma-rust2` 0.16.5 through its own version range.
  Helm's direct 0.26.0 adds one package version to the lockfile. Both versions
  share the existing `sha2` dependency.
- XZ streams that exceed the decoder budget return a typed VFS error.

## References

- [Bounded XZ reader API](https://docs.rs/lzma-rust2/0.26.0/lzma_rust2/struct.XzReader.html#method.new_mem_limit)
