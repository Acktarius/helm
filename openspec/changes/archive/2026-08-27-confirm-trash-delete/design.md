# Design — confirm-trash-delete

## Context

`file.delete_permanent` already has the full confirmation machinery: a
`confirmed` arg defaulting to unconfirmed (`DeletePermanentArgs`), a
`[safety] confirm_permanent_delete` setting, a typed
`CoreError::ConfirmationRequired { target }` refusal, a desktop prompt gate
(`keys/confirmDelete.ts`) with staleness witnesses, and a TUI y/n mode
(`mode.rs::ConfirmDelete`). `file.trash` (F8/Delete) has none of it — it
submits immediately — and its executor (`helm-ops/src/runner.rs::execute_trash`)
falls back to permanent `VfsProvider::delete` when `to_os_path` is
`Unsupported` (ADR-0029: archive members, remote mounts). So the "recoverable"
chord is sometimes irreversibly destructive, unprompted.

`helm-cli trash` builds a `JobRequest::Trash` directly and never dispatches
`file.trash`, so it is outside this change.

## Goals / Non-Goals

**Goals:**

- F8/Delete asks before trashing while `[safety] confirm_trash` is on (default).
- An unconfirmed `file.trash` whose chosen set contains any target that would
  take the permanent fallback is refused even with the setting off.
- The prompt never lies about permanence: trash wording for trash, and core's
  own reason line names the targets that would be permanently deleted.
- Both interactive frontends (desktop, TUI) reuse their existing confirm flow.

**Non-Goals:**

- No change to `helm-cli trash` / `helm-cli delete` (explicit scripted calls).
- No change to job execution (`execute_trash` keeps ADR-0025/ADR-0029 exactly).
- No per-target partial confirmation (confirm covers the whole chosen set).
- No "don't ask again for non-empty dirs only" TC-style granularity — one
  boolean, revisit if asked.

## Decisions

1. **`TrashArgs { confirmed: bool }`, mirroring `DeletePermanentArgs`.**
   Deny unknown fields; absent args (as chords dispatch today) read as
   unconfirmed, so the shipped F8/Delete bindings are untouched. Confirmation
   is deliberately not a target list — a confirmed re-dispatch deletes what
   core resolves at that moment (`chosen_paths()`), for the same reasons
   documented at length in `confirmDelete.ts` (targets can extend past the
   shell's listing window; core's F60 epoch guard plus the shell's staleness
   witnesses hold the safety).

2. **The fallback probe runs in the `file.trash` handler at dispatch time.**
   For each chosen target, resolve its provider through the mount table and
   probe `to_os_path` (the same read `file.open_system` already does). Targets
   answering `Unsupported` form the *permanent subset*. Refusal logic:
   - permanent subset non-empty and unconfirmed → refuse, always;
   - setting on and unconfirmed → refuse;
   - otherwise → submit the same `JobRequest::Trash` as today.
   Probing at execution time instead was rejected: the refusal must land
   before anything is submitted, and the prompt is a dispatch-time artifact.
   The probe is a pure path-mapping question (no I/O on most providers), so
   dispatch-time cost is negligible; the dispatch/execute gap is covered by
   the same witnesses that already guard permanent delete.

3. **No new wire field; honesty travels in `reason`.** Extend the core error
   to `ConfirmationRequired { target, permanent_subset: Option<String> }`
   (internal shape). `error.rs` words the ApiError `reason` from it — plain
   trash wording when `None`, and "cannot go to the OS trash and would be
   permanently deleted: …" naming the subset when `Some`. The ApiError wire
   shape (`kind`/`target`/`reason`/`action`) is unchanged; frontends keep
   matching on `kind` + command id only and *display* `reason` verbatim
   (ADR-0060 pattern: the text shown is the reason core produced). A
   `permanent: bool` on ApiError was rejected as a shape change every other
   kind would carry for one consumer.

4. **Desktop: one gate, wording keyed by command id.** `confirmableDeleteCommand`
   accepts `file.trash`; `ConfirmDeleteRequest` gains the refusal's `reason`
   so the prompt can show it. Title/verb for `file.trash` says "Delete to
   Trash", for `file.delete_permanent` stays "Delete Permanently"; the reason
   line is rendered whole (same no-elision rule as the target list). The
   gate's marks/witnesses/single-prompt discipline apply unchanged — trash is
   just a second confirmable id through the same class.

5. **TUI: same extension.** `app.rs` parks refused `file.trash` behind the
   existing `Mode::ConfirmDelete` (carrying reason for the bottom-line
   prompt); `y` re-issues `file.trash` with `{"confirmed": true}`. No chord
   ever carries `confirmed: true` (existing rule, now covering both ids).

6. **Settings plumbing is a straight clone of `confirm_permanent_delete`:**
   `SafetySettings.confirm_trash` default `true` (struct, TOML doc header,
   parse doc, defaults, round-trip), `settings.set` optional field, ApiError…
   sorry — `SettingsSnapshot.confirm_trash`, regenerated TS API, and a config
   UI toggle beside the existing safety toggle.

## Risks / Trade-offs

- [Prompt fatigue / TC-vs-Explorer taste] → default `true` matches the
  product's orthodox heritage; one keypress cost; `confirm_trash = false`
  restores today's behavior for the OS-trash path.
- [Mixed chosen set (some trash-able, some not) confirms as one unit] → the
  reason names exactly the permanent subset, so the user decides informed;
  splitting the set was rejected as surprising (one chord, one job).
- [Dispatch-time probe vs execution-time truth (a provider could differ later)]
  → the probe and the executor call the same `to_os_path` on the same mount
  resolution; a target set that changes between prompt and accept is already
  refused by the shell's staleness witnesses and core's epoch guard.
- [Frontends that never learn the new refusal (future callers of `file.trash`)]
  → they get a typed error and nothing is deleted — fail-safe by construction.

## Migration Plan

Purely additive: absent `[safety] confirm_trash` loads as `true`, so existing
settings files gain the prompt on upgrade (intended — safe direction). Users
who dislike it flip one documented boolean. No data or session migration.

## Open Questions

None — design approved in conversation (confirm-by-default + unconditional
fallback guard were the user's explicit choice).
