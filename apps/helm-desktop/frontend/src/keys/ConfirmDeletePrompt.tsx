/**
 * The permanent-delete / trash confirmation prompt — DOM glue only, shared by
 * both `file.delete_permanent` and `file.trash` (`confirmableDeleteCommand`).
 *
 * Every decision this prompt makes lives in `keys/confirmDelete.ts` (which
 * `vitest` can test — this file it cannot: the suite is `environment: "node"`),
 * including which of the two commands' wording to show
 * (`confirmDeleteWording`, keyed on `props.request.commandId`). What is here
 * is the dialog itself and its keyboard wiring.
 *
 * # Keyboard-first, because that is how the user got here
 *
 * The chord that raises this prompt is a keyboard chord, so a prompt that
 * could only be clicked would be worse than the dead chord it replaces. A
 * native `<dialog>` opened with `showModal()` gives Esc, a focus trap and
 * top-layer stacking without hand-rolling any of them (same D8 reasoning as
 * `IntroOverlay` / the other shell overlays), and:
 *
 * - **Enter** confirms, **Esc** (native `cancel` → `close`) dismisses, and the
 *   dialog takes focus on mount so both work with no pointer and no Tab.
 * - Focus lands on the dialog element itself, not on a button: a focused
 *   button would make Enter *also* fire that button's native activation, so
 *   "Enter" would mean two different things depending on where focus had got
 *   to. For the same reason the Enter handler steps aside when a button really
 *   is focused (a Tab-and-Enter user), leaving the native activation to speak.
 * - The scrolling target region is a Tab stop, so the arrow keys can reach the
 *   rest of a long list. Chords are suppressed while this is open
 *   (`overlays/suppress.ts`), so those arrows cannot also drive the panes.
 *
 * # What it shows
 *
 * `target` is core's own display form — one or more paths, comma-joined — and
 * it is rendered **whole**, never abridged. A destructive prompt that elides
 * part of what it is about to delete is showing the user something that is not
 * true, and a count derived by splitting the joined string would be a second
 * such claim: a file name may itself contain ", ", so the wire form cannot be
 * counted reliably. Long lists scroll instead. `reason`, when core sent one,
 * gets the same whole-and-unelided treatment — it is what makes a `file.trash`
 * prompt honest about a target the OS trash could not take (ADR-0029).
 */
import { onMount, Show } from "solid-js";

import { closeShellDialog } from "../overlays/dialog";
import {
  confirmDeleteReasonText,
  confirmDeleteTargetText,
  confirmDeleteWording,
  openConfirmDeletePrompt,
  type ConfirmDeleteRequest,
} from "./confirmDelete";

export interface ConfirmDeletePromptProps {
  request: ConfirmDeleteRequest;
  /** Confirmed — the shell re-issues the same delete (`ConfirmDeleteGate`). */
  onAccept: () => void;
  /** Dismissed — nothing is dispatched at all. */
  onDismiss: () => void;
}

export function ConfirmDeletePrompt(props: ConfirmDeletePromptProps) {
  let dialogRef: HTMLDialogElement | undefined;
  /** Set before `.close()` so the single `onClose` path can tell an
   *  acceptance from a dismissal — same idiom as `LocationsOverlay`. */
  let accepted = false;
  /** True from the first Enter/click onward: `close()` fires its `close`
   *  event asynchronously, so a second Enter can still reach this handler
   *  after the first has decided. One prompt, one answer. */
  let answered = false;

  onMount(() => {
    // Modal *and* focused, as one tested decision (`confirmDelete.ts`) rather
    // than two lines here that `environment: "node"` cannot see. Focus is
    // explicit, not left to the UA's "first focusable descendant" rule — that
    // would put it on a button and give Enter two meanings.
    openConfirmDeletePrompt(dialogRef);
  });

  function answer(accept: boolean) {
    if (answered) return;
    answered = true;
    accepted = accept;
    closeShellDialog(dialogRef);
  }

  function onDialogClose() {
    // Esc closes the dialog without going through `answer` — the native
    // cancel path is a dismissal, and must dispatch nothing.
    if (accepted) {
      props.onAccept();
    } else {
      props.onDismiss();
    }
  }

  function onKeyDown(event: KeyboardEvent) {
    if (event.key !== "Enter") {
      return;
    }
    // A focused button owns its own Enter (native activation) — see header.
    if (event.target instanceof HTMLButtonElement) {
      return;
    }
    event.preventDefault();
    event.stopPropagation();
    answer(true);
  }

  // Keyed on the command id, not the target/reason — see `confirmDelete.ts`'s
  // `confirmDeleteWording` for why. Solid derives this per render off
  // `props.request`, same as `confirmDeleteTargetText` below.
  const wording = () => confirmDeleteWording(props.request.commandId);

  return (
    <dialog
      ref={dialogRef}
      class="shell-overlay"
      data-testid="confirm-delete-prompt"
      tabIndex={-1}
      aria-label={wording().title}
      onClose={onDialogClose}
      onKeyDown={onKeyDown}
    >
      <header class="shell-overlay__header">
        <h2 class="shell-overlay__title">{wording().title}</h2>
        <p class="confirm-delete__warning">{wording().warning}</p>
        <p class="shell-overlay__hint">Enter to delete, Esc to cancel.</p>
      </header>
      <div
        class="shell-overlay__body"
        tabIndex={0}
        aria-label="What would be deleted"
      >
        <p class="confirm-delete__targets" data-testid="confirm-delete-target">
          {confirmDeleteTargetText(props.request.target)}
        </p>
        {/* Core's own explanation of the refusal — shown whole, exactly like
            `target` above. This is what makes a `file.trash` prompt honest
            when core's fallback would permanently delete some of the named
            paths (ADR-0029). */}
        <Show when={confirmDeleteReasonText(props.request.commandId, props.request.reason)}>
          {(reason) => (
            <p class="confirm-delete__reason" data-testid="confirm-delete-reason">
              {reason()}
            </p>
          )}
        </Show>
      </div>
      {/* Both buttons carry a `data-testid` for the same reason the prompt
          and its target do (group 7): `e2e/config-ui-delete.spec.ts` has to be
          able to *dismiss* this prompt, and the keyboard route it would
          otherwise use — Esc — is a native `<dialog>` cancel, i.e. a default
          action no synthetic event can trigger (see that spec's header). */}
      <div class="shell-overlay__actions">
        <button
          type="button"
          class="shell-overlay__btn"
          data-testid="confirm-delete-cancel"
          onClick={() => answer(false)}
        >
          Cancel
        </button>
        <button
          type="button"
          class="shell-overlay__btn shell-overlay__btn--primary"
          data-testid="confirm-delete-accept"
          onClick={() => answer(true)}
        >
          Delete
        </button>
      </div>
    </dialog>
  );
}
