/**
 * Minimal modal that collects a non-empty name for mkdir / rename.
 * Esc / Cancel → onCancel (no Execute). Confirm / Enter → onConfirm(name).
 */
import { createSignal, onMount } from "solid-js";

import { namePromptTitle } from "./namePrompt";

export interface NamePromptProps {
  commandId: string;
  onConfirm: (name: string) => void;
  onCancel: () => void;
}

export function NamePrompt(props: NamePromptProps) {
  const [value, setValue] = createSignal("");
  let inputRef: HTMLInputElement | undefined;

  onMount(() => {
    inputRef?.focus();
    inputRef?.select();
  });

  function submit() {
    const name = value().trim();
    if (name.length === 0) {
      return;
    }
    props.onConfirm(name);
  }

  function onKeyDown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      props.onCancel();
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      event.stopPropagation();
      submit();
    }
  }

  return (
    <div
      class="name-prompt"
      role="dialog"
      aria-modal="true"
      aria-label={namePromptTitle(props.commandId)}
      onKeyDown={onKeyDown}
    >
      <header class="name-prompt__header">
        <h2 class="name-prompt__title">{namePromptTitle(props.commandId)}</h2>
      </header>
      <label class="name-prompt__field">
        <span class="name-prompt__label">Name</span>
        <input
          ref={inputRef}
          class="name-prompt__input"
          type="text"
          value={value()}
          onInput={(e) => setValue(e.currentTarget.value)}
          autocomplete="off"
          spellcheck={false}
        />
      </label>
      <div class="name-prompt__actions">
        <button type="button" class="name-prompt__btn" onClick={() => props.onCancel()}>
          Cancel
        </button>
        <button
          type="button"
          class="name-prompt__btn name-prompt__btn--primary"
          onClick={() => submit()}
        >
          OK
        </button>
      </div>
    </div>
  );
}
