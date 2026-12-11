/**
 * Pack dialog (`file.pack`, Alt+F5 — UX-02): archive name, format, and the
 * destination folder core will write to (the other pane — shown, not
 * chosen).
 *
 * Focus starts in the name with the stem selected; Enter packs, Esc cancels.
 * Focus going back to the active pane after close is the shell's
 * active-pane focus invariant (`panel/activePaneFocus.ts`).
 */
import { displayPath } from "../nativePath";
import { createSignal, For, onMount, Show } from "solid-js";

import { CoreError } from "../coreError";
import type { PackArgs } from "../generated/api";
import { handleArgumentPromptKey } from "./argumentPromptKeys";
import { confirmedPackArgs, DEFAULT_PACK_FORMAT, PACK_FORMATS, packFormatOf, stripPackExtension, withPackFormat, type PackFormat } from "./packPrompt";

export interface PackPromptProps {
  /** Prefilled archive name (`defaultPackName`). */
  initialName: string;
  /** The other pane's folder — where core writes the archive. */
  destination: string | null;
  onConfirm: (name: string, protection?: Omit<PackArgs, "name">) => void | Promise<void>;
  onCancel: () => void;
}

export function PackPrompt(props: PackPromptProps) {
  const [name, setName] = createSignal(props.initialName);
  const [format, setFormat] = createSignal<PackFormat>(packFormatOf(props.initialName) ?? DEFAULT_PACK_FORMAT);
  const [encrypt, setEncrypt] = createSignal(false);
  const [hideNames, setHideNames] = createSignal(false);
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal("");
  const canEncrypt = () => format().id === "zip" || format().id === "7z";
  let password: HTMLInputElement | undefined;
  let confirmation: HTMLInputElement | undefined;
  let inputRef: HTMLInputElement | undefined;
  let container: HTMLDivElement | undefined;

  onMount(() => {
    if (inputRef == null) return;
    inputRef.focus();
    // Select the stem only, so typing renames and the extension survives.
    inputRef.setSelectionRange(0, stripPackExtension(props.initialName).length);
  });

  async function submit() {
    if (busy()) return;
    const args = confirmedPackArgs(name(), format());
    if (args == null) { setError("Enter a file name without folder separators."); return; }
    const encrypted = canEncrypt() && encrypt();
    if (encrypted && (!password?.value || password.value !== confirmation?.value)) {
      setError(password?.value ? "The passwords must match." : "Enter and confirm a password.");
      return;
    }
    setError("");
    setBusy(true);
    try {
      if (encrypted && password && confirmation) {
        const value = password.value;
        password.value = confirmation.value = "";
        await props.onConfirm(args.name, {
          encryption: { method: "aes256", encrypt_names: format().id === "7z" && hideNames() },
          password: value,
        });
      } else {
        await props.onConfirm(args.name);
      }
    } catch (failure) {
      const kind = failure instanceof CoreError ? failure.api.kind : undefined;
      setError(kind && typeof kind === "object" && "archive_encryption_unsupported" in kind && format().id === "7z"
        ? "7z encryption is unavailable. Choose ZIP to encrypt this archive."
        : failure instanceof Error ? failure.message : "Unable to pack the archive.");
    } finally {
      setBusy(false);
    }
  }

  function updateFormat(next: PackFormat) {
    if (format().id === next.id) return;
    setFormat(next);
    setEncrypt(false);
    setHideNames(false);
    setError("");
  }

  function cancel() {
    if (!busy()) props.onCancel();
  }

  function chooseFormat(id: string) {
    const next = PACK_FORMATS.find((candidate) => candidate.id === id);
    if (next == null) return;
    updateFormat(next);
    setName(withPackFormat(name(), next));
  }

  return (
    <div
      ref={container}
      class="name-prompt"
      role="dialog"
      aria-modal="true"
      aria-label="Pack"
      data-testid="pack-prompt"
      onKeyDown={(event) => handleArgumentPromptKey(event, container, cancel, () => void submit())}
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
          disabled={busy()}
          value={name()}
          onInput={(e) => {
            setName(e.currentTarget.value);
            const typed = packFormatOf(e.currentTarget.value);
            if (typed != null) updateFormat(typed);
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
          disabled={busy()}
          value={format().id}
          onChange={(e) => chooseFormat(e.currentTarget.value)}
        >
          <For each={PACK_FORMATS}>{(option) => <option value={option.id}>{option.label}</option>}</For>
        </select>
      </label>
      <p class="name-prompt__label" data-testid="pack-prompt-destination">
        Destination: {props.destination == null ? "the other pane" : displayPath(props.destination)}
      </p>
      <Show when={canEncrypt()}>
        <label class="name-prompt__label">
          <input type="checkbox" checked={encrypt()} disabled={busy()} onChange={event => { setEncrypt(event.currentTarget.checked); setError(""); }} />
          Encrypt with a password
        </label>
        <Show when={encrypt()}>
          <label class="name-prompt__field">
            <span class="name-prompt__label">Password</span>
            <input ref={password} class="name-prompt__input" type="password" autocomplete="new-password" disabled={busy()} />
          </label>
          <label class="name-prompt__field">
            <span class="name-prompt__label">Confirm password</span>
            <input ref={confirmation} class="name-prompt__input" type="password" autocomplete="new-password" disabled={busy()} />
          </label>
          <Show when={format().id === "7z"} fallback={<p class="name-prompt__label">Windows Explorer cannot open ZIP files encrypted with AES.</p>}>
            <label class="name-prompt__label">
              <input type="checkbox" checked={hideNames()} disabled={busy()} onChange={event => setHideNames(event.currentTarget.checked)} />
              Also hide file names
            </label>
          </Show>
        </Show>
      </Show>
      <Show when={error()}><p class="shell-overlay__error" role="alert">{error()}</p></Show>
      <div class="name-prompt__actions">
        <button type="button" class="name-prompt__btn" disabled={busy()} onClick={cancel}>
          Cancel
        </button>
        <button type="button" class="name-prompt__btn name-prompt__btn--primary" disabled={busy()} onClick={() => void submit()}>
          Pack
        </button>
      </div>
    </div>
  );
}
