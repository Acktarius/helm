/**
 * The inline rename editor's decision layer — a pure state machine.
 *
 * Nothing here touches the DOM. The panel owns the `<input>`; this module owns
 * *what the editor means*: what the prefill selects, which keys the editor
 * consumes, when Enter has already submitted, and which captured row identity
 * a draft belongs to. Keeping it pure is what lets the lifecycle be tested
 * under vitest's `node` environment instead of a simulated browser — the same
 * reason `cursorPreview` and `cursorReveal` next door are arithmetic.
 *
 * # Why the draft carries identity
 *
 * Rows render through Solid's `<Index>` (positional), so a recycled row is a
 * real hazard: a refresh can put a different object at the same index, and a
 * draft keyed by index or basename would silently retarget it. The draft
 * therefore carries the exact `{pane, tab, generation, source_id, index}`
 * identity core's `RenameArgs` accepts, and the shell may only keep rendering
 * the editor while `draftMatchesTarget` still agrees with the row it was
 * opened on.
 *
 * # Submit is a decision, not a side effect
 *
 * `editingKey` never dispatches. It answers with the next draft plus, at most,
 * one `InlineRenameCommand` the caller may execute — `submit` for an
 * unmodified Enter, `cancel` for Escape. Once the draft leaves `editing` it is
 * inert, which is the "Enter submits at most once" contract under key repeat,
 * a second press, or an IME commit.
 */
import type { ApiErrorKind, PaneSide } from "../generated/api";
import { fileNameParts } from "./fileNameParts";

/**
 * The captured row an editor was opened on. Mirrors the optional identity
 * fields core's `RenameArgs` accepts, plus the presentation inputs the prefill
 * needs.
 */
export interface RenameTarget {
  index: number;
  generation: number;
  source_id: number;
  pane: PaneSide;
  tab: number;
  /** The row's full name as rendered — the prefill and the accessible label. */
  name: string;
  is_dir: boolean;
}

/** A caret or selection over `text`, in UTF-16 code-unit offsets. */
export interface RenameSelection {
  /** Selection start, always `<= end`. */
  start: number;
  /** Selection end (exclusive). */
  end: number;
  /** The fixed end a Shift+Arrow drags from. */
  anchor: number;
}

export type InlineRenameState = "editing" | "submitting" | "cancelled";

export interface InlineRenameDraft {
  /** The captured row this draft belongs to — never an index or basename. */
  identity: RenameTarget;
  /** The editable full basename, prefilled with the row's name. */
  text: string;
  selection: RenameSelection;
  state: InlineRenameState;
  /** The name the one permitted submit carried, or `null` before it. */
  submittedText: string | null;
}

/** The caller-visible intent one keypress produced, if any. */
export type InlineRenameCommand =
  | { kind: "submit"; name: string }
  | { kind: "cancel" };

/** What the panel should do with a key the editor did not consume. */
export type InlineRenameKeyOwner =
  | { kind: "text" }
  | { kind: "command"; id: string };

export interface InlineRenameKeyOutcome {
  draft: InlineRenameDraft;
  /** `null` for text editing; at most one command per keypress. */
  command: InlineRenameCommand | null;
  /** Whether the editor owns the key (`text`) or it belongs to the shell. */
  key: InlineRenameKeyOwner;
}

/** The subset of `KeyboardEvent` this decision layer needs. */
export interface InlineRenameKey {
  key: string;
  ctrl: boolean;
  shift: boolean;
  meta: boolean;
  /** `KeyboardEvent.isComposing` — a live IME composition. */
  isComposing: boolean;
}

/**
 * The initially selected range: the stem for a file whose name has a later
 * dot, the whole name for a directory, an extensionless name, a name with only
 * a leading dot, or a trailing dot.
 *
 * The split itself is [`fileNameParts`]'s — this only turns it into offsets so
 * the audit's rules live in exactly one place.
 */
export function initialSelection(row: Pick<RenameTarget, "name" | "is_dir">): RenameSelection {
  const { stem } = fileNameParts(row);
  return { start: 0, end: stem.length, anchor: 0 };
}

/** Open an editor on `identity`, prefilled and stem-selected. */
export function createInlineRenameDraft(identity: RenameTarget): InlineRenameDraft {
  return {
    identity,
    text: identity.name,
    selection: initialSelection(identity),
    state: "editing",
    submittedText: null,
  };
}

