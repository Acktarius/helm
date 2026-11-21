/**
 * Pack dialog (`file.pack`, Alt+F5 — UX-02): archive name, format, and the
 * destination folder core will write to (the other pane — shown, not
 * chosen, because `file.pack` takes only a name).
 *
 * Focus starts in the name with the stem selected; Enter packs, Esc cancels.
 * Focus going back to the active pane after close is the shell's
 * active-pane focus invariant (`panel/activePaneFocus.ts`).
 */
import { displayPath } from "../nativePath";
import { createSignal, For, onMount } from "solid-js";

import { trapTabFocus } from "../overlays/focusTrap";
import { confirmedPackArgs, DEFAULT_PACK_FORMAT, PACK_FORMATS, packFormatOf, withPackFormat, type PackFormat } from "./packPrompt";

export interface PackPromptProps {
  /** Prefilled archive name (`defaultPackName`). */
  initialName: string;
  /** The other pane's folder — where core writes the archive. */
  destination: string | null;
  onConfirm: (name: string) => void;
  onCancel: () => void;
}

export function PackPrompt(props: PackPromptProps) {
  const [name, setName] = createSignal(props.initialName);
  const [format, setFormat] = createSignal<PackFormat>(packFormatOf(props.initialName) ?? DEFAULT_PACK_FORMAT);
  let inputRef: HTMLInputElement | undefined;
  let container: HTMLDivElement | undefined;

  onMount(() => {
    if (inputRef == null) return;
    inputRef.focus();
    // Select the stem only, so typing renames and the extension survives.
    const extension = packFormatOf(props.initialName)?.extension.length ?? 0;
    inputRef.setSelectionRange(0, props.initialName.length - extension);
  });

  function submit() {
    const args = confirmedPackArgs(name(), format());
    if (args == null) return;
    props.onConfirm(args.name);
  }

  function chooseFormat(id: string) {
    const next = PACK_FORMATS.find((candidate) => candidate.id === id);
    if (next == null) return;
    setFormat(next);
    setName(withPackFormat(name(), next));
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
      aria-label="Pack"
      data-testid="pack-prompt"
      onKeyDown={onKeyDown}
    >
      <header class="name-prompt__header">
        <h2 class="name-prompt__title">Pack</h2>
      </header>
      <label class="name-prompt__field">
        <span class="name-prompt__label">Archive name</span>
        <input
          ref={inputRef}
          class="name-prompt__input"
          type="text"
          data-testid="pack-prompt-name"
          value={name()}
          onInput={(e) => {
            setName(e.currentTarget.value);
            const typed = packFormatOf(e.currentTarget.value);
            if (typed != null) setFormat(typed);
          }}
          autocomplete="off"
          spellcheck={false}
        />
      </label>
      <label class="name-prompt__field">
        <span class="name-prompt__label">Format</span>
        <select
          class="name-prompt__input"
          data-testid="pack-prompt-format"
          value={format().id}
          onChange={(e) => chooseFormat(e.currentTarget.value)}
        >
          <For each={PACK_FORMATS}>{(option) => <option value={option.id}>{option.label}</option>}</For>
        </select>
      </label>
      <p class="name-prompt__label" data-testid="pack-prompt-destination">
        Destination: {props.destination == null ? "the other pane" : displayPath(props.destination)}
      </p>
      <div class="name-prompt__actions">
        <button type="button" class="name-prompt__btn" onClick={() => props.onCancel()}>
          Cancel
        </button>
        <button type="button" class="name-prompt__btn name-prompt__btn--primary" onClick={() => submit()}>
          Pack
        </button>
      </div>
    </div>
  );
}
