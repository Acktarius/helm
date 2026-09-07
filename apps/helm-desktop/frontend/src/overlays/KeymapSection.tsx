/**
 * Keymap section of the Config UI (group 5 / tasks 5.1-5.6).
 *
 * All decision logic — the command list, chord capture, the rebind/unbind/
 * reset/preset round trips, and the synchronous roving highlights — lives in
 * `./keymap.ts` (`KeymapEditorController`), fully unit tested there. This
 * component is only the DOM glue vitest's node environment cannot exercise,
 * the same split `AppearanceSection.tsx`/`appearance.ts` and every other
 * overlay in this directory already use.
 *
 * # Capture never resolves and never executes (task 5.2)
 *
 * The armed field hands the raw `KeyboardEvent` straight to
 * `controller.captureKeydown`, which transcribes it with `keys/chord.ts` and
 * dispatches a rebind. Nothing here constructs a resolver, asks core to
 * resolve a chord, or runs a command — `keymap.test.ts`'s structural guard
 * reads this file's source to keep it that way, because behaviour cannot see
 * a resolver call whose result is discarded.
 *
 * # Layout, and why the row actions sit beside the list rather than inside it
 *
 * Every other list in this shell is a `role="listbox"` of `role="option"`
 * rows, and an `option` may not contain interactive children. So the list
 * stays a plain listbox showing each command with **all** its live chords,
 * and the things a user can *do* to the highlighted command live in an
 * actions strip below it, as real `<button>`s. That keeps the ARIA valid and
 * makes every action a native Tab stop — the founding "every workflow is
 * complete without a mouse" rule, which two earlier groups were rejected for
 * missing.
 *
 * Keyboard: ArrowUp/ArrowDown move the highlight, Enter arms the highlighted
 * command's binding field, and while armed every key is captured instead
 * (arrow keys are themselves bindable chords, so they must not keep steering
 * the list). Esc leaves capture. The preset list is a second, independent
 * listbox with the same idiom — see `SettingsOverlay.tsx`'s header comment
 * for why each list owns its own handler.
 */
import { createSignal, For, onMount, Show } from "solid-js";

import type { CommandInfo, KeymapPreset } from "../generated/api";
import {
  formatKeymapBindings,
  formatRebindNotice,
  KEYMAP_PRESET_OPTIONS,
  KeymapEditorController,
  loadKeymapPreset,
} from "./keymap";

export interface KeymapSectionProps {
  onRegistryChange: () => void;
}