/**
 * Whether `draft` still belongs to `target`.
 *
 * Every identity field participates. A recycled row can share a basename and
 * an index with the row the editor opened on; it cannot share the listing
 * generation, the source id, the tab and the pane.
 */
export function draftMatchesTarget(draft: InlineRenameDraft, target: RenameTarget): boolean {
  const captured = draft.identity;
  return (
    captured.index === target.index &&
    captured.generation === target.generation &&
    captured.source_id === target.source_id &&
    captured.pane === target.pane &&
    captured.tab === target.tab
  );
}

const CLIPBOARD_CTRL_KEYS = new Set(["a", "c", "x", "v"]);

function clampSelection(selection: RenameSelection, length: number): RenameSelection {
  const anchor = Math.min(Math.max(0, selection.anchor), length);
  const start = Math.min(Math.max(0, selection.start), length);
  const end = Math.min(Math.max(0, selection.end), length);
  return { start, end, anchor };
}

/** The `[start, end)` the input's `setSelectionRange` should use. */
export function selectionRange(draft: InlineRenameDraft): { start: number; end: number } {
  return { start: draft.selection.start, end: draft.selection.end };
}

function replaceSelection(draft: InlineRenameDraft, inserted: string): InlineRenameDraft {
  const { start, end } = draft.selection;
  const text = draft.text.slice(0, start) + inserted + draft.text.slice(end);
  const caret = start + inserted.length;
  return { ...draft, text, selection: { start: caret, end: caret, anchor: caret } };
}

function deleteBackward(draft: InlineRenameDraft): InlineRenameDraft {
  if (draft.selection.start !== draft.selection.end) {
    return replaceSelection(draft, "");
  }
  const caret = draft.selection.start;
  if (caret === 0) {
    return draft;
  }
  const text = draft.text.slice(0, caret - 1) + draft.text.slice(caret);
  return { ...draft, text, selection: { start: caret - 1, end: caret - 1, anchor: caret - 1 } };
}

function deleteForward(draft: InlineRenameDraft): InlineRenameDraft {
  if (draft.selection.start !== draft.selection.end) {
    return replaceSelection(draft, "");
  }
  const caret = draft.selection.start;
  if (caret >= draft.text.length) {
    return draft;
  }
  const text = draft.text.slice(0, caret) + draft.text.slice(caret + 1);
  return { ...draft, text, selection: { start: caret, end: caret, anchor: caret } };
}

/** Move the free end of the selection to `focus`, keeping `anchor` fixed. */
function moveTo(draft: InlineRenameDraft, focus: number, extend: boolean): InlineRenameDraft {
  const length = draft.text.length;
  const clamped = Math.min(Math.max(0, focus), length);
  if (!extend) {
    return { ...draft, selection: { start: clamped, end: clamped, anchor: clamped } };
  }
  const anchor = draft.selection.anchor;
  return {
    ...draft,
    selection: {
      start: Math.min(anchor, clamped),
      end: Math.max(anchor, clamped),
      anchor,
    },
  };
}

function text(draft: InlineRenameDraft): InlineRenameKeyOutcome {
  return { draft, command: null, key: { kind: "text" } };
}

/**
 * Apply one keypress to a draft.
 *
 * The editor owns everything that edits text (typing, Delete/Backspace,
 * arrows, Home/End, and Ctrl+A/C/X/V — all of which must act on the *text*,
 * never on the file selection). Enter submits at most once; Escape cancels.
 * A key the editor does not own is answered with `{kind: "command", id}` so
 * the shell can route it, and the draft is returned untouched.
 */
