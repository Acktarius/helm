/**
 * What one keystroke does before anything is rendered.
 *
 * Extracted from `main.tsx`'s `onKeyDown` because two of the decisions in it
 * are load-bearing and neither could be tested where it was — `vitest` runs
 * `environment: "node"` and cannot render a `.tsx`, so a reviewer could move
 * either one and the whole suite stayed green:
 *
 * 1. **Where the chosen-set mark is taken.** It must be taken *before* the
 *    chord is dispatched. `routeKeyDown` is `async` and keypresses overlap, so
 *    a command dispatched a moment earlier can land while core is still
 *    answering this one; a mark taken when the refusal comes back would record
 *    that already-moved state as if it were the state core named, and the gate
 *    would then confirm a delete of something the prompt never showed. See
 *    `confirmDelete.ts`'s header.
 * 2. **That the permanent-delete prompt suppresses chords.** Its flag is
 *    *derived here* from the gate rather than passed in, so there is no
 *    separate boolean a caller could wire up wrong: while that prompt is open,
 *    a second press of the very chord that raised it would otherwise queue a
 *    second refusal, and any cursor chord would move what a confirmed delete
 *    resolves to.
 *
 * Everything else stays in the shell: this module decides nothing about *what*
 * a command means, and renders nothing.
 */
import { shouldSuppressChords, type OverlayChordState } from "../overlays/suppress";
import type { ChosenSetMark, ConfirmDeleteRequest } from "./confirmDelete";
import type { KeyEventLike } from "./chord";
import type { ExecutedPane, FeedOutcome } from "./resolver";

/** A key event this can both read and claim. */
export type RoutableKeyEvent = KeyEventLike & {
  preventDefault: () => void;
  target?: unknown;
};

/** The part of `ConfirmDeleteGate` the route touches. */
export interface ChordConfirmGate {
  mark: (tab: number | null) => ChosenSetMark;
  noteExecution: () => void;
  pending: () => ConfirmDeleteRequest | null;
  request: (request: ConfirmDeleteRequest, mark: ChosenSetMark) => boolean;
}

export interface KeyboardRouteDeps {
  /**
   * Live overlay state. Deliberately without `confirmDeleteOpen` — that one is
   * derived from {@link ChordConfirmGate.pending} below, so it cannot
   * disagree with whether the prompt is really up.
   */
  overlays: () => Omit<OverlayChordState, "confirmDeleteOpen">;
  /** The tab a file command would resolve in — core's active tab, as the
   *  shell last saw it. `null` when it cannot say. */
  activeTab: () => number | null;
  gate: ChordConfirmGate;
  /** `ChordResolver.feed`. */
  feed: (event: KeyEventLike) => Promise<FeedOutcome>;
  setPending: (sequence: readonly string[]) => void;
  onExecuted: (id: string, pane?: ExecutedPane) => void;
  onNeedsName: (id: string) => void;
  onNeedsHotlist: () => void;
  onFailed: (message: string) => void;
  onUnbound: () => void;
}

/** Feed one key event to core and act on what comes back. */
export async function routeKeyDown(
  event: RoutableKeyEvent,
  deps: KeyboardRouteDeps,
): Promise<void> {
  if (isEditableTarget(event.target)) {
    return;
  }

  // While any modal chrome owns focus, do not feed chords (Esc/Enter belong to
  // the dialog — cancel must never dispatch a workspace command). This has to
  // come before `feed` below: feeding the resolver mutates its pending-chord
  // state even when the outcome is then discarded, and a half-consumed prefix
  // chord would survive the dialog and change what the user's next keypress
  // does.
  if (
    shouldSuppressChords({
      ...deps.overlays(),
      confirmDeleteOpen: deps.gate.pending() !== null,
    })
  ) {
    return;
  }

  // Taken *before* the dispatch, not when a refusal comes back — see this
  // module's header, decision 1.
  const mark = deps.gate.mark(deps.activeTab());

  const outcome = await deps.feed(event);
  if (outcome.kind === "ignored") {
    return;
  }
  // Only once core has claimed the key: a chord that resolved to nothing must
  // still reach the browser, or a user loses Ctrl+C and every accessibility
  // shortcut to a window that swallows everything.
  if (outcome.kind !== "unbound") {
    event.preventDefault();
  }

  deps.setPending(outcome.kind === "pending" ? outcome.sequence : []);
  switch (outcome.kind) {
    case "executed":
      // Any executed command may have moved the cursor or the selection, and
      // so what a permanent delete would resolve to.
      deps.gate.noteExecution();
      deps.onExecuted(outcome.id, outcome.pane);
      break;
    case "needsName":
      deps.onNeedsName(outcome.id);
      break;
    case "needsHotlist":
      deps.onNeedsHotlist();
      break;
    case "needsConfirmation":
      // Core refused and submitted nothing; the shell asks. It does not decide
      // whether to ask — with the confirmation setting off this outcome never
      // occurs, because core stops refusing.
      deps.gate.request({ commandId: outcome.id, target: outcome.target }, mark);
      break;
    case "failed":
      deps.onFailed(outcome.message);
      break;
    case "unbound":
      deps.onUnbound();
      break;
    default:
      break;
  }
}


function isEditableTarget(target: unknown): boolean {
  if (typeof target !== "object" || target === null) return false;
  const element = target as {
    tagName?: unknown;
    isContentEditable?: unknown;
    closest?: (selector: string) => unknown;
  };
  const tag = typeof element.tagName === "string" ? element.tagName.toUpperCase() : "";
  if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return true;
  if (element.isContentEditable === true) return true;
  return typeof element.closest === "function" && element.closest("[contenteditable]") !== null;
}
