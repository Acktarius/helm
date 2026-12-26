# Helm

**Fast through folders. Careful with files.**

Helm is a free, open-source, dual-pane file manager for Windows, Linux and
macOS. It brings the familiar keys of Total Commander to the desktop and
terminal, with a command-line interface for the work you want to automate.

Our goal is to make Helm the best file manager for developers and power
users, from the first keystroke in a huge folder to the last file in a
transfer. [Read what we strive for](docs/vision.md).

Helm has the features planned for its first public release. What remains is
release testing: see [what is still open](docs/roadmap.md#9-release-readiness-review-2026-12-18).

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

Copyright © 2026 Iztok Kacin.

Helm is free to use at home and at work, including in commercial
organizations. All features are available to everyone.

You may redistribute and modify Helm under the [GNU General Public License,
version 3 only](LICENSE) (`GPL-3.0-only`). Helm comes without warranty.
Third-party code and assets retain their own licenses. See the
[distribution notes](docs/packaging.md#licenses-and-source-code).
