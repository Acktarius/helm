/**
 * Tools section of the Config UI (task 6.1, restyled to the Appearance
 * standard by task 02-7): the external editor command and the viewer's
 * default mode.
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
 * Save button is the same submit, for a mouse. The viewer-mode picker is a
 * `role="radiogroup"` of `appearance-segmented` pills — the same idiom
 * `AppearanceSection.tsx`'s Density/Icon-size pickers use — driven by
 * `segmentedKeyAction` (`./setting-controls.ts`): ArrowRight/ArrowDown/
 * ArrowLeft/ArrowUp move the highlight, Enter/Space confirm it. So a
 * keyboard-only user can reach and operate every control in this section.
 *
 * # Nothing here shows a value the store did not accept
 *
 * Every displayed value comes from a signal the controller sets *after* its
 * dispatch → re-query round trip settles (or reverts, on a refusal) — see
 * `./setting-controls.ts`'s header. The live control state (`editorDraft`,
 * `viewerHighlight`) is still updated synchronously on the keystroke, so
 * neither control lags the keyboard. The editor's status line
 * (`editorStatus`) reads the same two signals, so "Saved: …" can never show
 * while a draft is unsubmitted or a write is still refused.
 */
import { createSignal, For, onMount, Show } from "solid-js";

import type { ViewerDefaultMode } from "../generated/api";
import { clampChoiceIndex, segmentedKeyAction, type SettingChoiceController } from "./setting-controls";
import {
  createEditorController,
  createF3WrapController,
  createQuickViewWrapController,
  createViewerModeController,
  editorStatus,
  loadToolsSettings,
  VIEWER_MODE_OPTIONS,
} from "./tools";

/** Shared keyboard handler for an `appearance-segmented` radiogroup — same
 *  highlight-is-select arrows `AppearanceSection.tsx`'s pickers use, driven
 *  by the pure `segmentedKeyAction` rather than a hand-rolled `if` chain. */
function segmentedKeyDownFor<T extends string>(
  controller: SettingChoiceController<T>,
  optionCount: number,
) {
  return (event: KeyboardEvent) => {
    const action = segmentedKeyAction(event.key);
    if (action === null) return;
    event.preventDefault();
    if (action === "confirm") {
      event.stopPropagation();
      void controller.confirmHighlighted();
      return;
    }
    void controller.select(clampChoiceIndex(controller.highlightIndex() + action, optionCount));
  };
}

export function ToolsSection() {
  const [editorDraft, setEditorDraft] = createSignal("");
  const [editorStored, setEditorStored] = createSignal("");
  const [viewerHighlight, setViewerHighlight] = createSignal(0);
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
    onApplied: () => {},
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
        f3Wrap.initialize(settings.wrapF3);
        quickViewWrap.initialize(settings.wrapQuickView);
        setLoaded(true);
      })
      .catch((err: unknown) => setError(err instanceof Error ? err.message : String(err)));
  });

  const onViewerKeyDown = segmentedKeyDownFor<ViewerDefaultMode>(viewer, VIEWER_MODE_OPTIONS.length);

  return (
    <>
      <h3 class="settings-overlay__panel-title">Tools</h3>
      <p class="settings-overlay__panel-copy">How Helm opens files for editing and viewing.</p>
      <Show when={loaded()} fallback={<p class="shell-overlay__loading">Loading…</p>}>
        <div class="appearance-group__head">
          <p class="appearance-group__label">Editor</p>
        </div>
        <form
          data-testid="tools-editor-form"
          onSubmit={(event) => {
            // Plain form, deliberately not `method="dialog"` — that would
            // close the Settings overlay on every save.
            event.preventDefault();
            void editor.submit();
          }}
        >
          <label class="appearance-choice__label" for="tools-editor-input">
            External editor command
          </label>
          <p class="appearance-choice__help">
            Leave empty to use VISUAL, EDITOR, then the platform default.
          </p>
          <div class="settings-editor__field">
            <input
              id="tools-editor-input"
              class="shell-overlay__filter"
              style={{ flex: "1" }}
              type="text"
              value={editorDraft()}
              placeholder="Automatic: VISUAL, EDITOR, then the platform default"
              data-testid="tools-editor-input"
              data-setting-id="tools.editor"
              onInput={(event) => editor.setDraft(event.currentTarget.value)}
            />
            <button
              type="submit"
              class="shell-overlay__btn"
              data-testid="tools-editor-save"
              disabled={editorDraft() === editorStored()}
            >
              Save editor
            </button>
          </div>
          <p class="appearance-choice__help settings-editor__status" data-testid="tools-editor-stored">
            {editorStatus(editorDraft(), editorStored())}
          </p>
        </form>

        <hr class="settings-overlay__divider" />

        <div class="appearance-group__head">
          <p class="appearance-group__label">Viewer</p>
        </div>
        <div class="appearance-choice settings-row">
          <div class="appearance-choice__copy">
            <p class="appearance-choice__label" id="tools-viewer-label">
              Default mode
            </p>
            <p class="appearance-choice__help">
              How F3 opens a file. Auto detects text vs. binary per file.
            </p>
          </div>
          <div
            class="appearance-segmented"
            role="radiogroup"
            aria-labelledby="tools-viewer-label"
            data-testid="tools-viewer-list"
            data-setting-id="tools.viewer-mode"
            tabIndex={0}
            aria-activedescendant={`tools-viewer-option-${VIEWER_MODE_OPTIONS[viewerHighlight()]?.id}`}
            onKeyDown={onViewerKeyDown}
          >
            <For each={VIEWER_MODE_OPTIONS}>
              {(option, index) => (
                <div
                  id={`tools-viewer-option-${option.id}`}
                  class="appearance-segment"
                  classList={{ "appearance-segment--selected": index() === viewerHighlight() }}
                  role="radio"
                  aria-checked={index() === viewerHighlight()}
                  data-testid={`tools-viewer-${option.id}`}
                  onClick={() => void viewer.select(index())}
                >
                  <span class="appearance-segment__label">{option.label}</span>
                </div>
              )}
            </For>
          </div>
        </div>

        <div class="appearance-choice settings-row">
          <div class="appearance-choice__copy">
            <label class="appearance-choice__label" for="tools-wrap-f3">
              F3 Wrap
            </label>
            <p class="appearance-choice__help" id="tools-wrap-f3-help">
              Wrap long lines in the full-file viewer.
            </p>
          </div>
          <input
            id="tools-wrap-f3"
            class="settings-switch"
            type="checkbox"
            data-testid="tools-wrap-f3"
            data-setting-id="tools.wrap-f3"
            aria-describedby="tools-wrap-f3-help"
            checked={wrapF3()}
            onChange={(event) => void f3Wrap.set(event.currentTarget.checked)}
          />
        </div>

        <div class="appearance-choice settings-row">
          <div class="appearance-choice__copy">
            <label class="appearance-choice__label" for="tools-wrap-quick-view">
              Quick View Wrap
            </label>
            <p class="appearance-choice__help" id="tools-wrap-quick-view-help">
              Wrap long lines in the side preview.
            </p>
          </div>
          <input
            id="tools-wrap-quick-view"
            class="settings-switch"
            type="checkbox"
            data-testid="tools-wrap-quick-view"
            data-setting-id="tools.wrap-quick-view"
            aria-describedby="tools-wrap-quick-view-help"
            checked={wrapQuickView()}
            onChange={(event) => void quickViewWrap.set(event.currentTarget.checked)}
          />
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
