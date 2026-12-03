/**
 * Command palette overlay — fuzzy list from `Query::Commands`, execute on
 * confirm. Rows show title, category and shortcut; the dot-id stays
 * searchable (core matches ids first) but is not shown (UX-16). Native `<dialog>` (same D8 pattern as `IntroOverlay`): every
 * dismiss path calls `.close()`; the parent reacts to `onClose`.
 */
import { createResource, createSignal, For, onMount, Show } from "solid-js";

import type { CommandInfo } from "../generated/api";
import { pickerBindings } from "./pickerHint";
import { closeShellDialog } from "./dialog";
import {
  clampPaletteIndex,
  formatPaletteBindings,
  loadPaletteCommands,
  recordPaletteUse,
} from "./palette";

export interface PaletteOverlayProps {
  initialQuery?: string;
  /** After a successful confirm — parent closes + may refetch / route overlays. */
  onConfirm: (id: string) => void;
  /** Esc / Cancel — no execute. */
  onCancel: () => void;
}

export function PaletteOverlay(props: PaletteOverlayProps) {
  const [filter, setFilter] = createSignal(props.initialQuery ?? "");
  const [selected, setSelected] = createSignal(0);
  const [commands] = createResource(filter, loadPaletteCommands);
  let dialogRef: HTMLDialogElement | undefined;
  let inputRef: HTMLInputElement | undefined;
  /** Set before `.close()` so the single `onClose` path can tell confirm from cancel. */
  let confirmedId: string | null = null;

  onMount(() => {
    dialogRef?.showModal();
    inputRef?.focus();
  });

  function list(): CommandInfo[] {
    return commands() ?? [];
  }

  function highlight(): number {
    return clampPaletteIndex(selected(), list().length);
  }

  function requestClose() {
    closeShellDialog(dialogRef);
  }

  function confirmAt(index: number) {
    const items = list();
    if (items.length === 0) return;
    const command = items[clampPaletteIndex(index, items.length)];
    if (!command) return;
    confirmedId = command.id;
    requestClose();
  }

  function confirm() {
    confirmAt(highlight());
  }

  /** Native Esc already closes the dialog (cancel→close); do not preventDefault. */
  function onDialogClose() {
    const id = confirmedId;
    confirmedId = null;
    if (id != null) {
      recordPaletteUse(id);
      props.onConfirm(id);
    } else {
      props.onCancel();
    }
  }

  function onKeyDown(event: KeyboardEvent) {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      setSelected(clampPaletteIndex(highlight() + 1, list().length));
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      setSelected(clampPaletteIndex(highlight() - 1, list().length));
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      event.stopPropagation();
      confirm();
    }
  }

  return (
    <dialog
      ref={dialogRef}
      class="shell-overlay"
      aria-label="Command palette"
      onClose={onDialogClose}
      onKeyDown={onKeyDown}
    >
      <header class="shell-overlay__header">
        <h2 class="shell-overlay__title">Commands</h2>
        <input
          ref={inputRef}
          class="shell-overlay__filter"
          type="text"
          placeholder="Filter commands…"
          value={filter()}
          onInput={(e) => {
            setFilter(e.currentTarget.value);
            setSelected(0);
          }}
          autocomplete="off"
          spellcheck={false}
        />
      </header>
      <div class="shell-overlay__body">
        <Show when={commands.error} fallback={
          <Show when={commands()} fallback={<p class="shell-overlay__loading">Loading…</p>}>
            {(items) => (
              <Show
                when={items().length > 0}
                fallback={<p class="shell-overlay__loading">No matching commands</p>}
              >
                <ul class="shell-overlay__list" role="listbox">
                  <For each={items()}>
                    {(command, index) => (
                      <li
                        class="shell-overlay__row"
                        classList={{ "shell-overlay__row--active": index() === highlight() }}
                        role="option"
                        aria-selected={index() === highlight()}
                        data-command-category={command.category}
                        onClick={() => {
                          setSelected(index());
                          confirmAt(index());
                        }}
                      >
                        <span class="shell-overlay__row-main">
                          <span class="shell-overlay__row-title">{command.title}</span>
                          <span class="shell-overlay__row-id shell-overlay__row-category">
                            {command.category}
                          </span>
                        </span>
                        <span class="shell-overlay__row-meta">
                          {formatPaletteBindings(command.id === "hotlist.go" ? pickerBindings(command) : command.bindings)}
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
      </div>
      <div class="shell-overlay__actions">
        <button type="button" class="shell-overlay__btn" onClick={() => requestClose()}>
          Cancel
        </button>
        <button
          type="button"
          class="shell-overlay__btn shell-overlay__btn--primary"
          onClick={() => confirm()}
        >
          Run
        </button>
      </div>
    </dialog>
  );
}
