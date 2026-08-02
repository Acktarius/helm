/**
 * The file panel's rendering decision, factored out as a pure function so it
 * can be unit-tested without a DOM (`vite.config.ts` pins vitest to
 * `environment: "node"` — Solid components cannot be rendered in tests).
 *
 * Four inputs collapse to five states. `window` is `undefined` before the
 * tab's first `ListWindow` response has ever landed — folded into
 * `"loading"` alongside "landed, incomplete, zero rows so far": to a user
 * staring at a blank pane, "no answer yet" and "an answer that says more is
 * coming" are the same wait, and the spec's loading scenario ("still
 * streaming and no rows landed") does not distinguish the two either.
 *
 * `failure` is checked first and wins over everything else, including a
 * previously held window with rows already on screen: {@link
 * FilePanel.fetchWindow}'s catch branch never clears `window_()`, so a
 * refetch that fails after a prior success leaves stale rows sitting under a
 * signal that just errored. Painting "empty" or "ready" over that would hide
 * the failure; the file-panel spec calls this out by name ("failure stays
 * loud").
 */
import type { WindowResult } from "../generated/api";

export type PanelState =
  | { kind: "failed"; message: string }
  | { kind: "loading" }
  | { kind: "streaming" }
  | { kind: "empty" }
  | { kind: "ready" };

export function panelState(
  failure: string | null,
  window: WindowResult | null | undefined,
): PanelState {
  if (failure != null) {
    return { kind: "failed", message: failure };
  }
  if (window == null) {
    return { kind: "loading" };
  }
  const hasRows = window.rows.length > 0;
  if (!window.complete) {
    return hasRows ? { kind: "streaming" } : { kind: "loading" };
  }
  return hasRows ? { kind: "ready" } : { kind: "empty" };
}
