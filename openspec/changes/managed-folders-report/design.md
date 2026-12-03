## Decisions

Configuration lives in Helm's data directory beside `settings.toml`. `managed.toml` holds root ids, modes, kinds, policy limits, selected profiles and pins; `managed.local.toml` maps root ids to paths on this machine. Both carry `version = 1`. Unknown keys, overlapping roots, a root that is a volume root, and malformed files are rejected before anything runs. Entries merge by id, field by field.

A root's children are the managed units. The report scans them with the bounded, off-listing `space-usage` machinery; sizes may be pending and are reported as such, never as zero.

The lease file is plain UTF-8 JSON, at most 16 KiB, read without following links. `schema` (`helm.lease/v1`) separates Helm leases from unrelated files. Required fields are `schema`, `kind`, `producer` and `created`; optional fields include `retainUntil`, `reason`, `path`, `session`, `pid`, `pidStarted`, `ended` and `pin`. Unknown fields are ignored and preserved on rewrite. A newer schema version, duplicate keys or a mistyped field make the lease invalid; an invalid lease is reported with its reason.

A lease counts only when it sits in a direct child of a root and its `path` matches that location, so a copied folder carries no authority. `retainUntil` is clamped between the kind's default and the policy limit. Pins are stored in `managed.toml` by canonical path and folder identity; a `.keep` file or a lease `pin` also protects a folder and is flagged in the report.

Writes (`new`, `adopt`, `pin`, `config …`) replace files atomically, after the merged result passes the same validation the loaders use. `--dry-run` runs that validation and prints the change as a before/after of the affected entries. `config` writes the file that owns a value: paths go to `managed.local.toml`, everything else to `managed.toml`.

Each setting has one description record in core (id, plain label, one-sentence description, allowed values, default, risk note). `describe --json`, the desktop Settings page and Settings search all read it, so names and explanations cannot drift between frontends.
