## Why

Developers, test runners and coding agents create temporary, scratch and evidence folders wherever is convenient: drive roots, sibling folders of repositories, ad hoc `tmp` and `XXX` folders. Nothing records why a folder exists or how long it should live, so nobody dares to delete it and disks fill up. Plan: [managed-folders-plan](../../../../docs/managed-folders-plan.md), increment 1.

## What Changes

- Users enroll **roots**: local folders Helm manages, each with a stable id and a mode, `observe` (report on what is there) or `allocate` (Helm creates folders in it). Built-in defaults enroll nothing.
- **Kinds** are lifetime classes with default retention: `tmp`, `scratch`, `worktree`, `evidence`, `cache`; users can add kinds.
- Configuration: portable `managed.toml`, machine-local `managed.local.toml` (root id to path), with `.example` files and fail-fast loaders. A root id without a path on this machine is dormant.
- An open, versioned lease format, `.helm-lease.json`, that any tool can write without Helm.
- `helm-cli managed report [--json]`: per root, each child folder with size, kind, age, retention, owner, pin and the reasons for its state. Read-only.
- `helm-cli managed new <kind> --why …` creates a folder with its lease in an allocate root and prints the path.
- `helm-cli managed pin|unpin|adopt <path>`. `adopt` writes a lease for an existing folder with an explicitly chosen kind; Helm never assigns an expiry on its own.

- `helm-cli managed config show|validate|add-root|remove-root|set|add-kind|remove-kind` changes configuration without editing files. Every command supports `--json`; every write supports `--dry-run`, which prints the exact change without writing. `helm-cli managed describe --json` lists every setting with its plain-language label, description, allowed values and default, so an LLM agent can explain and change settings for a person ([agent-settings-guide](../../../../docs/agent-settings-guide.md)).
- Error messages name the file, the setting, the problem and a fix. User-facing labels follow the vocabulary in [settings-ux](../../../../docs/settings-ux.md).

No cleanup actions in this change.

## Capabilities

### New Capabilities

- `managed-folders`: roots, kinds, configuration scopes, report, folder creation, pins and adoption.
- `folder-lease`: the open lease file format, its validation and trust rules.

## Impact

- `helm-core`: config loaders and schemas, lease reader/writer, report built on bounded `space-usage` scans.
- `helm-api`: additive managed-folders query, report snapshot and commands (snapshot update).
- `helm-cli`: `managed` subcommands. Desktop and TUI come in `managed-folders-view`.
- Docs: `managed.toml.example`, `managed.local.toml.example`, lease JSON Schema under `docs/`, running-helm, and the managed-folders section of `docs/agent-settings-guide.md`.

## Decision record

This change is recorded as ADR-0164 (docs/adr/0164-managed-folders-use-an-open-location-bound-lease.md).
