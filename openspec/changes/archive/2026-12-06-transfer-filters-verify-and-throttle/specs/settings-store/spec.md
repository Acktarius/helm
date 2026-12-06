## ADDED Requirements

### Requirement: Transfer settings carry a verify default and a global speed limit
The settings store SHALL carry an optional `[transfer]` table with `verify` (boolean, default `false`) and `speed_limit` (bytes per second, absent means no limit). Missing fields SHALL load as defaults, and files without the table SHALL load unchanged. `speed_limit` SHALL be validated by the same range rule as the engine (64 KiB/s to 100 GiB/s), and an out-of-range value SHALL be a load error naming the field and the allowed range. A saved change to `speed_limit` SHALL be applied to the engine's global limit, and therefore to running transfers, within one chunk. A change to `verify` SHALL affect only transfers built afterwards.

The UI SHALL present them in a "Copy and move" group of Settings → General (desktop and TUI), in plain words: "Verify copies" ("Read each copied file back and compare it before it replaces anything. Copies take about twice as long.") and "Speed limit for all transfers" ("Caps the combined speed of all copies and moves. Applies at once to running transfers."). Both SHALL be searchable by label, by the synonyms "check", "bandwidth" and "throttle", and by id. Each SHALL have Reset to default. Both SHALL be settable through `helm-cli settings set` with `--json` output and `--dry-run`, and SHALL be listed in `docs/agent-settings-guide.md`.

#### Scenario: Absent table loads defaults
- **WHEN** a settings file without a `[transfer]` table is loaded
- **THEN** `transfer.verify` is false, `transfer.speed_limit` is off, and the file is not rewritten

#### Scenario: CLI dry run shows the change without writing
- **WHEN** `helm-cli settings set transfer.speed_limit 20M --dry-run --json` runs
- **THEN** the JSON shows the current and proposed value of 20,971,520 bytes per second in plain words, and the settings file is unchanged

#### Scenario: Out-of-range limit names the fix
- **WHEN** `helm-cli settings set transfer.speed_limit 1K` runs
- **THEN** it fails with an error stating the 64 KB/s minimum or "off", and writes nothing

#### Scenario: A saved global limit reaches running jobs
- **WHEN** a copy is running and `transfer.speed_limit` is saved as 1 MiB/s
- **THEN** the job's observation reports the 1 MiB/s global limit, and its subsequent chunks wait on that bucket
