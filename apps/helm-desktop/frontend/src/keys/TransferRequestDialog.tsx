import { displayPath } from "../nativePath";
import { createEffect, createMemo, createSignal, For, on, onCleanup, onMount, Show } from "solid-js";
import type { FolderSearchRow } from "../generated/api";
import type { TransferRequests } from "../transferRequest";
import { closeShellDialog } from "../overlays/dialog";
import { transferRefusal, transferSummary } from "../transferRequestText";
import { filterText, speedLimitText, verifyUnavailable } from "../transferOptions";
import { trapTabFocus } from "../overlays/focusTrap";
import { isTextEntryKey } from "./textInput";
import { DynamicTargetDetail } from "../overlays/DynamicTargetDetail";
import { DynamicTemplate } from "../overlays/DynamicTemplate";
import { resolvedDestination } from "../overlays/dynamicTarget";
import "../styles/favorites.css";

export function TransferRequestDialog(props: { requests: TransferRequests; restoreFocus?: () => void }) {
  let dialog: HTMLDialogElement | undefined;
  let input: HTMLInputElement | undefined;
  let focused = false;
  let composing = false;
  const opener = document.activeElement instanceof HTMLElement ? document.activeElement : undefined;
  const state = props.requests.state;
  const owner = state()!.owner;
  const verify = () => state()?.validation?.verify === "Available" && state()?.verify === true;
  const invalidOptions = () => !!(state()?.filterPending || state()?.filterError || state()?.speedError);
  const listId = `transfer-destinations-${owner}`;
  const [highlight, setHighlight] = createSignal(-1);
  const dynamic = () => {
    const s = state(), failure = s?.aliasFailure;
    return s?.dynamicFavorite?.dynamic ?? (failure?.kind === "dynamic_target" && failure.error.kind === "needs_resolution" ? { template: failure.error.template, class: "file_system" as const } : null);
  };
  const suggestions = createMemo(() => state()?.suggestions);
  const aliasCompletions = createMemo(() => state()?.aliasCompletions);
  createEffect(on(() => [suggestions(), aliasCompletions()], () => setHighlight(-1)));
  const detach = props.requests.attachDialog(owner, () => closeShellDialog(dialog));
  onCleanup(() => { detach(); props.requests.cancelTarget(); });
  // The field is focusable from the first frame (read-only until the
  // selection is ready), so an early Enter lands on it and queues a
  // confirmation instead of activating Cancel (UX audit 2026-11-17, D2).
  onMount(() => { dialog?.showModal(); input?.focus(); });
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
    if (props.requests.dismiss(owner)) return;
    queueMicrotask(() => {
      if (state()) return;
      if (opener?.isConnected) opener.focus(); else props.restoreFocus?.();
    });
  }
  function keydown(event: KeyboardEvent) {
    if (state()?.confirming && event.key !== "Escape") {
      event.stopPropagation();
      if (event.key === "Tab") { trapTabFocus(dialog, event); return; }
      if (event.target instanceof HTMLButtonElement && (event.key === "Enter" || event.key === " ")) return;
      event.preventDefault(); return;
    }
    if (isTextEntryKey(event, composing)) { event.stopPropagation(); return; }
    const aliases = state()?.aliasCompletions;
    if (event.target === input && aliases?.rows?.length && event.key === "Tab" && !event.shiftKey) {
      event.preventDefault(); event.stopPropagation(); props.requests.chooseAliasCompletion(Math.max(0, highlight())); return;
    }
    if (trapTabFocus(dialog, event)) { event.stopPropagation(); return; }
    if (event.key === "Escape" && (state()?.suggestions || aliases)) {
      event.preventDefault(); event.stopPropagation(); props.requests.closeSuggestions(); return;
    }
    if (event.target === input && (state()?.suggestions || aliases) && (event.key === "ArrowDown" || event.key === "ArrowUp")) {
      event.preventDefault(); event.stopPropagation();
      const last = (aliases?.rows?.length ?? state()!.suggestions!.rows.length) - 1;
      setHighlight(current => event.key === "ArrowDown" ? Math.min(last, current + 1) : Math.max(-1, current - 1));
      props.requests.selectSuggestion(state()?.suggestions?.rows[highlight()]);
      dialog?.querySelector('[aria-selected="true"]')?.scrollIntoView?.({ block: "nearest" });
      return;
    }
    if (event.key !== "Enter") return;
    if (event.repeat) { event.preventDefault(); event.stopPropagation(); return; }
    if (event.target instanceof HTMLButtonElement) return;
    event.preventDefault(); event.stopPropagation();
    const row = state()?.suggestions?.rows[highlight()];
    if (event.target === input && aliases?.rows?.[highlight()]) { props.requests.chooseAliasCompletion(highlight()); return; }
    if (event.target === input && row) { void choose(row); return; }
    void props.requests.confirm();
  }
  async function choose(row: FolderSearchRow) {
    const filled = await props.requests.chooseSuggestion(row);
    if (filled && state()?.owner === owner && dialog?.open) input?.focus();
  }
  function reason(row: FolderSearchRow): string {
    const availability = row.destination?.availability;
    switch (availability?.kind) {
      case "available": return "Available";
      case "not_connected": return "Not connected. Open this favorite first.";
      case "needs_repair": case "unsupported": return availability.reason;
      case "not_representable": return "This path cannot be used in the destination field.";
      default: return "This favorite is unavailable.";
    }
  }
  return <dialog ref={dialog} class="shell-overlay transfer-request" aria-labelledby="transfer-request-title"
    onCompositionStart={() => { composing = true; }} onCompositionEnd={() => { composing = false; }}
    onKeyDown={keydown} onCancel={event => { if (state()?.suggestions || state()?.aliasCompletions) { event.preventDefault(); props.requests.closeSuggestions(); } }} onClose={closed}>
    <div class="name-prompt">
      <header class="name-prompt__header"><h2 id="transfer-request-title" class="name-prompt__title">{state()?.operation === "Move" ? "Move" : "Copy"}</h2></header>
      <p class="shell-overlay__hint">{state()?.draft ? transferSummary(state()!.draft!) : "Preparing selection…"}</p>
      <label class="name-prompt__field"><span class="name-prompt__label">Destination</span>
        <input ref={input} class="name-prompt__input" role="combobox" aria-autocomplete="list"
          aria-expanded={!!state()?.suggestions || !!state()?.aliasCompletions?.rows?.length} aria-controls={state()?.suggestions || state()?.aliasCompletions?.rows?.length ? listId : undefined}
          aria-activedescendant={(state()?.suggestions || state()?.aliasCompletions) && highlight() >= 0 ? `${listId}-${highlight()}` : undefined}
          aria-busy={!!state()?.resolvingSuggestion}
          aria-describedby="transfer-request-alias transfer-request-meaning transfer-request-refusal transfer-destination-results" value={state()?.destination ?? ""} readOnly={!state()?.draft || state()?.confirming}
          onInput={e => props.requests.edit(e.currentTarget.value)} autocomplete="off" spellcheck={false} />
      </label>
      <Show when={state()?.aliasCompletions?.rows?.length}><ul id={listId} class="transfer-request__suggestions" role="listbox" aria-label="Alias destinations">
        <For each={state()?.aliasCompletions?.rows}>{(row, index) => <li id={`${listId}-${index()}`} role="option" aria-selected={highlight() === index()}
          class="favorites-picker__row" onPointerDown={event => event.preventDefault()} onClick={() => props.requests.chooseAliasCompletion(index())}>
          <span>{row.insert_text} · {row.label} · {displayPath(row.display)}</span>
        </li>}</For>
      </ul></Show>
      <Show when={state()?.suggestions}>{window => <ul id={listId} class="transfer-request__suggestions" role="listbox" aria-label="Favorite destinations">
        <For each={window().rows}>{(row, index) => <li id={`${listId}-${index()}`} role="option" aria-selected={highlight() === index()}
          class="favorites-picker__row" classList={{ "favorites-picker__row--selected": highlight() === index() }}
          aria-disabled={!row.dynamic && row.destination?.availability.kind !== "available"}
          onPointerDown={event => event.preventDefault()} onClick={() => void choose(row)}>
          <span class="favorites-picker__identity"><span class="favorites-picker__name">{row.name}</span>
            <span class="favorites-picker__path" title={displayPath(row.path)}><Show when={row.dynamic} fallback={displayPath(row.path)}>{dynamic => <><DynamicTemplate template={dynamic().template} /> · Dynamic</>}</Show></span></span>
          <span class="favorites-picker__badges"><Show when={row.group}><span>{row.group}</span></Show>
            <span title={reason(row)}>{reason(row)}</span></span>
        </li>}</For>
      </ul>}</Show>
      <Show when={dynamic()}>{dynamic =>
        <DynamicTargetDetail dynamic={dynamic()} detail={state()?.dynamicDetail} onShow={() => void props.requests.showTarget(dynamic().class === "file_system")} onCancel={() => props.requests.cancelTarget()} />
      }</Show>
      <Show when={state()?.dynamicFavorite && resolvedDestination(state()?.dynamicDetail?.resolution)}><button type="button" class="shell-overlay__btn" disabled={state()?.confirming || state()?.resolvingSuggestion} onClick={() => void choose(state()!.dynamicFavorite!)}>Use target</button></Show>
      <p id="transfer-destination-results" class="shell-overlay__hint" aria-live="polite" data-destination-results>{state()?.resolvingSuggestion
        ? "Checking favorite destination…"
        : state()?.aliasCompletions ? `${state()!.aliasCompletions!.rows?.length ?? 0} alias names.${state()!.aliasCompletions!.more ? " More matches: refine your text." : ""} Tab fills the field.`
        : state()?.suggestions ? `${state()!.suggestions!.rows.length} of ${state()!.suggestions!.total} favorite destinations.${state()!.suggestions!.more ? " More matches: refine your text." : ""} Down selects; Enter fills the field.` : ""}</p>
      <Show when={state()?.suggestionsError}><p class="shell-overlay__error" role="status">{state()?.suggestionsError}</p></Show>
      <p id="transfer-request-alias" class="shell-overlay__hint" aria-live="polite"><Show when={state()?.validation?.alias}>{alias => <>{alias().label} · {alias().text} → {displayPath(alias().display)}{alias().connection_label ? ` · ${alias().connection_label}` : ""}</>}</Show></p>
      <p id="transfer-request-meaning" class="shell-overlay__hint" aria-live="polite">{state()?.validation?.interpretation === "Directory"
        ? "Directory: items keep their original names."
        : state()?.validation?.interpretation === "ExactPath" ? "Exact path: use the last part as the item's new name."
        : state()?.confirmQueued ? "Starting as soon as the destination is checked…" : "Checking destination…"}</p>
      <Show when={state()?.error}><p role="alert">{state()?.error}</p></Show>
      <p id="transfer-request-refusal" class="shell-overlay__error" role="status">{state()?.validation?.refusal ? transferRefusal(state()!.validation!.refusal!) : ""}</p>
      <Show when={state()?.draft}>
        <fieldset class="name-prompt__field transfer-request__options" disabled={state()?.confirming}>
          <legend class="name-prompt__label">Options</legend>
          <label class="name-prompt__field"><span class="name-prompt__label">Filter</span>
            <input class="name-prompt__input" aria-label="Filter" value={state()?.filterInput ?? ""}
              placeholder="*.txt | target/" spellcheck={false} aria-invalid={!!state()?.filterError}
              aria-describedby="transfer-filter-status" onInput={e => void props.requests.editFilter(e.currentTarget.value)} />
          </label>
          <p id="transfer-filter-status" aria-live="polite" class={state()?.filterError ? "shell-overlay__error" : "shell-overlay__hint"}>
            {state()?.filterError ?? (state()?.filter ? filterText(state()!.filter!) : "")}
          </p>
          <label><input type="checkbox" checked={verify()} aria-describedby="transfer-verify-help"
            disabled={state()?.optionsLoading || state()?.validation?.verify !== "Available"}
            onChange={e => props.requests.setVerify(e.currentTarget.checked)} /> Verify</label>
          <p id="transfer-verify-help" class="shell-overlay__hint">
            {verifyUnavailable(state()?.validation?.verify) ?? "Checks the copy Helm wrote before it replaces anything. A disk may serve the read from memory. Copies take about twice as long."}
            <Show when={state()?.validation?.destination_remote}> Verification reads the copy back over the connection.</Show>
          </p>
          <label class="name-prompt__field"><span class="name-prompt__label">Speed limit</span>
            <input class="name-prompt__input" aria-label="Speed limit" value={state()?.speedInput ?? "off"}
              spellcheck={false} aria-invalid={!!state()?.speedError} aria-describedby="transfer-speed-status"
              onInput={e => props.requests.editSpeedLimit(e.currentTarget.value)} />
          </label>
          <p id="transfer-speed-status" class="shell-overlay__error" aria-live="polite">{state()?.speedError}</p>
        </fieldset>
        <Show when={state()?.filter}><p class="shell-overlay__hint">Item count and size are before filtering. Transferred totals will be known after the scan.</p></Show>
        <Show when={verify() || state()?.speedLimit != null}>
          <p class="shell-overlay__hint">{verify() ? "Copies will be verified. " : ""}{state()?.speedLimit != null ? `Limited to ${speedLimitText(state()?.speedLimit)}.` : ""}</p>
        </Show>
      </Show>
      <div class="name-prompt__actions">
        <button type="button" class="name-prompt__btn" onClick={() => closeShellDialog(dialog)}>Cancel</button>
        <button type="button" class="name-prompt__btn name-prompt__btn--primary"
          disabled={invalidOptions() || state()?.optionsLoading || !state()?.validation?.interpretation || (state()?.validation?.refusal != null && state()?.validation?.refusal !== "InterpretationChanged") || state()?.confirming || state()?.resolvingSuggestion}
          onClick={() => void props.requests.confirm()}>{state()?.operation === "Move" ? "Move" : "Copy"}</button>
      </div>
    </div>
  </dialog>;
}
