/**
 * The permanent-delete confirmation prompt's whole decision logic (tasks
 * 7.1-7.3).
 *
 * # The shell renders; core keeps the policy
 *
 * > When a permanent delete is refused for want of confirmation, the shell
 * > SHALL present a prompt naming what would be deleted, and on acceptance
 * > SHALL re-issue the same delete as confirmed.
 * > *(specs/desktop-config-ui/spec.md)*
 *
 * Nothing here reads `[safety] confirm_permanent_delete`. The shell dispatches
 * `file.delete_permanent` exactly as the chord binds it — no args at all, which
 * core reads as unconfirmed — and a prompt exists only because core answered
 * with the typed `ConfirmationRequired` refusal
 * ({@link confirmationRequiredTarget}, matching on `ApiErrorKind`, never on the
 * message text). With the setting off core stops refusing and there is no
 * prompt to reach: the "no prompt when it is off" behaviour is core's, not a
 * flag this file consults.
 *
 * # Why acceptance re-issues the same command id
 *
 * `DeletePermanentArgs` carries `confirmed` and nothing else, and denies
 * unknown fields — confirmation is deliberately not a target list, so a
 * confirmed re-dispatch deletes whatever core resolves *at that moment*
 * (`chosen_paths()`: the selection, or the cursor when nothing is selected).
 * The shell cannot pin the targets on the wire, and it cannot honestly
 * re-derive them either — a selection can extend past any listing window the
 * shell has read, so a shell-side comparison could agree while the real chosen
 * set differed.
 *
 * # What is actually guarded, and what is not
 *
 * The gate therefore does not verify the targets; it refuses the confirmation
 * whenever it has seen anything that could have moved them. Deleting something
 * other than what the prompt named is a serious defect; refusing a stale
 * confirmation costs one keypress. Three witnesses:
 *
 * 1. **User input.** While the prompt is open, workspace chords do not reach
 *    the resolver (`keys/keyboardRoute.ts` derives that suppression from
 *    {@link ConfirmDeleteGate.pending}), and the panes carry no mouse
 *    affordances — so no user input can move the cursor or the selection.
 * 2. **Commands.** One prompt exists at a time, and a command that executes
 *    after a delete was dispatched can still land after core named its targets
 *    (`onKeyDown` is async and keypresses overlap: an ArrowDown issued just
 *    before can complete just after). Each prompt remembers the
 *    {@link ConfirmDeleteGate.mark} taken **before** its delete was dispatched,
 *    and any execution since ({@link ConfirmDeleteGate.noteExecution})
 *    disqualifies it — at raise time and again at accept time.
 * 3. **Listing changes.** A watch rescan can re-point the chosen set with **no
 *    command executing at all** (see the hazard below), so a listing
 *    invalidation for the tab a delete would resolve in
 *    ({@link ConfirmDeleteGate.noteListingInvalidated}) disqualifies it the
 *    same way. Scoped to that tab: any-tab invalidation would let a busy
 *    background pane make the chord unusable again, which is the defect this
 *    group exists to fix.
 *
 * ## The hazard these witnesses only narrow — they do not close it
 *
 * Core's listing ids alias across a rescan, and nothing in this shell can
 * detect that directly:
 *
 * - `helm_core::listing::EntryId` (`crates/helm-core/src/listing.rs:52`) is a
 *   bare slot index with no generation tag.
 * - `Session::rescan` (`crates/helm-core/src/session.rs:1305`) rebuilds the
 *   table without preserving ids; `session.rs:740` documents the aliasing
 *   hazard verbatim.
 * - The reconciliation that clears a stale cursor/selection,
 *   `Tab::sync_enumeration_epoch` (`workspace/tab.rs:283`), is **lazy** —
 *   reached only via `Workspace::active_tab_mut` (`workspace/cursor.rs:79`),
 *   i.e. from cursor/selection/navigation command bodies — while
 *   `Workspace::chosen_paths` (`workspace/commands.rs:547`) takes `&self` and
 *   reads the unreconciled tab.
 *
 * So a rescan landing under an open prompt can leave stale ids pointing at
 * unrelated rows, and a confirmed delete would then remove those. This is a
 * pre-existing core defect, tracked as Forge finding **F60** (blocker) against
 * `phase-7-ii-config-ui`, and it is the case ADR-0011 already legislates:
 * "`EntryId` stability is scoped to one enumeration; holders reconcile by
 * epoch" — `chosen_paths` is such a holder and does not. The fix is core's,
 * not this module's.
 *
 * **F60 is fixed on the `fix/f60-stale-entry-ids` branch** (openspec change
 * `fix-stale-entry-id-targets`), which is not an ancestor of this one — so
 * everything above describes core as it stands *here*. Whichever branch merges
 * second should reduce this section to a pointer at that change: the fix is not
 * the `&mut self` this comment predicted, but a read-only epoch comparison
 * performed under the listing's own table lock, so the shell-side narrowing
 * below stops being the only thing standing between a confirmed delete and an
 * aliased target. Witness 3 above turns the common shapes of it into a
 * refusal — a rescan raises `ListingInvalidated` for the tab — but it is a
 * *narrowing*, not a proof: the shell learns of the rescan asynchronously, so
 * an invalidation still in flight when the user presses Enter is not caught.
 * Do not read this file as a guarantee that the confirmed delete can only ever
 * remove what the prompt named. Ordinary patches are safe by construction:
 * non-rescan batches preserve surviving ids (`session.rs:1258`), so an
 * externally deleted target simply drops out of the chosen set — a subset of
 * what was named, never a substitute.
 */
