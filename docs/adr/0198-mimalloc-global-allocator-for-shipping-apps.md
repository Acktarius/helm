# ADR-0198: Use `mimalloc` as the global allocator in shipping Helm apps

- **Status:** Accepted
- **Date:** 2026-12-13
- **Deciders:** Helm maintainers
- **Related:** [ADR-0195](0195-shared-exclusive-local-mutation-lock.md), [ADR-0197](0197-performance-settings-and-opt-in-fast-write-mode.md)

## Context

Helm's core hot paths — 135k-entry directory listings, 261k-entry parallel `find` walks, 10k-folder space-usage scans, parallel small-file copies/deletes, and parallel ZIP extraction — allocate and drop hundreds of thousands of short-lived small objects (`OsString`, `VPath`, `DirEntry`, `Vec<u8>`) across 8 worker threads simultaneously.

On Windows, the default CRT/MSVC heap (`HeapAlloc` / LFH) serializes cross-thread allocations and frees under lock contention. Profiling and benchmarks show substantial allocator overhead across multi-threaded Windows workloads.

## Decision

Adopt [`mimalloc`](https://crates.io/crates/mimalloc) (`0.1`, MIT license, `default-features = false`) as the workspace-pinned `#[global_allocator]` in the three shipping binaries only:

- `apps/helm-cli/src/main.rs`
- `apps/helm-desktop/src/main.rs`
- `apps/helm-tui/src/main.rs`

Core library crates (`helm-api`, `helm-platform`, `helm-vfs`, `helm-ops`, `helm-core`, `helm-vcs`, `helm-testkit`) MUST NOT declare a global allocator or depend on `mimalloc`, so library consumers and test harnesses remain free to choose their own allocator.

## Tradeoffs & Security

- **Zero security or traceability tradeoff:** `mimalloc` is always active with no change to VFS containment, atomic staging, journaling, or undo proofs.
- **Build & license:** MIT-licensed C library compiled cleanly via the workspace's existing `cc` crate; no C++ runtime or dynamic DLL dependency.
- **Reversibility:** Removing the 3 `#[global_allocator]` lines reverts to the OS system allocator with zero API or behavioral impact.
