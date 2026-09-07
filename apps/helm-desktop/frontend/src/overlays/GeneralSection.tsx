/**
 * General section of the Config UI (tasks 6.2 + 6.3): how the panel lists a
 * directory, how careful a permanent delete or a trash is, and — when
 * something went wrong at startup — why.
 *
 * Logic lives in `./general.ts` and `./diagnostics.ts` (and under them
 * `./setting-controls.ts`), all unit tested; this file is DOM glue only, the
 * same split every other section in this directory uses.
 *
 * # Keyboard-first
 *
 * The two booleans are native `<input type="checkbox">`es — Tab stops for
 * free, toggled with Space, with a `<label>` wrapping each so the hit target
 * is the whole row for a mouse. The two sort pickers are the same
 * `role="listbox"` idiom as every other list in this shell.
 *
 * # Why the config-load diagnostics are *also* here
 *
 * They are on the statusbar too (`main.tsx`), which is where a user actually
 * notices them — see `./diagnostics.ts`'s header for that argument. This
 * section is the place someone who *is* looking can see all five stores at
 * once, including the queue, whose statusbar line is fed by `QueueStatus`.
 * Nothing is rendered at all when every store loaded cleanly: an empty
 * "Errors:" box is noise, and the spec requires a healthy start to report
 * nothing.
 */
import { createSignal, For, onMount, Show } from "solid-js";

import type { SortDirection, SortKey } from "../generated/api";
import { configProblems, loadConfigDiagnostics, type ConfigProblem } from "./diagnostics";
import {
  createConfirmDeleteController,
  createConfirmTrashController,
  createFnBarHiddenController,
  createShowHiddenController,
  createSortDirectionController,
  createSortKeyController,
  loadGeneralSettings,
  SORT_DIRECTION_OPTIONS,
  SORT_KEY_OPTIONS,
} from "./general";