import type { ApiError } from "../generated/api";

/** An open prompt: the command core refused, and what it named. */
export interface ConfirmDeleteRequest {
  /** The command id to re-issue verbatim — never a rewritten one. */
  commandId: string;
  /** Core's own display form of what would be deleted: one or more paths,
   *  comma-joined. Shown whole; see {@link confirmDeleteTargetText}. */
  target: string;
}

/**
 * What the shell had observed at the moment a delete was dispatched.
 *
 * Not a clock: only *changes* to these counts matter, as "something that could
 * have moved the chosen set happened since".
 */
export interface ChosenSetMark {
  /** The tab the delete would resolve in, or `null` when the shell could not
   *  say — an unknown tab counts every invalidation, failing safe. */
  readonly tab: number | null;
  readonly executions: number;
  readonly invalidations: number;
}

/**
 * `true` for the one command whose confirmation this prompt is about.
 *
 * Keyed on the id as well as on the error kind: `ConfirmationRequired` has a
 * single producer today (`workspace/commands.rs:186`), but a second one would
 * otherwise inherit a prompt that says "Delete permanently?" and a re-dispatch
 * of `{confirmed: true}` into a schema that denies unknown fields.
 */
export function confirmableDeleteCommand(id: string): boolean {
  return id === "file.delete_permanent";
}

/**
 * Core's target when `err` is the typed `ConfirmationRequired` refusal, else
 * `null`.
 *
 * Matched on `ApiErrorKind`, so an unrelated failure whose text happens to
 * mention confirmation can never raise a delete prompt. A refusal of the right
 * kind that names nothing — absent or empty — is declined too: a prompt that
 * cannot say what it would delete has no business asking.
 */
export function confirmationRequiredTarget(err: unknown): string | null {
  if (typeof err !== "object" || err === null || !("api" in err)) {
    return null;
  }
  const api = (err as { api: unknown }).api;
  if (typeof api !== "object" || api === null || !("kind" in api)) {
    return null;
  }
  const { kind, target } = api as ApiError;
  if (kind !== "ConfirmationRequired") {
    return null;
  }
  return typeof target === "string" && target.length > 0 ? target : null;
}

/**
 * Args for the confirmed re-dispatch.
 *
 * `confirmed` alone: `DeletePermanentArgs` denies unknown fields, and adding
 * anything here would be the shell inventing wire shape.
 */
export function confirmedDeleteArgs(): { confirmed: true } {
  return { confirmed: true };
}

/**
 * The text the prompt puts on screen for `target` — the whole thing.
 *
 * A destructive prompt that elides part of what it is about to delete shows
 * the user something untrue, and the abridgement cannot be repaired with a
 * count: the wire carries one `String`, and a file name may itself contain
 * ", ", so a count derived by splitting it would be a second false claim. Long
 * lists scroll instead (`.confirm-delete__targets` inside the overlay body).
 *
 * Identity today, deliberately: it exists so that "what is shown" is a decision
 * this suite can hold, rather than an expression inside a `.tsx` that
 * `environment: "node"` cannot render.
 */
export function confirmDeleteTargetText(target: string): string {
  return target;
}

/** The part of `HTMLDialogElement` the prompt drives — structural, so this
 *  stays testable without a DOM. */
export interface ConfirmDeleteDialog {
  showModal: () => void;
  focus: () => void;
}

/**
 * Show the prompt and give it focus.
 *
 * Both halves matter and both live here rather than in the component: the user
 * reached this prompt with the keyboard, so a modal that appears without focus
 * is one they cannot answer without a mouse.
 */
export function openConfirmDeletePrompt(dialog: ConfirmDeleteDialog | undefined | null): void {
  if (!dialog) return;
  dialog.showModal();
  dialog.focus();
}

/** Callbacks the gate reports through — solid signals in `main.tsx`, plain
 *  recorders in tests. */
export interface ConfirmDeleteCallbacks {
  /** The prompt to show, or `null` to close it. Synchronous: the prompt is
   *  never derived from the round trip it triggers. */
  onPromptChange: (request: ConfirmDeleteRequest | null) => void;
  /** A reason to show, or `null` to clear one. */
  onError: (message: string | null) => void;
  /** A confirmed delete really landed — run the shell's ordinary
   *  post-execute routing for `commandId`. */
  onDeleted: (commandId: string) => void;
}

/** What a confirmation is refused with when the chosen set may have moved. */
function staleMessage(target: string): string {
  return (
    `Permanent delete of ${target} was not confirmed: the listing changed, ` +
    `so this may no longer be what would be deleted. Press permanent delete again.`
  );
}

