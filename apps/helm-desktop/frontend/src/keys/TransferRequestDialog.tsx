import { createEffect, onCleanup, onMount, Show } from "solid-js";
import type { TransferRequests } from "../transferRequest";
import { closeShellDialog } from "../overlays/dialog";
import { transferRefusal, transferSummary } from "../transferRequestText";
import { trapTabFocus } from "../overlays/focusTrap";

export function TransferRequestDialog(props: { requests: TransferRequests; restoreFocus?: () => void }) {
  let dialog: HTMLDialogElement | undefined;
  let input: HTMLInputElement | undefined;
  let focused = false;
  const opener = document.activeElement instanceof HTMLElement ? document.activeElement : undefined;
  const state = props.requests.state;
  const owner = state()!.owner;
  const detach = props.requests.attachDialog(owner, () => closeShellDialog(dialog));
  onCleanup(detach);
  onMount(() => dialog?.showModal());
  createEffect(() => {
    if (focused || !state()?.draft || state()?.owner !== owner) return;
    queueMicrotask(() => {
      if (focused || state()?.owner !== owner || !dialog?.open) return;
      focused = true;
      input?.focus();
      input?.select();
    });
  });
  createEffect(() => { if (state()?.owner === owner && state()?.accepted) closeShellDialog(dialog); });
  function closed() {
    detach();
    if (state()?.owner !== owner) return;
    props.requests.dismiss(owner);
    queueMicrotask(() => {
      if (state()) return;
      if (opener?.isConnected) opener.focus(); else props.restoreFocus?.();
    });
  }
  function keydown(event: KeyboardEvent) {
    if (trapTabFocus(dialog, event)) { event.stopPropagation(); return; }
    if (event.key !== "Enter") return;
    if (event.isComposing || event.keyCode === 229 || event.repeat) { event.preventDefault(); event.stopPropagation(); return; }
    if (event.target instanceof HTMLButtonElement) return;
    event.preventDefault(); event.stopPropagation();
    void props.requests.confirm();
  }
  return <dialog ref={dialog} class="shell-overlay transfer-request" aria-labelledby="transfer-request-title"
    onKeyDown={keydown} onClose={closed}>
    <div class="name-prompt">
      <header class="name-prompt__header"><h2 id="transfer-request-title" class="name-prompt__title">{state()?.operation === "Move" ? "Move" : "Copy"}</h2></header>
      <p class="shell-overlay__hint">{state()?.draft ? transferSummary(state()!.draft!) : "Preparing selection…"}</p>
      <label class="name-prompt__field"><span class="name-prompt__label">Destination</span>
        <input ref={input} class="name-prompt__input" aria-describedby="transfer-request-meaning transfer-request-refusal" value={state()?.destination ?? ""} disabled={!state()?.draft || state()?.confirming}
          onInput={e => props.requests.edit(e.currentTarget.value)} autocomplete="off" spellcheck={false} />
      </label>
      <p id="transfer-request-meaning" class="shell-overlay__hint" aria-live="polite">{state()?.validation?.interpretation === "Directory"
        ? "Directory: items keep their original names."
        : state()?.validation?.interpretation === "ExactPath" ? "Exact path: use the last part as the item's new name."
        : "Checking destination…"}</p>
      <Show when={state()?.error}><p role="alert">{state()?.error}</p></Show>
      <p id="transfer-request-refusal" class="shell-overlay__error" role="status">{state()?.validation?.refusal ? transferRefusal(state()!.validation!.refusal!) : ""}</p>
      <div class="name-prompt__actions">
        <button type="button" class="name-prompt__btn" onClick={() => closeShellDialog(dialog)}>Cancel</button>
        <button type="button" class="name-prompt__btn name-prompt__btn--primary"
          disabled={!state()?.validation?.interpretation || (state()?.validation?.refusal != null && state()?.validation?.refusal !== "InterpretationChanged") || state()?.confirming}
          onClick={() => void props.requests.confirm()}>{state()?.operation === "Move" ? "Move" : "Copy"}</button>
      </div>
    </div>
  </dialog>;
}
