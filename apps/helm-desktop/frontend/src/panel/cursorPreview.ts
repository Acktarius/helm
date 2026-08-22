import type { PaneSide } from "../generated/api";

/**
 * Optimistic cursor preview: the panel shifts the highlight the instant a
 * relative cursor step is dispatched, without waiting for core's answer.
 *
 * # Why this exists (and what it deliberately reverses)
 *
 * The panel never tracked a cursor of its own: a locally-held index goes
 * stale the moment a sort reorders the view, and silently pointing at a
 * different file is the same aliasing hazard ADR-0011 records for
 * `EntryId`s. Holding an arrow key made that cost visible — every step is a
 * full IPC round trip, so auto-repeat outruns the answers and the highlight
 * repaints in multi-row bursts instead of gliding one row per press, even
 * though every landing was correct.
 *
 * The compromise (ADR-0079): the preview is **render sugar, never truth**.
 * It only offsets which row is *displayed* as highlighted between dispatch
 * and confirmation. Every action (`Enter`, delete, selection) still resolves
 * through core's authoritative cursor, and the first authoritative window
 * that lands reconciles the preview away. A listing identity change
 * (tab/sort/filter/find) discards it immediately.
 */

/** Pure transition: apply one relative step to the optimistic display index. */
export function stepPreview(
  current: number | null,
  authoritative: number | null | undefined,
  total: number,
  delta: 1 | -1,
): number | null {
  if (authoritative == null || total <= 0) {
    return current;
  }
  const base = current ?? authoritative;
  const clamped = Math.min(Math.max(0, base + delta), total - 1);
  // Landing back on the authoritative index means there is nothing left to
  // preview — showing `null` keeps "is this displayed value confirmed?"
  // answerable by `!= null` alone.
  return clamped === authoritative ? null : clamped;
}

/** Pure transition: the authoritative answer always wins. */
export function reconcilePreview(): null {
  return null;
}

const steppers = new Map<PaneSide, (delta: 1 | -1) => void>();

/** Register `side`'s preview stepper; returns the unregister. */
export function registerPreviewStepper(
  side: PaneSide,
  step: (delta: 1 | -1) => void,
): () => void {
  steppers.set(side, step);
  return () => {
    steppers.delete(side);
  };
}

/**
 * Preview one relative cursor step on `side` before its command reaches
 * core; `false` when the panel has not registered a stepper.
 */
export function previewCursorStep(side: PaneSide, delta: 1 | -1): boolean {
  const step = steppers.get(side);
  if (step == null) {
    return false;
  }
  step(delta);
  return true;
}
