/**
 * Combine Files dialog (`file.combine`): input summary, destination path
 * prefilled to `<other_pane>/<derived_stem>`, and companion manifest
 * verification toggle (enabled by default).
 *
 * Pure UI component: never imports `invoke` or `coreCommandGateway`.
 */
import { createSignal, onMount, Show } from "solid-js";
import type { CombineFilesArgs } from "../generated/api";
import { trapTabFocus } from "../overlays/focusTrap";
import { buildCombineFilesArgs } from "./attributesSplitDialogs";

export interface CombineFilesDialogProps {
  inputSummary: string;
  initialDestination: string;
  onConfirm: (args: CombineFilesArgs) => void;
  onCancel: () => void;
}

export function CombineFilesDialog(props: CombineFilesDialogProps) {
  const [destination, setDestination] = createSignal(props.initialDestination);
  const [verifyManifest, setVerifyManifest] = createSignal(true);
  const [error, setError] = createSignal<string | null>(null);

  let container: HTMLDivElement | undefined;
  let inputRef: HTMLInputElement | undefined;

  onMount(() => {
    inputRef?.focus();
    inputRef?.select();
  });

  function submit() {
    const result = buildCombineFilesArgs({
      destination: destination(),
      verifyManifest: verifyManifest(),
    });
    if (!result.ok) {
      setError(result.error);
      return;
    }
    setError(null);
    props.onConfirm(result.args);
  }

  function onKeyDown(event: KeyboardEvent) {
    event.stopPropagation();
    if (event.isComposing || event.keyCode === 229) return;
    trapTabFocus(container, event);
    if (event.key === "Escape") {
      event.preventDefault();
      props.onCancel();
      return;
    }
    if (event.key === "Enter" && !(event.target instanceof HTMLButtonElement)) {
      event.preventDefault();
      submit();
    }
  }

  return (
    <div
      ref={container}
      class="name-prompt"
      role="dialog"
      aria-modal="true"
      aria-label="Combine files"
      data-testid="combine-files-dialog"
      onKeyDown={onKeyDown}
    >
      <header class="name-prompt__header">
        <h2 class="name-prompt__title">Combine files</h2>
        <span class="name-prompt__label" data-testid="combine-input-summary">
          {props.inputSummary}
        </span>
      </header>

      <label class="name-prompt__field">
        <span class="name-prompt__label">Destination file (blank = other pane / derived name)</span>
        <input
          ref={inputRef}
          class="name-prompt__input"
          type="text"
          data-testid="combine-destination"
          value={destination()}
          onInput={(e) => {
            setDestination(e.currentTarget.value);
            setError(null);
          }}
          autocomplete="off"
          spellcheck={false}
        />
      </label>

      <label class="name-prompt__toggle">
        <input
          type="checkbox"
          data-testid="combine-verify-manifest"
          checked={verifyManifest()}
          onChange={(e) => setVerifyManifest(e.currentTarget.checked)}
        />
        <span>Verify companion .crc / .sha256 manifest</span>
      </label>

      <Show when={error()}>
        {(text) => (
          <span class="name-prompt__error" role="alert" data-testid="combine-error">
            {text()}
          </span>
        )}
      </Show>

      <div class="name-prompt__actions">
        <button type="button" class="name-prompt__btn" onClick={() => props.onCancel()}>
          Cancel
        </button>
        <button
          type="button"
          class="name-prompt__btn name-prompt__btn--primary"
          data-testid="combine-submit"
          onClick={() => submit()}
        >
          Combine
        </button>
      </div>
    </div>
  );
}