export function editingKey(
  draft: InlineRenameDraft,
  pressed: InlineRenameKey,
): InlineRenameKeyOutcome {
  // A draft that already left `editing` is inert: no second submit, no late
  // cancel, no text mutation.
  if (draft.state !== "editing") {
    return { draft, command: null, key: { kind: "text" } };
  }

  // An active composition owns the keypress. Enter there confirms a candidate
  // rather than submitting the rename, and nothing may be typed over the
  // composition string.
  if (pressed.isComposing) {
    return text(draft);
  }

  const { key, ctrl, shift, meta } = pressed;
  const modified = ctrl || meta;

  if (key === "Enter") {
    if (modified || shift) {
      // Shift+Enter / Ctrl+Enter are not rename confirmations; the editor
      // consumes them so they cannot reach a file action.
      return text(draft);
    }
    return {
      draft: { ...draft, state: "submitting", submittedText: draft.text },
      command: { kind: "submit", name: draft.text },
      key: { kind: "text" },
    };
  }

  if (key === "Escape") {
    return {
      draft: { ...draft, state: "cancelled" },
      command: { kind: "cancel" },
      key: { kind: "text" },
    };
  }

  if (modified) {
    if (ctrl && !meta && CLIPBOARD_CTRL_KEYS.has(key.toLowerCase())) {
      switch (key.toLowerCase()) {
        case "a":
          return text({
            ...draft,
            selection: { start: 0, end: draft.text.length, anchor: 0 },
          });
        case "v":
          // The paste payload is the browser's; the panel supplies it through
          // `replaceSelection`, which is the only entry point that inserts.
          return text(draft);
        default:
          // Copy and cut only read the text and the existing selection.
          return text(draft);
      }
    }
    // Any other modified chord (Ctrl+R, Ctrl+W, …) is the shell's.
    return { draft, command: null, key: { kind: "command", id: key } };
  }

  switch (key) {
    case "Backspace":
      return text(deleteBackward(draft));
    case "Delete":
      return text(deleteForward(draft));
    case "ArrowLeft":
      return text(moveTo(draft, draft.selection.end - 1, shift));
    case "ArrowRight":
      return text(moveTo(draft, draft.selection.end + 1, shift));
    case "Home":
      return text(moveTo(draft, 0, shift));
    case "End":
      return text(moveTo(draft, draft.text.length, shift));
    default:
      break;
  }

  // A single printable character types over the selection. Named keys are
  // longer than one code unit, so they fall through to the shell.
  if (key.length === 1) {
    return text(replaceSelection(draft, key));
  }
  return { draft, command: null, key: { kind: "command", id: key } };
}

/**
 * Replace the current selection with `inserted` — the panel's paste path.
 *
 * Separate from `editingKey` because the payload is not a key: `Ctrl+V` decides
 * that the paste belongs to the text, and this performs it.
 */
export function pasteIntoDraft(draft: InlineRenameDraft, inserted: string): InlineRenameDraft {
  if (draft.state !== "editing") {
    return draft;
  }
  return replaceSelection(draft, inserted);
}

/** Re-clamp a draft's selection after an external text change. */
export function reconcileSelection(draft: InlineRenameDraft): InlineRenameDraft {
  return { ...draft, selection: clampSelection(draft.selection, draft.text.length) };
}

/**
 * Whether the row rendered at `row` is the one `captured` was opened on.
 *
 * This is the *only* thing that decides which row renders the editor, and it
 * compares the captured listing identity — never the rendered index alone,
 * never the basename, and never anything about marks. A caller cannot pass a
 * selection, so a batch of marked rows is structurally unable to open an
 * editor; a recycled `<Index>` row at the same position in a newer listing
 * fails the generation/source comparison.
 */
export function isRenameRow(captured: RenameTarget, row: RenameTarget): boolean {
  return (
    captured.index === row.index &&
    captured.generation === row.generation &&
    captured.source_id === row.source_id &&
    captured.pane === row.pane &&
    captured.tab === row.tab
  );
}

/** Stable `data-testid`s for the inline editor's input and its error region. */
export function inlineRenameTestId(side: PaneSide): { input: string; error: string } {
  return {
    input: `pane-${side}-inline-rename`,
    error: `pane-${side}-inline-rename-error`,
  };
}

/**
 * The inline copy for a refused or failed rename, or `null` when nothing has
 * gone wrong.
 *
 * The draft is deliberately *not* implied to be gone: an invalid name and a
 * stale target both leave the text on screen, so the copy says what to do
 * rather than reporting a completed edit.
 */
export function expectedRenameError(kind: ApiErrorKind | null): string | null {
  if (kind == null) {
    return null;
  }
  if (typeof kind !== "string") {
    if ("CursorGenerationMismatch" in kind) {
      return "This item is no longer in the pane. Refresh and choose it again; the text is kept here.";
    }
    return "The rename could not be confirmed. The text is kept here — retry or cancel.";
  }
  switch (kind) {
    case "InvalidPath":
      return "That name cannot be used. The text is kept here — edit it or cancel.";
    case "ContextScopeStale":
    case "NothingChosen":
      return "This item is no longer in the pane. Refresh and choose it again; the text is kept here.";
    case "InvalidArguments":
      return "The rename was refused. The text is kept here — edit it or cancel.";
    default:
      return "The rename could not be confirmed. The text is kept here — retry or cancel.";
  }
}
