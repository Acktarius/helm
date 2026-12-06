import { createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { query } from "../api";
import type { ManagedConfigEdit, ManagedFolderGroup, ManagedReportWindow } from "../generated/api";
import { displayPath, displayPathText } from "../nativePath";
import { managedSettingsError } from "./managedSettings";

const PAGE_SIZE = 15;
const GROUPS: Record<ManagedFolderGroup, string> = {
  reclaimable: "Reclaimable", active: "Active", blocked: "Blocked", worktrees: "Worktrees", caches: "Caches",
};

export function ManagedRetentionReview(props: {
  edit: ManagedConfigEdit;
  busy: boolean;
  onSave: () => void;
  onBack: () => void;
}) {
  const [page, setPage] = createSignal<ManagedReportWindow>();
  const [error, setError] = createSignal("");
  let timer: ReturnType<typeof setTimeout> | undefined;
  let heading: HTMLHeadingElement | undefined;
  let disposed = false;

  async function load(offset: number, refresh = false) {
    setPage(undefined);
    setError("");
    try {
      const reply = await query({ ManagedRetentionPreview: { edit: props.edit, offset, limit: PAGE_SIZE, refresh } });
      if (disposed) return;
      if (!("ManagedReportWindow" in reply)) throw new Error("Helm did not return this preview. Go back and try again.");
      if (reply.ManagedReportWindow.pending) timer = setTimeout(() => void load(offset), 150);
      else setPage(reply.ManagedReportWindow);
    } catch (failure) {
      if (!disposed) setError(managedSettingsError(failure));
    }
  }

  onMount(() => {
    heading?.focus();
    void load(0, true);
  });
  onCleanup(() => { disposed = true; clearTimeout(timer); });

  return <section data-testid="managed-retention-preview" class="managed-settings__control">
    <h4 ref={heading} tabIndex={-1}>Review proposed keep time</h4>
    <p>These are the affected folders as Helm would report them. Saving this setting only updates the configuration.</p>
    <Show when={error()}><p role="alert" class="shell-overlay__error">{error()}</p></Show>
    <Show when={page()} fallback={<Show when={!error()}><p role="status">Reading affected folders…</p></Show>}>
      {result => <>
        <p>{result().total === 0 ? "No folders currently match this change." : `${result().total} affected ${result().total === 1 ? "folder" : "folders"}.`}</p>
        <ul class="managed-settings__preview" aria-label="Affected folders">
          <For each={result().rows}>{({ folder, group }) => <li>
            <strong>{displayPath(folder.path)}</strong>
            <span>{GROUPS[group]} · {folder.retainUntil
              ? `Keep until ${new Date(folder.retainUntil).toLocaleDateString()}` : "No keep date"}</span>
            <For each={folder.reasons}>{reason => <span>{displayPathText(reason)}</span>}</For>
          </li>}</For>
        </ul>
        <For each={result().issues}>{issue => <p>{displayPathText(issue)}</p>}</For>
        <Show when={result().total > PAGE_SIZE}>
          <div class="managed-settings__actions">
            <button type="button" class="shell-overlay__btn" disabled={props.busy || result().offset === 0}
              onClick={() => void load(result().offset - PAGE_SIZE)}>Previous page</button>
            <button type="button" class="shell-overlay__btn" disabled={props.busy || result().offset + PAGE_SIZE >= result().total}
              onClick={() => void load(result().offset + PAGE_SIZE)}>Next page</button>
          </div>
        </Show>
      </>}
    </Show>
    <div class="managed-settings__actions">
      <button type="button" class="shell-overlay__btn" disabled={props.busy} onClick={props.onBack}>Back to setting</button>
      <button type="button" class="shell-overlay__btn shell-overlay__btn--primary" data-testid="managed-retention-save"
        disabled={!page() || props.busy} onClick={props.onSave}>Save setting</button>
    </div>
  </section>;
}
