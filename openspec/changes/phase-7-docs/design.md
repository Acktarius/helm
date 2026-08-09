## Context

`docs/running-helm.md` (~1400 lines) teaches agents and developers to drive
Helm. MVP-PLAN Phase 7 Docs asks for a **user** guide and a TC-migration
one-pager. Keymap reference is already `helm-cli keymap list`.

## Goals / Non-Goals

**Goals:**

- Practical daily-driver `docs/user-guide.md`.
- Chord cheat sheet `docs/tc-migration.md` (“your hands already know Helm”).
- Discoverable via AGENT-INDEX; running-helm points users to the right docs.
- MVP-PLAN Docs bullet updated.

**Non-Goals:**

- Screenshots / video.
- Duplicating the full live keymap table in markdown.
- Rewriting ARCHITECTURE or running-helm into a manual.
- Desktop-rendered keymap UI (already deferred).

## Decisions

1. **Two flat files under `docs/`** — not a `docs/user/` tree.
2. **Audience split** — user-guide/tc-migration for humans; running-helm stays
   agent/dev; one cross-link only.
3. **Accuracy source** — chords from ARCHITECTURE §7.1/§7.2 and shipped
   behavior; packaging/unsigned caveats link to packaging.md.
4. **Verification** — assert scripts check required headings/phrases (docs
   contract), not prose quality.

## Risks / Trade-offs

| Risk | Mitigation |
| ---- | ---------- |
| Docs drift from bindings | Point to `helm-cli keymap list` as live source of truth |
| Overlap with running-helm | Explicit “for developers/agents” vs “for users” pointers |
| Incomplete feature coverage | Scope to daily-driver; DEFERRED/not-in-MVP called out |

## Open Questions

None — approved in brainstorm.
