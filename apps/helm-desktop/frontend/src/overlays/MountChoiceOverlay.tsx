/**
 * "Choose a mounted location" — the one modal step for an ambiguous endpoint
 * (N19).
 *
 * One centered, viewport-bounded layer with a dim backdrop and trapped focus,
 * per NETWORKING's enumerated correction for the modal screens. Only the
 * selected instance is opened or disconnected; the sibling mount is left
 * exactly as it was.
 */
import { createSignal, For, onMount, Show } from "solid-js";

import type { CatalogueMount, PaneSide } from "../generated/api";
import { PHOSPHOR_VIEWBOX, phosphorPaths } from "../icons/phosphor";
import { coreCommands } from "../coreCommandGateway";
import { closeShellDialog } from "./dialog";
import { createMountChoice, mountChoiceOptions } from "./mountChoice";

export interface MountChoiceOverlayProps {
  /** Human-facing name of the endpoint being opened. */
  title: string;
  /** The endpoint's canonical address, for orientation. */
  address: string;
  candidates: CatalogueMount[];
  pane: PaneSide;
  /** The row that asked; focus returns to it on every exit path. */
  returnFocus: () => void;
  onOpened: () => void;
  onClose: () => void;
}

export function MountChoiceOverlay(props: MountChoiceOverlayProps) {
  const options = () => mountChoiceOptions(props.candidates);
  const [selected, setSelected] = createSignal<string | null>(props.candidates[0]?.location_id ?? null);
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  let dialogRef: HTMLDialogElement | undefined;
  // Open only. Disconnecting a specific mount is the row menu's job (it names
  // each mount); this step exists to answer "which one do you mean?".
  const choice = createMountChoice({ pane: props.pane, commandGateway: coreCommands });

  const chosen = () => props.candidates.find((mount) => mount.location_id === selected()) ?? null;

  function requestClose(): void {
    closeShellDialog(dialogRef);
  }

  function focusables(): HTMLElement[] {
    return Array.from(
      dialogRef?.querySelectorAll<HTMLElement>(
        'button:not(:disabled), input:not(:disabled), [tabindex]:not([tabindex="-1"])',
      ) ?? [],
    ).filter((element) => element.getClientRects().length > 0);
  }

  function onKeyDown(event: KeyboardEvent): void {
    event.stopPropagation();
    if (event.key === "Escape") {
      event.preventDefault();
      requestClose();
      return;
    }
    // A native modal already blocks the page behind it; this keeps Tab from
    // escaping the dialog's own ends.
    if (event.key === "Tab") {
      const targets = focusables();
      if (targets.length === 0) return;
      const first = targets[0]!;
      const last = targets[targets.length - 1]!;
      if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      } else if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      }
    }
  }

  function act(run: (mount: CatalogueMount) => Promise<void>, after: () => void): void {
    const mount = chosen();
    if (mount == null || busy()) return;
    setBusy(true);
    setError(null);
    void run(mount)
      .then(() => { after(); requestClose(); })
      .catch((err: unknown) => setError(err instanceof Error ? err.message : String(err)))
      .finally(() => setBusy(false));
  }

  onMount(() => {
    dialogRef?.showModal();
    dialogRef?.querySelector<HTMLInputElement>('input[type="radio"]:checked')?.focus();
  });

  return (
    <dialog
      ref={dialogRef}
      class="mount-choice"
      data-testid="mount-choice-overlay"
      aria-label="Choose a mounted location"
      onKeyDown={onKeyDown}
      onClose={() => { props.returnFocus(); props.onClose(); }}
    >
      <header class="mount-choice__header">
        <svg class="mount-choice__glyph" viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true">
          <path d={phosphorPaths.provLocal} />
        </svg>
        <span class="mount-choice__heading">
          <h2 class="mount-choice__title">Choose a mounted location</h2>
          <p class="mount-choice__address">{props.address}</p>
        </span>
        <button
          type="button"
          class="mount-choice__close"
          data-testid="mount-choice-close"
          aria-label="Close"
          onClick={requestClose}
        >
          <svg viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true">
            <path d={phosphorPaths.close} />
          </svg>
        </button>
      </header>
      <p class="mount-choice__hint">This share is mounted more than once. Choose where to open it.</p>
      <ul class="mount-choice__list" aria-label={`${props.title} mounts`}>
        <For each={options()}>
          {(option) => (
            <li class="mount-choice__option">
              <label>
                <input
                  type="radio"
                  name="mount-choice"
                  value={option.id}
                  checked={selected() === option.id}
                  onChange={() => setSelected(option.id)}
                />
                <span class="mount-choice__option-main">
                  <span class="mount-choice__option-label">{option.label}</span>
                  <span class="mount-choice__option-detail">{option.detail}</span>
                </span>
                <Show when={!option.disconnectSupported}>
                  <span class="mount-choice__option-note">
                    {option.disconnectReason ?? "Disconnect is unavailable."}
                  </span>
                </Show>
              </label>
            </li>
          )}
        </For>
      </ul>
      <Show when={error()}>{(text) => <p class="mount-choice__error" role="alert">{text()}</p>}</Show>
      <div class="mount-choice__actions">
        <button type="button" class="shell-overlay__btn" onClick={requestClose}>Cancel</button>
        <button
          type="button"
          class="shell-overlay__btn shell-overlay__btn--primary"
          data-testid="mount-choice-open"
          disabled={busy() || chosen() == null}
          onClick={() => act((mount) => choice.open(mount), () => props.onOpened())}
        >
          Open in {props.pane} pane
        </button>
      </div>
    </dialog>
  );
}