export function KeymapSection(props: KeymapSectionProps) {
  const [commands, setCommands] = createSignal<readonly CommandInfo[]>([]);
  const [highlightIndex, setHighlightIndex] = createSignal(0);
  const [armed, setArmed] = createSignal(false);
  const [resetAllArmed, setResetAllArmed] = createSignal(false);
  const [notice, setNotice] = createSignal<string | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  const [presetHighlight, setPresetHighlight] = createSignal(0);
  const [preset, setPreset] = createSignal<KeymapPreset | null>(null);
  const [filter, setFilter] = createSignal("");
  const [loaded, setLoaded] = createSignal(false);

  let listRef: HTMLUListElement | undefined;
  /** Title of the command whose field is armed — captured at arm time, since
   *  the successful rebind reloads the list underneath the highlight. */
  let armedTitle: string | null = null;

  const controller = new KeymapEditorController({
    onCommandsChange: setCommands,
    onHighlightChange: setHighlightIndex,
    onArmedChange: setArmed,
    onResetAllArmedChange: setResetAllArmed,
    onRebound: (chord, ids) =>
      setNotice(formatRebindNotice(chord, armedTitle ?? chord, ids)),
    onPresetHighlightChange: setPresetHighlight,
    onPresetApplied: setPreset,
    onError: setError,
    onRegistryChange: props.onRegistryChange,
  });

  onMount(() => {
    // Both reads are fresh queries, not signals seeded with a default: the
    // listing must be the keymap actually in effect (overrides included) and
    // the preset must be the one on disk, however it was last changed.
    controller
      .setQuery("")
      .then(() => setLoaded(true))
      .catch((err: unknown) => setError(err instanceof Error ? err.message : String(err)));
    loadKeymapPreset()
      .then((current) => {
        setPreset(current);
        controller.initializePreset(current);
      })
      .catch((err: unknown) => setError(err instanceof Error ? err.message : String(err)));
  });

  function highlighted(): CommandInfo | undefined {
    return commands()[highlightIndex()];
  }

  function onFilterInput(event: InputEvent & { currentTarget: HTMLInputElement }) {
    const value = event.currentTarget.value;
    setFilter(value);
    setNotice(null);
    void controller.setQuery(value);
  }

  function armHighlighted() {
    setNotice(null);
    armedTitle = highlighted()?.title ?? null;
    controller.arm();
    // Capture is read off the list, so focus must be there — arming from a
    // button click would otherwise leave the keystrokes going to the button.
    listRef?.focus();
  }

  function onListKeyDown(event: KeyboardEvent) {
    if (armed()) {
      // Every key belongs to the capture while armed, including Tab, Enter
      // and the arrows — all of them are chords core can bind. Esc is the
      // one key the controller treats specially (it leaves capture); the
      // preventDefault below also keeps that Esc from reaching the dialog's
      // own close path, so leaving an armed field does not also close
      // Settings. If a browser closes the dialog anyway, capture was
      // abandoned with nothing bound, so neither outcome is a trap.
      event.preventDefault();
      event.stopPropagation();
      void controller.captureKeydown(event);
      return;
    }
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
      armHighlighted();
    }
  }

  function onPresetKeyDown(event: KeyboardEvent) {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      controller.movePreset(1);
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      controller.movePreset(-1);
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      event.stopPropagation();
      void controller.selectPreset(controller.presetIndex());
    }
  }

  return (
    <>
      <h3 class="settings-overlay__panel-title">Keymap</h3>
      <p class="settings-overlay__panel-copy">Choose a preset and rebind commands without leaving the keyboard.</p>

      <p class="shell-overlay__hint" data-testid="keymap-preset-current">
        Preset: {preset() ?? "…"}
      </p>
      <p class="settings-overlay__label" id="keymap-preset-label">
        Keymap preset
      </p>
      <ul
        class="shell-overlay__list"
        role="listbox"
        aria-labelledby="keymap-preset-label"
        data-testid="keymap-preset-list"
        data-setting-id="keymap.preset"
        tabIndex={0}
        aria-activedescendant={`keymap-preset-option-${KEYMAP_PRESET_OPTIONS[presetHighlight()]?.id}`}
        onKeyDown={onPresetKeyDown}
      >
        <For each={KEYMAP_PRESET_OPTIONS}>
          {(option, index) => (
            <li
              id={`keymap-preset-option-${option.id}`}
              class="shell-overlay__row"
              classList={{ "shell-overlay__row--active": index() === presetHighlight() }}
              role="option"
              aria-selected={index() === presetHighlight()}
              data-testid={`keymap-preset-${option.id}`}
              onClick={() => void controller.selectPreset(index())}
            >
              <span class="shell-overlay__row-main">
                <span class="shell-overlay__row-title">{option.label}</span>
              </span>
            </li>
          )}
        </For>
      </ul>

      <div class="settings-overlay__field">
        <p class="settings-overlay__label" id="keymap-filter-label">
          Filter commands
        </p>
        <input
          class="shell-overlay__filter"
          type="text"
          value={filter()}
          placeholder="Filter commands"
          aria-labelledby="keymap-filter-label"
          data-testid="keymap-filter"
          data-setting-id="keymap.commands"
          onInput={onFilterInput}
        />
      </div>

      <Show when={loaded()} fallback={<p class="shell-overlay__loading">Loading…</p>}>
        <ul
          ref={listRef}
          class="shell-overlay__list"
          role="listbox"
          aria-label="Commands"
          data-testid="keymap-command-list"
          tabIndex={0}
          aria-activedescendant={`keymap-command-option-${highlighted()?.id}`}
          onKeyDown={onListKeyDown}
        >
          <For each={commands()}>
            {(command, index) => (
              <li
                id={`keymap-command-option-${command.id}`}
                class="shell-overlay__row"
                classList={{ "shell-overlay__row--active": index() === highlightIndex() }}
                role="option"
                aria-selected={index() === highlightIndex()}
                aria-label={`${command.title}: ${formatKeymapBindings(command.bindings)}`}
                data-testid={`keymap-command-${command.id}`}
                onClick={() => controller.select(index())}
              >
                <span class="shell-overlay__row-main">
                  <span class="shell-overlay__row-title">{command.title}</span>
                  <span class="shell-overlay__row-id">{command.id}</span>
                </span>
                {/* Every chord the command is bound at, not one representative. */}
                <span class="shell-overlay__row-meta" data-testid={`keymap-bindings-${command.id}`}>
                  {formatKeymapBindings(command.bindings)}
                </span>
              </li>
            )}
          </For>
        </ul>
      </Show>

      <Show when={armed()}>
        {/* Says up front that ONE chord is recorded, so a user reaching for a
            multi-key sequence is told before typing rather than after — see
            `keymap.ts`'s header for that decision. */}
        <p class="shell-overlay__hint" data-testid="keymap-armed">
          Press one chord to bind {highlighted()?.title ?? ""} — Esc cancels. Multi-key
          sequences are not recorded here; only the first chord is taken.
        </p>
      </Show>

      <div class="shell-overlay__actions" data-testid="keymap-row-actions">
        <button
          type="button"
          class="shell-overlay__btn"
          data-testid="keymap-rebind"
          disabled={commands().length === 0 || armed()}
          onClick={armHighlighted}
        >
          Rebind…
        </button>
        <For each={highlighted()?.bindings ?? []}>
          {(chord) => (
            <>
              <button
                type="button"
                class="shell-overlay__btn"
                data-testid={`keymap-unbind-${chord}`}
                onClick={() => void controller.unbind(chord)}
              >
                Unbind {chord}
              </button>
              <button
                type="button"
                class="shell-overlay__btn"
                data-testid={`keymap-reset-${chord}`}
                onClick={() => void controller.resetChord(chord)}
              >
                Reset {chord}
              </button>
            </>
          )}
        </For>
        <Show
          when={resetAllArmed()}
          fallback={
            <button
              type="button"
              class="shell-overlay__btn"
              data-testid="keymap-reset-all"
              onClick={() => controller.requestResetAll()}
            >
              Reset all bindings
            </button>
          }
        >
          <button
            type="button"
            class="shell-overlay__btn shell-overlay__btn--primary"
            data-testid="keymap-reset-all-confirm"
            onClick={() => void controller.confirmResetAll()}
          >
            Confirm reset all
          </button>
          <button
            type="button"
            class="shell-overlay__btn"
            data-testid="keymap-reset-all-cancel"
            onClick={() => controller.cancelResetAll()}
          >
            Cancel
          </button>
        </Show>
      </div>

      <Show when={notice()}>
        {(text) => (
          <p class="shell-overlay__hint" data-testid="keymap-displaced" role="status">
            {text()}
          </p>
        )}
      </Show>
      <Show when={error()}>
        {(text) => (
          <p class="shell-overlay__error" data-testid="keymap-error" role="alert">
            {text()}
          </p>
        )}
      </Show>
    </>
  );
}
