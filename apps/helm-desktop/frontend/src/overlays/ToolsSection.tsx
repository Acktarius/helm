/**
 * Tools section of the Config UI (task 6.1): the external editor command and
 * the viewer's default mode.
 *
 * All decision logic — the option list, the reads, the writes, and the
 * synchronous control state — lives in `./tools.ts` and, under it,
 * `./setting-controls.ts`, both fully unit tested. This component is only the
 * DOM glue vitest's node environment cannot exercise, the same split
 * `AppearanceSection.tsx`/`appearance.ts` and `KeymapSection.tsx`/`keymap.ts`
 * already use.
 *
 * # Keyboard-first
 *
 * The editor command is a native `<input>` inside a native `<form>`: it is a
 * Tab stop for free, and Enter submits it without any handler of ours — the
 * Save button is the same submit, for a mouse. The viewer-mode picker is the
 * same `role="listbox"` idiom as the keymap preset list one file over
 * (`tabIndex={0}`, `aria-activedescendant`, ArrowUp/ArrowDown/Enter), so a
 * keyboard-only user can reach and operate every control in this section —
 * two earlier groups in this slice were rejected for shipping lists that
 * could only be clicked.
 *
 * # Nothing here shows a value the store did not accept
 *
 * Every displayed value comes from a signal the controller sets *after* its
 * dispatch → re-query round trip settles (or reverts, on a refusal) — see
 * `./setting-controls.ts`'s header. The live control state (`editorDraft`,
 * `viewerHighlight`) is still updated synchronously on the keystroke, so
 * neither control lags the keyboard.
 */
import { createSignal, For, onMount, Show } from "solid-js";

import type { ViewerDefaultMode } from "../generated/api";
import {
  createEditorController,
  createF3WrapController,
  createQuickViewWrapController,
  createViewerModeController,
  loadToolsSettings,
  VIEWER_MODE_OPTIONS,
} from "./tools";

export function ToolsSection() {
  const [editorDraft, setEditorDraft] = createSignal("");
  const [editorStored, setEditorStored] = createSignal("");
  const [viewerHighlight, setViewerHighlight] = createSignal(0);
  const [viewerStored, setViewerStored] = createSignal<ViewerDefaultMode | null>(null);
  const [wrapF3, setWrapF3] = createSignal(false);
  const [wrapQuickView, setWrapQuickView] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  const [loaded, setLoaded] = createSignal(false);

  const editor = createEditorController({
    onDraftChange: setEditorDraft,
    onStoredChange: setEditorStored,
    onError: setError,
  });

  const viewer = createViewerModeController({
    onHighlightChange: setViewerHighlight,
    onApplied: setViewerStored,
    onError: setError,
  });

  const f3Wrap = createF3WrapController({
    onValueChange: setWrapF3,
    onError: setError,
  });

  const quickViewWrap = createQuickViewWrapController({
    onValueChange: setWrapQuickView,
    onError: setError,
  });

  onMount(() => {
    // A fresh query on mount, not a signal seeded with a default: the section
    // must show what `Query::Settings` actually holds, including a value
    // changed by the CLI or a hand-edited settings.toml.
    loadToolsSettings()
      .then((settings) => {
        editor.initialize(settings.editor);
        viewer.initialize(settings.viewerMode);
        setViewerStored(settings.viewerMode);
        f3Wrap.initialize(settings.wrapF3);
        quickViewWrap.initialize(settings.wrapQuickView);
        setLoaded(true);
      })
      .catch((err: unknown) => setError(err instanceof Error ? err.message : String(err)));
  });

  function onViewerKeyDown(event: KeyboardEvent) {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      viewer.move(1);
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      viewer.move(-1);
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      event.stopPropagation();
      void viewer.confirmHighlighted();
    }
  }

  return (
    <>
      <h3 class="settings-overlay__panel-title">Tools</h3>
      <p class="settings-overlay__panel-copy">External editor and viewer defaults. The editor command is saved explicitly.</p>
      <Show when={loaded()} fallback={<p class="shell-overlay__loading">Loading…</p>}>
        <form
          class="settings-overlay__field"
          data-testid="tools-editor-form"
          onSubmit={(event) => {
            // Plain form, deliberately not `method="dialog"` — that would
            // close the Settings overlay on every save.
            event.preventDefault();
            void editor.submit();
          }}
        >
          <label class="settings-overlay__label" for="tools-editor-input">
            External editor command
          </label>
          <input
            id="tools-editor-input"
            class="shell-overlay__filter"
            type="text"
            value={editorDraft()}
            placeholder="Automatic: VISUAL, EDITOR, then the platform default"
            data-testid="tools-editor-input"
            data-setting-id="tools.editor"
            onInput={(event) => editor.setDraft(event.currentTarget.value)}
          />
          <p class="shell-overlay__hint" data-testid="tools-editor-stored">
            Stored: {editorStored() === "" ? "(empty — automatic)" : editorStored()}
          </p>
          <div class="settings-overlay__field-actions">
            <button type="submit" class="shell-overlay__btn" data-testid="tools-editor-save">
              Save editor
            </button>
          </div>
        </form>

        <p class="settings-overlay__label" id="tools-viewer-label">
          Viewer default mode
        </p>
        <p class="shell-overlay__hint" data-testid="tools-viewer-stored">
          Stored: {viewerStored() ?? "…"}
        </p>
        <ul
          class="shell-overlay__list"
          role="listbox"
          aria-labelledby="tools-viewer-label"
          data-testid="tools-viewer-list"
          data-setting-id="tools.viewer-mode"
          tabIndex={0}
          aria-activedescendant={`tools-viewer-option-${VIEWER_MODE_OPTIONS[viewerHighlight()]?.id}`}
          onKeyDown={onViewerKeyDown}
        >
          <For each={VIEWER_MODE_OPTIONS}>
            {(option, index) => (
              <li
                id={`tools-viewer-option-${option.id}`}
                class="shell-overlay__row"
                classList={{ "shell-overlay__row--active": index() === viewerHighlight() }}
                role="option"
                aria-selected={index() === viewerHighlight()}
                data-testid={`tools-viewer-${option.id}`}
                onClick={() => void viewer.select(index())}
              >
                <span class="shell-overlay__row-main">
                  <span class="shell-overlay__row-title">{option.label}</span>
                </span>
              </li>
            )}
          </For>
        </ul>

        <div class="settings-overlay__field">
          <label class="appearance-choice settings-overlay__toggle" for="tools-wrap-f3">
            <span class="appearance-choice__copy">
              <span class="appearance-choice__label">F3 Wrap</span>
            </span>
            <input
              id="tools-wrap-f3"
              data-testid="tools-wrap-f3"
              data-setting-id="tools.wrap-f3"
              type="checkbox"
              checked={wrapF3()}
              onChange={(event) => void f3Wrap.set(event.currentTarget.checked)}
            />
          </label>
          <label class="appearance-choice settings-overlay__toggle" for="tools-wrap-quick-view">
            <span class="appearance-choice__copy">
              <span class="appearance-choice__label">Quick View Wrap</span>
            </span>
            <input
              id="tools-wrap-quick-view"
              data-testid="tools-wrap-quick-view"
              data-setting-id="tools.wrap-quick-view"
              type="checkbox"
              checked={wrapQuickView()}
              onChange={(event) => void quickViewWrap.set(event.currentTarget.checked)}
            />
          </label>
        </div>
      </Show>
      <Show when={error()}>
        {(text) => (
          <p class="shell-overlay__error" data-testid="tools-error" role="alert">
            {text()}
          </p>
        )}
      </Show>
    </>
  );
}
