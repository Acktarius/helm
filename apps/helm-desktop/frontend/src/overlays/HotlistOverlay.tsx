/**
 * Hotlist picker — list `Query::Hotlist`, add current, go by name.
 * Opened for Ctrl+D (`hotlist.go` needsHotlist), not via NamePrompt.
 *
 * Dismisses via native `HTMLDialogElement.close()` (D8 / IntroOverlay): Esc,
 * Cancel, and successful Go all call `.close()`; parent reacts to `onClose`.
 */
import { createResource, createSignal, For, onMount, Show } from "solid-js";

import type { HotlistEntry } from "../generated/api";
import { closeShellDialog } from "./dialog";
import {
  addCurrentToHotlist,
  clampHotlistIndex,
  goToHotlistEntry,
  loadHotlist,
} from "./hotlist";

export interface HotlistOverlayProps {
  /** After a successful go — parent closes + refetches workspace. */
  onConfirm: () => void;
  onCancel: () => void;
}

export function HotlistOverlay(props: HotlistOverlayProps) {
  const [entries, { mutate }] = createResource(loadHotlist);
  const [selected, setSelected] = createSignal(0);
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  let dialogRef: HTMLDialogElement | undefined;
  /** Set before `.close()` so the single `onClose` path can tell confirm from cancel. */
  let confirmed = false;

  onMount(() => {
    dialogRef?.showModal();
  });

  function list(): HotlistEntry[] {
    return entries() ?? [];
  }

  function highlight(): number {
    return clampHotlistIndex(selected(), list().length);
  }

  function requestClose() {
    closeShellDialog(dialogRef);
  }

  async function addCurrent() {
    setBusy(true);
    setError(null);
    try {
      const refreshed = await addCurrentToHotlist();
      mutate(refreshed);
      // Highlight the last entry — typically the one just added.
      setSelected(Math.max(0, refreshed.length - 1));
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  }

  async function go(name: string) {
    setBusy(true);
    setError(null);
    try {
      await goToHotlistEntry(name);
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
    void go(entry.name);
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
      setSelected(clampHotlistIndex(highlight() + 1, list().length));
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      setSelected(clampHotlistIndex(highlight() - 1, list().length));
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
      aria-label="Favorites"
      onClose={onDialogClose}
      onKeyDown={onKeyDown}
    >
      <header class="shell-overlay__header">
        <h2 class="shell-overlay__title">Favorites</h2>
        <p class="shell-overlay__hint">Add the current folder, or jump to a saved one.</p>
      </header>
      <div class="shell-overlay__body">
        <Show when={entries.error} fallback={
          <Show when={entries()} fallback={<p class="shell-overlay__loading">Loading…</p>}>
            {(items) => (
              <Show
                when={items().length > 0}
                fallback={<p class="shell-overlay__loading">No favorites yet — add the current folder.</p>}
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
                          void go(entry.name);
                        }}
                      >
                        <span class="shell-overlay__row-main">
                          <span class="shell-overlay__row-title">{entry.name}</span>
                          <span class="shell-overlay__row-id">{entry.path}</span>
                        </span>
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
        <button
          type="button"
          class="shell-overlay__btn"
          disabled={busy()}
          onClick={() => void addCurrent()}
        >
          Add current
        </button>
        <button type="button" class="shell-overlay__btn" onClick={() => requestClose()}>
          Cancel
        </button>
        <button
          type="button"
          class="shell-overlay__btn shell-overlay__btn--primary"
          disabled={busy() || list().length === 0}
          onClick={() => confirmSelected()}
        >
          Go
        </button>
      </div>
    </dialog>
  );
}