/** …and when one prompt is already asking. Silence here reads as a frozen
 *  window: the keypress round-tripped to core and produced nothing. */
function alreadyAskingMessage(target: string): string {
  return `Already asking whether to permanently delete ${target}.`;
}

/** …and when the previous confirmation is still being carried out. */
function stillDeletingMessage(): string {
  return "A confirmed permanent delete is still running — wait for it, then try again.";
}

/**
 * Holds at most one permanent-delete confirmation, and is the only thing that
 * re-issues one.
 *
 * A tiny class rather than free functions for the same reason `ChordResolver`
 * is one: "which prompt is open, and what has happened since" is state, and
 * making it explicit is what stops it becoming two module-level variables that
 * disagree.
 */
export class ConfirmDeleteGate {
  /** Command executions the shell has observed. */
  #executions = 0;
  /** Listing invalidations, per tab, plus the total for an unknown tab. */
  readonly #invalidations = new Map<number, number>();
  #invalidationsTotal = 0;
  #open: ConfirmDeleteRequest | null = null;
  /** The mark taken before the open prompt's delete was dispatched. */
  #openMark: ChosenSetMark | null = null;
  /** An accepted prompt whose re-dispatch has not come back yet. */
  #accepting = false;

  constructor(
    /** The shell's ordinary `execute` — the same one a chord uses. */
    private readonly execute: (
      id: string,
      args?: Record<string, unknown>,
    ) => Promise<unknown>,
    private readonly callbacks: ConfirmDeleteCallbacks,
  ) {}

  /**
   * Take the witness values to attach to a dispatch about to be issued, for a
   * delete that would resolve in `tab` (`null` when the shell cannot say).
   * Cheap: callers take one per keypress.
   */
  mark(tab: number | null): ChosenSetMark {
    return {
      tab,
      executions: this.#executions,
      invalidations: this.#invalidationsFor(tab),
    };
  }

  /** Record that some command execution landed — it may have moved the
   *  cursor or the selection, and so what a delete would resolve to. */
  noteExecution(): void {
    this.#executions += 1;
  }

  /**
   * Record that `tab`'s listing was invalidated.
   *
   * The shell's only witness of a rescan, which can re-point the chosen set
   * with no command executing — see this module's header.
   */
  noteListingInvalidated(tab: number): void {
    this.#invalidations.set(tab, (this.#invalidations.get(tab) ?? 0) + 1);
    this.#invalidationsTotal += 1;
  }

  /** The open prompt, or `null`. Synchronous — the shell binds both its
   *  rendering and its chord suppression to this. */
  pending(): ConfirmDeleteRequest | null {
    return this.#open;
  }

  /**
   * Raise a prompt for a refusal whose delete was dispatched at `mark`.
   * Answers whether it was raised; every refusal to raise says why.
   */
  request(request: ConfirmDeleteRequest, mark: ChosenSetMark): boolean {
    if (this.#open !== null) {
      // A second refusal must not replace what the open prompt names.
      this.callbacks.onError(alreadyAskingMessage(this.#open.target));
      return false;
    }
    if (this.#accepting) {
      this.callbacks.onError(stillDeletingMessage());
      return false;
    }
    if (this.#moved(mark)) {
      this.callbacks.onError(staleMessage(request.target));
      return false;
    }
    this.#open = request;
    this.#openMark = mark;
    this.callbacks.onError(null);
    this.callbacks.onPromptChange(request);
    return true;
  }

  /** Escape / Cancel: close, having dispatched nothing. */
  dismiss(): void {
    if (this.#open === null) return;
    this.#open = null;
    this.#openMark = null;
    this.callbacks.onPromptChange(null);
  }

  /**
   * Enter / Delete: re-issue the very command core refused, confirmed.
   *
   * Closes the prompt synchronously before dispatching, so a second Enter on a
   * slow round trip cannot queue a second permanent delete.
   */
  async accept(): Promise<void> {
    const request = this.#open;
    const mark = this.#openMark;
    if (request === null || mark === null || this.#accepting) return;

    if (this.#moved(mark)) {
      this.#close();
      this.callbacks.onError(staleMessage(request.target));
      return;
    }

    this.#accepting = true;
    this.#close();
    this.callbacks.onError(null);
    try {
      await this.execute(request.commandId, confirmedDeleteArgs());
      this.callbacks.onDeleted(request.commandId);
    } catch (err) {
      this.callbacks.onError(err instanceof Error ? err.message : String(err));
    } finally {
      this.#accepting = false;
    }
  }

  /** Whether anything the gate can witness has happened since `mark`. */
  #moved(mark: ChosenSetMark): boolean {
    return (
      mark.executions !== this.#executions ||
      mark.invalidations !== this.#invalidationsFor(mark.tab)
    );
  }

  /** An unknown tab counts every invalidation — failing safe, not open. */
  #invalidationsFor(tab: number | null): number {
    return tab === null ? this.#invalidationsTotal : (this.#invalidations.get(tab) ?? 0);
  }

  #close(): void {
    this.#open = null;
    this.#openMark = null;
    this.callbacks.onPromptChange(null);
  }
}
