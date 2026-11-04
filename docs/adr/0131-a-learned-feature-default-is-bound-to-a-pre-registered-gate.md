# 0131. A learned feature's default is bound to a pre-registered measurement gate

- **Status**: Accepted
- **Date**: 2026-11-04
- **Area**: helm-core suggestions / settings defaults / CI
- **Related**: [folder-suggestions archive](../../openspec/changes/archive/2026-11-04-folder-suggestions/), [ADR-0130](0130-learned-folders-live-in-a-separate-core-owned-decayed-store.md)

## Context

Folder suggestions only help if decayed frequency ranking beats plain durable recency on real jumps. Helm has no telemetry and won't add any, so it can't A/B test the feature. A hand-picked corpus, or parameters tuned after seeing the results, would make any "it helps" claim meaningless. Turning on a learned-data feature by default is also a privacy decision. It needs evidence, not intent.

## Decision

The compiled default of `navigation.folder_suggestions` is `true` only when the checked-in gate record (`crates/helm-core/folder-suggestions-gate.toml`) says `pass`.

- **The record holds:**
  - the verdict, the evaluator version and the constants (H, floor, cap, section size);
  - the corpus seed and hash, the scripted metrics and the trace aggregates.
  It holds no paths.
- **The protocol is fixed before any ranking code:**
  - a seeded scripted corpus of seven families;
  - keystroke-cost metrics against durable recency and 8b;
  - the half-life chosen from {7, 14, 30} on the scripted corpus alone;
  - fixed thresholds;
  - an opt-in real-use trace gate.
- **Tests enforce it.**
  - A core test ties the default to the verdict and the constants to the compiled ones.
  - A CLI test reproduces the recorded scripted result.
  - Any ranking change that moves the metrics fails CI until the gate is re-run and re-recorded.
- **A failed gate keeps the feature opt-in.** It is reported to the user; nothing flips silently.

The recorded outcome on 2026-11-04 is **fail**, by the user's decision:
- H = 7 days;
- F/R = 0.930 against the required 0.90;
- durable recency R already captures most of the gain over 8b (about 3.5×).

So the default stays **false**, and suggestions ship opt-in. A real-use trace cannot overturn a scripted fail, so no default-on follow-up exists.

## Alternatives considered

- **Telemetry-based A/B testing** — rejected: Helm has no telemetry, and adding it contradicts the privacy stance.
- **Hit@k alone** — rejected: it ignores the typing path, where most jumps happen. Hit@5 and MRR are reported but do not gate.
- **A hand-written corpus or post-hoc tuning** — rejected: easy to bias. The generator, seed and parameters are pre-registered.
- **Ship default-on and judge later** — rejected: it learns user data before the benefit is shown.
- **Chosen** — a pre-registered, reproducible gate whose recorded verdict decides the default in code.

## Consequences

### Positive
- The default is evidence-based and auditable, and ranking changes can't drift away from their recorded justification.
- The gate also measured something useful: durable memory, not frequency weighting, carries most of the gain. Damping pass-through visits or shipping durable plain recency are candidates for separately reviewed future work.

### Negative
- The feature ships off by default, so most users won't see it unless they opt in.
- Every ranking change now carries a measurement re-run (about a minute per half-life on the reference machine).

### Neutral
- The trace tooling stays as a diagnostic for future ranking work, not a path to flipping this default.
- The pattern (gate record plus a default-binding test) is reusable for any future learned or ranked default.

## References

- Archive: [openspec/changes/archive/2026-11-04-folder-suggestions/](../../openspec/changes/archive/2026-11-04-folder-suggestions/) (`design.md` Decision 12, "Gate result and amendments")
- Spec: `openspec/specs/folder-suggestions/spec.md` ("The default depends on a recorded measurement gate")
- Evidence: [design/workspace-refresh/evidence/folder-suggestions/README.md](../../design/workspace-refresh/evidence/folder-suggestions/README.md) (gate tables, scripted reports)
