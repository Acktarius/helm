# Confirm trash delete

## Why

F8/Delete moves the selection to the OS trash instantly, with no prompt. Two problems: (1) Helm's audience comes from orthodox file managers (Total Commander, MC) where F8 has asked "really delete?" for thirty years, and (2) the trash job's documented fallback (ADR-0029) permanently deletes targets that have no OS path — archive members and remote SFTP paths — so today F8 can permanently destroy data with zero confirmation. The permanent-delete chord (Shift+Delete) already confirms; the trash chord is the gap.

## What Changes

- `file.trash` gains a `confirmed` argument (default unconfirmed), mirroring `file.delete_permanent`.
- New setting `[safety] confirm_trash` (boolean, default `true`): while on, an unconfirmed `file.trash` is refused with the typed `ConfirmationRequired` error naming the targets, and nothing is submitted.
- **Unconditional confirmation for the permanent fallback:** when any chosen target would take the provider-delete fallback (its provider's `to_os_path` is `Unsupported` — archives, remote mounts), an unconfirmed `file.trash` is refused *regardless of the setting*, and the refusal's reason states plainly that those items cannot go to the OS trash and would be permanently deleted. Turning `confirm_trash` off never turns off this guard.
- Desktop shell: the existing confirm-delete prompt (gate in `keys/confirmDelete.ts`) also handles `file.trash` refusals, with wording that says "trash" — never claiming permanence it doesn't have, and showing core's reason so the permanent-fallback case is named honestly.
- TUI: the existing y/n confirm prompt also parks refused `file.trash` and re-issues it confirmed.
- Config UI: a toggle for `confirm_trash` next to the existing `confirm_permanent_delete` one; `settings.set` accepts the new key.
- `helm-cli trash` is unchanged — it submits the job directly (explicit scripted call, no prompt), same as `rm`.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `os-trash`: trash gains a confirmation requirement — setting-gated for the OS-trash path, unconditional for the permanent provider-delete fallback; `file.trash` accepts a confirmation argument.
- `settings-store`: `[safety]` grows `confirm_trash` (boolean, default `true`).
- `desktop-config-ui`: the confirm-delete prompt covers `file.trash` with trash-honest wording; the Safety config surface exposes the new toggle.
- `helm-tui`: the in-app y/n confirmation covers refused `file.trash`.

## Impact

- `crates/helm-core`: `workspace/commands.rs` (`file.trash` handler + `TrashArgs`), `settings.rs` (new safety key), `command/catalog.rs` (args schema), settings-mutation surface.
- `crates/helm-api`: `SettingsSnapshot.confirm_trash`, `settings.set` args — additive contract change; regenerate the frontend TS API.
- `apps/helm-desktop/frontend`: `keys/confirmDelete.ts` gate + prompt wording, config UI Safety section.
- `apps/helm-tui`: confirm-delete mode accepts `file.trash`.
- `apps/helm-cli`: no behavior change (direct job submission); docs mention only.
- Specs: `os-trash`, `settings-store`, `desktop-config-ui`, `helm-tui` deltas.