export function GeneralSection() {
  const [showHidden, setShowHidden] = createSignal(false);
  const [confirmDelete, setConfirmDelete] = createSignal(true);
  const [confirmTrash, setConfirmTrash] = createSignal(true);
  const [fnBarHidden, setFnBarHidden] = createSignal(false);
  const [sortKeyHighlight, setSortKeyHighlight] = createSignal(0);
  const [sortKeyStored, setSortKeyStored] = createSignal<SortKey | null>(null);
  const [sortDirectionHighlight, setSortDirectionHighlight] = createSignal(0);
  const [sortDirectionStored, setSortDirectionStored] = createSignal<SortDirection | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  const [problems, setProblems] = createSignal<ConfigProblem[]>([]);
  const [loaded, setLoaded] = createSignal(false);

  const hidden = createShowHiddenController({ onValueChange: setShowHidden, onError: setError });
  const confirm = createConfirmDeleteController({
    onValueChange: setConfirmDelete,
    onError: setError,
  });
  const confirmTrashCtrl = createConfirmTrashController({
    onValueChange: setConfirmTrash,
    onError: setError,
  });
  const fnBar = createFnBarHiddenController({ onValueChange: setFnBarHidden, onError: setError });
  const sortKey = createSortKeyController({
    onHighlightChange: setSortKeyHighlight,
    onApplied: setSortKeyStored,
    onError: setError,
  });
  const sortDirection = createSortDirectionController({
    onHighlightChange: setSortDirectionHighlight,
    onApplied: setSortDirectionStored,
    onError: setError,
  });

  onMount(() => {
    loadGeneralSettings()
      .then((settings) => {
        hidden.initialize(settings.showHidden);
        confirm.initialize(settings.confirmPermanentDelete);
        confirmTrashCtrl.initialize(settings.confirmTrash);
        fnBar.initialize(settings.fnBarHidden);
        sortKey.initialize(settings.sortKey);
        setSortKeyStored(settings.sortKey);
        sortDirection.initialize(settings.sortDirection);
        setSortDirectionStored(settings.sortDirection);
        setLoaded(true);
      })
      .catch((err: unknown) => setError(err instanceof Error ? err.message : String(err)));

    // Separate from the settings read on purpose: this is the *shell's* own
    // surface (`bridge.rs`'s `config_diagnostics`), not a core query, and a
    // settings file that failed to parse is exactly the case where the
    // settings read above may be answering defaults.
    loadConfigDiagnostics()
      .then((diagnostics) => setProblems(configProblems(diagnostics)))
      .catch((err: unknown) => setError(err instanceof Error ? err.message : String(err)));
  });

  function listKeyDown(
    controller: { move: (delta: number) => void; confirmHighlighted: () => Promise<void> },
    event: KeyboardEvent,
  ) {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      controller.move(1);
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      controller.move(-1);
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      event.stopPropagation();
      void controller.confirmHighlighted();
    }
  }

  return (
    <>
      <h3 class="settings-overlay__panel-title">General</h3>
      <p class="settings-overlay__panel-copy">Listing, safety prompts, and the function-key bar.</p>
      <Show when={loaded()} fallback={<p class="shell-overlay__loading">Loading…</p>}>
        <label class="appearance-choice settings-overlay__toggle">
          <span class="appearance-choice__copy">
            <span class="appearance-choice__label">Show hidden entries in the panel</span>
          </span>
          <input
            type="checkbox"
            checked={showHidden()}
            data-testid="general-show-hidden"
            data-setting-id="general.show-hidden"
            onChange={(event) => void hidden.set(event.currentTarget.checked)}
          />
        </label>

        <label class="appearance-choice settings-overlay__toggle">
          <span class="appearance-choice__copy">
            <span class="appearance-choice__label">Ask before a permanent (non-trash) delete</span>
          </span>
          <input
            type="checkbox"
            checked={confirmDelete()}
            data-testid="general-confirm-delete"
            data-setting-id="general.confirm-permanent-delete"
            onChange={(event) => void confirm.set(event.currentTarget.checked)}
          />
        </label>

        <label class="appearance-choice settings-overlay__toggle">
          <span class="appearance-choice__copy">
            <span class="appearance-choice__label">Ask before sending to the trash</span>
          </span>
          <input
            type="checkbox"
            checked={confirmTrash()}
            data-testid="general-confirm-trash"
            data-setting-id="general.confirm-trash"
            onChange={(event) => void confirmTrashCtrl.set(event.currentTarget.checked)}
          />
        </label>

        <label class="appearance-choice settings-overlay__toggle">
          <span class="appearance-choice__copy">
            <span class="appearance-choice__label">Hide the bottom function-key bar</span>
          </span>
          <input
            type="checkbox"
            checked={fnBarHidden()}
            data-testid="general-fn-bar-hidden"
            data-setting-id="general.fn-bar-hidden"
            onChange={(event) => void fnBar.set(event.currentTarget.checked)}
          />
        </label>

        <p class="settings-overlay__label" id="general-sort-key-label">
          Sort by
        </p>
        <p class="shell-overlay__hint" data-testid="general-sort-key-stored">
          Stored: {sortKeyStored() ?? "…"}
        </p>
        <ul
          class="shell-overlay__list"
          role="listbox"
          aria-labelledby="general-sort-key-label"
          data-testid="general-sort-key-list"
          data-setting-id="general.sort-key"
          tabIndex={0}
          aria-activedescendant={`general-sort-key-option-${SORT_KEY_OPTIONS[sortKeyHighlight()]?.id}`}
          onKeyDown={(event) => listKeyDown(sortKey, event)}
        >
          <For each={SORT_KEY_OPTIONS}>
            {(option, index) => (
              <li
                id={`general-sort-key-option-${option.id}`}
                class="shell-overlay__row"
                classList={{ "shell-overlay__row--active": index() === sortKeyHighlight() }}
                role="option"
                aria-selected={index() === sortKeyHighlight()}
                data-testid={`general-sort-key-${option.id}`}
                onClick={() => void sortKey.select(index())}
              >
                <span class="shell-overlay__row-main">
                  <span class="shell-overlay__row-title">{option.label}</span>
                </span>
              </li>
            )}
          </For>
        </ul>

        <p class="settings-overlay__label" id="general-sort-direction-label">
          Sort direction
        </p>
        <p class="shell-overlay__hint" data-testid="general-sort-direction-stored">
          Stored: {sortDirectionStored() ?? "…"}
        </p>
        <ul
          class="shell-overlay__list"
          role="listbox"
          aria-labelledby="general-sort-direction-label"
          data-testid="general-sort-direction-list"
          data-setting-id="general.sort-direction"
          tabIndex={0}
          aria-activedescendant={`general-sort-direction-option-${SORT_DIRECTION_OPTIONS[sortDirectionHighlight()]?.id}`}
          onKeyDown={(event) => listKeyDown(sortDirection, event)}
        >
          <For each={SORT_DIRECTION_OPTIONS}>
            {(option, index) => (
              <li
                id={`general-sort-direction-option-${option.id}`}
                class="shell-overlay__row"
                classList={{ "shell-overlay__row--active": index() === sortDirectionHighlight() }}
                role="option"
                aria-selected={index() === sortDirectionHighlight()}
                data-testid={`general-sort-direction-${option.id}`}
                onClick={() => void sortDirection.select(index())}
              >
                <span class="shell-overlay__row-main">
                  <span class="shell-overlay__row-title">{option.label}</span>
                </span>
              </li>
            )}
          </For>
        </ul>
      </Show>

      <Show when={problems().length > 0}>
        <p class="settings-overlay__label" id="general-config-problems-label">
          Configuration files that failed to load
        </p>
        <ul
          class="settings-overlay__problems"
          aria-labelledby="general-config-problems-label"
          data-testid="general-config-problems"
        >
          <For each={problems()}>
            {(problem) => (
              <li
                class="settings-overlay__problem"
                data-testid={`general-config-problem-${problem.id}`}
              >
                <span>{problem.label}</span>
                {/* The shell's own reason, verbatim — it names the file and
                    the problem; a generic "config failed" would be worse
                    than the silence it replaces. */}
                <span class="settings-overlay__problem-reason">{problem.reason}</span>
              </li>
            )}
          </For>
        </ul>
      </Show>

      <Show when={error()}>
        {(text) => (
          <p class="shell-overlay__error" data-testid="general-error" role="alert">
            {text()}
          </p>
        )}
      </Show>
    </>
  );
}
