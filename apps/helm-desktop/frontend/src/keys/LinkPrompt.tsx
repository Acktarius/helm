import { createSignal, For, onMount, Show } from "solid-js";
import type { LinkOptions, LinkKind } from "../generated/api";
import { trapTabFocus } from "../overlays/focusTrap";
import { displayPath } from "../nativePath";

const kinds = ["symlink", "hardlink", "junction"] as const;
const labels = { symlink: "Symbolic link", hardlink: "Hard link", junction: "Junction" };

export function LinkPrompt(props: {
  initialKind?: LinkKind;
  load: () => Promise<LinkOptions>;
  submit: (args: Record<string, string>) => Promise<void>;
  cancel: () => void;
}) {
  const [options, setOptions] = createSignal<LinkOptions>();
  const [kind, setKind] = createSignal<LinkKind>("symlink");
  const [relative, setRelative] = createSignal(false);
  const [name, setName] = createSignal("");
  const [error, setError] = createSignal("");
  const [busy, setBusy] = createSignal(false);
  let dialog!: HTMLFormElement;

  onMount(async () => {
    dialog.focus();
    try {
      const result = await props.load();
      setKind(props.initialKind ?? result.preferred);
      setName(result.name ?? "");
      setOptions(result);
      dialog.querySelector<HTMLInputElement>("input:checked:not(:disabled)")?.focus();
    } catch (e) { setError(String(e)); }
  });

  const enabled = () => {
    const data = options();
    return data && !busy() && data[kind()].status === "available"
      && (data.count !== 1 || name().trim().length > 0);
  };
  async function submit() {
    if (!enabled()) return;
    setBusy(true);
    try {
      const args: Record<string, string> = { kind: kind() };
      if (options()?.count === 1) args.name = name();
      if (kind() === "symlink") args.target_form = relative() ? "relative" : "absolute";
      await props.submit(args);
    } catch (e) { setError(String(e)); }
    finally { setBusy(false); }
  }
  return <form class="name-prompt" role="dialog" aria-modal="true" aria-label="Create link"
    ref={dialog} tabIndex={-1} onSubmit={e => { e.preventDefault(); void submit(); }}
    onKeyDown={e => {
      e.stopPropagation();
      if (e.key === "Escape") props.cancel();
      trapTabFocus(dialog, e);
    }}>
    <header class="name-prompt__header"><h2 class="name-prompt__title">Create link</h2></header>
    <Show when={options()} fallback={!error() && <p role="status">Checking...</p>}>{data => <>
      <p>Link folder: {displayPath(data().destination)}</p>
      <Show when={data().count > 1} fallback={<p>Target: {displayPath(data().absolute ?? "")}</p>}>
        <p>{data().count} targets selected</p>
      </Show>
      <For each={kinds}>{key => {
        const availability = data()[key];
        return <label><input type="radio" name="kind" checked={key === kind()}
          disabled={availability.status !== "available"} onChange={() => setKind(key)} />
          {labels[key]} {availability.status === "unavailable" ? availability.reason :
            availability.status === "partial" ? `(${availability.incompatible_count} incompatible, change the selection)` : ""}
        </label>;
      }}</For>
      <Show when={data().count === 1}>
        <label class="name-prompt__field">Link name
          <input class="name-prompt__input" value={name()} onInput={e => setName(e.currentTarget.value)} />
        </label>
      </Show>
      <Show when={kind() === "symlink"}>
        <label><input type="checkbox" checked={relative()} disabled={data().count === 1 && !data().relative}
          onChange={e => setRelative(e.currentTarget.checked)} />Store a relative target</label>
        <Show when={data().count === 1}><p>Stored target: {relative() ? data().relative : data().absolute}</p></Show>
      </Show>
    </>}</Show>
    <Show when={error()}><p role="alert">{error()}</p></Show>
    <div class="name-prompt__actions">
      <button type="button" class="name-prompt__btn" onClick={props.cancel}>Cancel</button>
      <button class="name-prompt__btn name-prompt__btn--primary" disabled={!enabled()}>Create</button>
    </div>
  </form>;
}
