/**
 * Locations / drive-menu overlay — list from `Query::Locations`.
 * Confirm dispatches `locations.open` with id + target pane, then closes
 * via native `.close()`.
 *
 * Same D8 / IntroOverlay dismiss path as the other shell overlays: Esc,
 * Cancel, and successful open call `.close()`; parent reacts to `onClose`.
 */
import { createResource, createSignal, For, onMount, Show } from "solid-js";

import type { LocationInfo } from "../generated/api";
import type { ExecutedPane } from "../keys/resolver";
import { closeShellDialog } from "./dialog";
import { clampLocationsIndex, loadLocations, openLocation } from "./locations";

export interface LocationsOverlayProps {
  /** Pane that Alt+F1/F2 (or palette fallback) targeted. */
  pane: ExecutedPane;
  /** After a successful open — parent closes + refetches workspace. */
  onConfirm: () => void;
  onCancel: () => void;
}

export function LocationsOverlay(props: LocationsOverlayProps) {
  const [entries] = createResource(loadLocations);
  const [selected, setSelected] = createSignal(0);
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  let dialogRef: HTMLDialogElement | undefined;
  /** Set before `.close()` so the single `onClose` path can tell confirm from cancel. */
  let confirmed = false;

  onMount(() => {
    dialogRef?.showModal();
  });

  function list(): LocationInfo[] {
    return entries() ?? [];
  }

  function highlight(): number {
    return clampLocationsIndex(selected(), list().length);
  }

  function requestClose() {
    closeShellDialog(dialogRef);
  }

  async function pick(id: string) {
    setBusy(true);
    setError(null);
    try {
      await openLocation(id, props.pane);
      confirmed = true;
      requestClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
      setBusy(false);
    }
  }

  function confirmSelected() {
    const items = list();
    if (items.length === 0) return;
    const entry = items[highlight()];
    if (!entry) return;
    void pick(entry.id);
  }

  function onDialogClose() {
    if (confirmed) {
      confirmed = false;
      props.onConfirm();
    } else {
      props.onCancel();
    }
  }

  function onKeyDown(event: KeyboardEvent) {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      setSelected(clampLocationsIndex(highlight() + 1, list().length));
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      setSelected(clampLocationsIndex(highlight() - 1, list().length));
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      event.stopPropagation();
      confirmSelected();
    }
  }

  return (
    <dialog
      ref={dialogRef}
      class="shell-overlay"
      data-testid="locations-overlay"
      data-pane={props.pane}
      aria-label="Locations"
      onClose={onDialogClose}
      onKeyDown={onKeyDown}
    >
      <header class="shell-overlay__header">
        <h2 class="shell-overlay__title">Locations</h2>
        <p class="shell-overlay__hint">
          Open a drive or root into the {props.pane} pane.
        </p>
      </header>
      <div class="shell-overlay__body">
        <Show when={entries.error} fallback={
          <Show when={entries()} fallback={<p class="shell-overlay__loading">Loading…</p>}>
            {(items) => (
              <Show
                when={items().length > 0}
                fallback={<p class="shell-overlay__loading">No locations available.</p>}
              >
                <ul class="shell-overlay__list" role="listbox">
                  <For each={items()}>
                    {(entry, index) => (
                      <li
                        class="shell-overlay__row"
                        classList={{ "shell-overlay__row--active": index() === highlight() }}
                        role="option"
                        aria-selected={index() === highlight()}
                        onClick={() => {
                          setSelected(index());
                          void pick(entry.id);
                        }}
                      >
                        <span class="shell-overlay__row-main">
                          <span class="shell-overlay__row-title">{entry.label}</span>
                          <span class="shell-overlay__row-id">{entry.root}</span>
                        </span>
                        <span class="shell-overlay__row-section">{entry.kind}</span>
                      </li>
                    )}
                  </For>
                </ul>
              </Show>
            )}
          </Show>
        }>
          {(err) => (
            <p class="shell-overlay__error">
              {err() instanceof Error ? err().message : String(err())}
            </p>
          )}
        </Show>
        <Show when={error()}>
          {(text) => <p class="shell-overlay__error">{text()}</p>}
        </Show>
      </div>
      <div class="shell-overlay__actions">
        <button type="button" class="shell-overlay__btn" onClick={() => requestClose()}>
          Cancel
        </button>
        <button
          type="button"
          class="shell-overlay__btn shell-overlay__btn--primary"
          disabled={busy() || list().length === 0}
          onClick={() => confirmSelected()}
        >
          Open
        </button>
      </div>
    </dialog>
  );
}
