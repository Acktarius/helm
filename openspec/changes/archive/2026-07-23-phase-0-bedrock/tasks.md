# Tasks

## 1. Workspace scaffold

- [x] 1.1 Initialize local git repo (if missing) and write root `.gitignore` (`/target/`, coverage artefacts, editor junk). Verify: `git status` works; no secrets staged. Do **not** create a remote, commit, or push.
- [x] 1.2 Add `rust-toolchain.toml` (stable channel) and root `Cargo.toml` workspace listing all §5.1 members under `crates/*` and `apps/*`. Verify: `cargo metadata --no-deps` lists the workspace (members may be empty stubs until 1.3).
- [x] 1.3 Scaffold every crate with `Cargo.toml` + minimal `lib.rs`/`main.rs` so `cargo build --workspace` succeeds: `crates/{helm-api,helm-core,helm-vfs,helm-ops,helm-platform,helm-testkit}`, `apps/{helm-cli,helm-desktop,helm-tui}`. Respect dependency rule: only `helm-api` has no internal deps; `helm-cli` depends on `helm-api` (+ later core/testkit). Verify: `cargo build --workspace`.

## 2. No-panic lints and skeleton crates

- [x] 2.1 Wire `[workspace.lints.clippy]` denying `unwrap_used`, `expect_used`, and `panic` (allow under `#[cfg(test)]`); enable workspace lints on core crates `helm-core`, `helm-vfs`, `helm-ops`. Verify: a deliberate `unwrap()` in `helm-core` fails `cargo clippy -p helm-core -- -D warnings`, then remove it.
- [x] 2.2 Flesh `helm-ops` / `helm-platform` skeletons with typed `OpsError` / `PlatformError` (`thiserror`) and empty public API — no engine/OS logic. Verify: `cargo test -p helm-ops -p helm-platform` and clippy clean.
- [x] 2.3 Keep `helm-desktop` / `helm-tui` as empty shells (doc + no-op, no Tauri/ratatui deps). Verify: they build in `--workspace` and contain no `todo!()` / panic stubs.

## 3. helm-api v0 (bounded contract + schema guard)

- [x] 3.1 Define serde + schemars types: `VPathRepr`, `Query::ListWindow { path, offset, len }`, `WindowResult { rows, total }`, `Row { name, size, is_dir, mtime }`, seed `Command::Navigate { path }` and `Event::ListingInvalidated { path }`. Verify: unit test that `ListWindow` requires explicit `len` and `WindowResult` serializes.
- [x] 3.2 Add `insta` snapshot test rendering JSON Schema of the public API surface into a committed `.snap`. Verify: `cargo test -p helm-api schema` (or equivalent); changing a field fails until the snap updates.

## 4. helm-vfs (trait + VPath)

- [x] 4.1 Implement `VPath` with `parse` / `display` and a `proptest` property `parse(display(p)) == p`. Verify: `cargo test -p helm-vfs vpath`.
- [x] 4.2 Define `VfsProvider` with the full ARCHITECTURE §5.2 method set, `Capabilities`, `ListingStream` (Phase-0 in-memory iterator backing), and `VfsError` including `Unsupported { op }`. Default/impl helpers for unimplemented ops return `Unsupported` — never panic. Verify: compile + unit test that calling an unsupported method yields `Unsupported`.

## 5. helm-testkit FakeVfs

- [x] 5.1 Implement `FakeVfs` (in-memory tree) with builder API and TOML fixture loader; implement `list` / `metadata` / `capabilities` (+ `read` if needed for fixtures). Verify: `cargo test -p helm-testkit fake_vfs` builds a tree and lists children.
- [x] 5.2 Add one fault hook `inject(path, Fault::Error(kind))` so `list` on that node returns a typed error. Verify: unit test proves error (not panic) from `FakeVfs::list`.

## 6. helm-core listing engine

- [x] 6.1 Implement enumerate → in-memory table → `query_window(offset, len) → WindowResult` with stable order (dirs first, then name). Verify: unit/property tests — window ⊆ listing, `rows.len() ≤ len`, stable order; `cargo test -p helm-core`.
- [x] 6.2 Prove a fault from `FakeVfs` propagates as a typed core error (no panic) through the listing path. Verify: `cargo test -p helm-core fault_propagates` (or equivalent).

## 7. helm-cli ls (production wiring)

- [x] 7.1 Add `clap` `ls` subcommand with `--provider fake`, `--fixture`, `--offset`, `--len`; feature `dev-fixtures` **default** linking `helm-testkit`. Dispatch `Query::ListWindow` through real `helm-api` types into `helm-core` against `FakeVfs`. Verify: `cargo run -p helm-cli -- ls --fixture <path>` prints expected rows for a committed fixture (snapshot or assert).
- [x] 7.2 Add CLI output snapshot/`insta` (or golden assert) for a fixed fixture tree. Verify: `cargo test -p helm-cli`.

## 8. CI workflow + coverage gate

- [x] 8.1 Author `.github/workflows/ci.yml` matrix `ubuntu-latest` / `windows-latest` / `macos-latest`: `fmt --check` → `clippy --workspace --all-targets -D warnings` → `test --workspace` → `cargo llvm-cov` with coverage gate scoped to crates with real logic (`helm-core`/`helm-vfs`/`helm-ops` ≥ 90%; `helm-platform` ≥ 80% or documented exemption for empty shell). Verify: workflow file validates (actionlint if available) and local equivalents of fmt/clippy/test pass on this host.
- [x] 8.2 Document in `design.md` / CI comments any temporary coverage exemptions for empty shells; ensure gate does not encourage assertion-free padding. Verify: review checklist item — exemptions named.

## 9. Product-loop acceptance (spine + e2e)

- [x] 9.1 Finalize `spine.json` row: capability "list a directory window through core", library `helm-core` listing + `helm-vfs`/`helm-testkit`, runtime owner `helm-cli ls`, writes = printed listing / `WindowResult`, evidence = e2e + CLI tests. Verify: `forge spine check` passes.
- [x] 9.2 Author `e2e.json` steps that build/run `helm-cli ls --provider fake --fixture <committed.toml>` and `expect` regex matching fixture row names (domain side effects — would fail on a stubbed CLI). Verify: `forge e2e run` green; record evidence under the session.
