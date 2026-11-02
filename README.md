# Helm

A cross-platform, dual-pane file manager in the spirit of Total Commander —
keyboard-first, focused, and fast. Not a feature-parity clone.

Helm is an early release (MVP candidate). Status by phase is in
[`docs/MVP-PLAN.md`](docs/MVP-PLAN.md) and [`docs/roadmap.md`](docs/roadmap.md).

## Frontends

All product logic lives in a headless Rust core; frontends only present it.

| Frontend | What it is |
| -------- | ---------- |
| `helm-desktop` | Tauri 2 + SolidJS desktop app for Linux, Windows, and macOS |
| `helm-tui` | ratatui terminal UI, for ssh sessions and terminals |
| `helm-cli` | Headless client for scripting, tests, and benchmarks |

## Quick start (from source)

Needs stable Rust (pinned by `rust-toolchain.toml`) and Node.js for the desktop
frontend. On Linux, also install `pkg-config` and the GLib/GIO dev package
(see [`docs/running-helm.md`](docs/running-helm.md) §1).

```bash
# desktop: build the frontend once (and after it changes), then open a directory
cd apps/helm-desktop/frontend && npm ci && npm run build && cd ../../..
cargo run --release -p helm-desktop -- /some/directory

# terminal UI
cargo run --release -p helm-tui -- /some/directory

# headless
cargo run --release -p helm-cli -- ls .
```

Omit the path to open the working directory.

## Build

```bash
# release binaries land in ./target/release/
cargo build --release -p helm-cli    # or -p helm-tui / -p helm-desktop
```

`helm-desktop` needs the frontend built first (the `npm` step above).

- Full build and run guide for every frontend, plus troubleshooting:
  [`docs/running-helm.md`](docs/running-helm.md) (§1 Build, §6 desktop, §7 terminal UI).
- Desktop installers (deb/AppImage, MSI, macOS app/dmg) and signing:
  [`docs/packaging.md`](docs/packaging.md).
- Tests, lint, and day-to-day workspace commands:
  [`docs/monorepo.md`](docs/monorepo.md).

## Documentation

- [`docs/user-guide.md`](docs/user-guide.md) — using the desktop app
- [`docs/tc-migration.md`](docs/tc-migration.md) — coming from Total Commander
- [`docs/running-helm.md`](docs/running-helm.md) — building and driving every frontend, full CLI reference
- [`docs/architecture-map.md`](docs/architecture-map.md) — how the code is organized
- [`docs/monorepo.md`](docs/monorepo.md) — repo layout and day-to-day commands
- [`docs/AGENT-INDEX.md`](docs/AGENT-INDEX.md) — index of all docs

Contributors and coding agents: start with [`AGENTS.md`](AGENTS.md).

## License

Free for personal and noncommercial use under the PolyForm Noncommercial
License 1.0.0. Use by for-profit organizations needs a commercial license.
See [`LICENSE.md`](LICENSE.md).
