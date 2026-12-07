import { createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { query } from "../api";
import type { ManagedConfigEdit, ManagedFolderGroup, ManagedReportWindow } from "../generated/api";
import { displayPath, displayPathText } from "../nativePath";
import { Glyph } from "./Glyph";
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

  return (
    <section data-testid="managed-retention-preview" class="managed-review">
      <div class="managed-review__head">
        <h4 ref={heading} tabIndex={-1} class="managed-review__title">Review proposed keep time</h4>
        <p class="managed-control__help">
          These are the affected folders as Helm would report them. Saving this setting only updates the configuration.
        </p>
      </div>
      <Show when={error()}>
        <p role="alert" class="managed-control__error">
          <Glyph name="warning" class="managed-control__error-icon" />
          <span>{error()}</span>
        </p>
      </Show>
      <Show
        when={page()}
        fallback={
          <Show when={!error()}>
            <div class="managed-loading managed-loading--compact" role="status">
              <span class="action-spinner" aria-hidden="true" />
              <span>Reading affected folders…</span>
            </div>
          </Show>
        }
      >
        {result => <>
          <p class="managed-preview-count">
            {result().total === 0
              ? "No folders currently match this change."
              : `${result().total} affected ${result().total === 1 ? "folder" : "folders"}.`}
          </p>
          <Show when={result().rows.length > 0}>
            <ul class="managed-settings__preview" aria-label="Affected folders">
              <For each={result().rows}>{({ folder, group }) => (
                <li class="managed-preview-row">
                  <div class="managed-preview-row__top">
                    <strong class="managed-preview-row__path">{displayPath(folder.path)}</strong>
                    <span class={`managed-group-pill managed-group-pill--${group}`}>{GROUPS[group]}</span>
                  </div>
                  <span class="managed-preview-row__meta">
                    {folder.retainUntil ? `Keep until ${new Date(folder.retainUntil).toLocaleDateString()}` : "No keep date"}
                  </span>
                  <Show when={folder.reasons.length > 0}>
                    <div class="managed-preview-row__reasons">
                      <For each={folder.reasons}>{reason => (
                        <span class="managed-preview-row__reason">{displayPathText(reason)}</span>
                      )}</For>
                    </div>
                  </Show>
                </li>
              )}</For>
            </ul>
          </Show>
          <For each={result().issues}>{issue => (
            <p class="managed-note managed-note--inline">
              <Glyph name="warning" class="managed-note__icon" />
              <span>{displayPathText(issue)}</span>
            </p>
          )}</For>
          <Show when={result().total > PAGE_SIZE}>
            <div class="managed-settings__actions">
              <button
                type="button"
                class="shell-overlay__btn"
                disabled={props.busy || result().offset === 0}
                onClick={() => void load(result().offset - PAGE_SIZE)}
              >Previous page</button>
              <button
                type="button"
                class="shell-overlay__btn"
                disabled={props.busy || result().offset + PAGE_SIZE >= result().total}
                onClick={() => void load(result().offset + PAGE_SIZE)}
              >Next page</button>
            </div>
          </Show>
        </>}
      </Show>
      <div class="managed-review__foot">
        <button type="button" class="shell-overlay__btn" disabled={props.busy} onClick={props.onBack}>Back to setting</button>
        <button
          type="button"
          class="shell-overlay__btn shell-overlay__btn--primary"
          data-testid="managed-retention-save"
          disabled={!page() || props.busy}
          onClick={props.onSave}
        >Save setting</button>
      </div>
    </section>
  );
}
