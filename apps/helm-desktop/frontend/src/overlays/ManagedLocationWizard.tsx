import { createEffect, createMemo, createSignal, For, Match, onCleanup, onMount, Show, Switch } from "solid-js";
import { query } from "../api";
import type { ManagedConfigEdit, ManagedLocationDraft, ManagedReportWindow, ManagedSettingsSnapshot } from "../generated/api";
import { displayPath, displayPathText } from "../nativePath";
import { formatBytes } from "../panel/format";
import { editManagedSettings, locationName, managedSettingsError } from "./managedSettings";

const PREVIEW_ROWS = 15;
type Step = "folder" | "type" | "keep" | "preview";

export function ManagedLocationWizard(props: {
  settings: ManagedSettingsSnapshot;
  busy: boolean;
  onCancel: () => void;
  onSave: (edit: ManagedConfigEdit) => Promise<void>;
}) {
  const firstType = props.settings.kinds?.find(kind => kind.id === "tmp") ?? props.settings.kinds?.[0];
  const [step, setStep] = createSignal<Step>("folder");
  const [path, setPath] = createSignal("");
  const [name, setName] = createSignal<string>();
  const [type, setType] = createSignal(firstType?.id ?? "");
  const [days, setDays] = createSignal(String(firstType?.retainDays ?? ""));
  const [validated, setValidated] = createSignal<string>();
  const [validationError, setValidationError] = createSignal("");
  const [previewError, setPreviewError] = createSignal("");
  const [preview, setPreview] = createSignal<ManagedReportWindow>();
  const [offset, setOffset] = createSignal(0);
  let folderField: HTMLInputElement | undefined;
  let kindField: HTMLSelectElement | undefined;
  let keepField: HTMLInputElement | undefined;
  let nextButton: HTMLButtonElement | undefined;
  let previewHeading: HTMLHeadingElement | undefined;
  let refreshPreview = false;

  const chosen = () => props.settings.kinds?.find(kind => kind.id === type());
  const keepDescription = () => props.settings.descriptions.find(setting => setting.id === "root.<id>.retain_days");
  const pathDescription = () => props.settings.descriptions.find(setting => setting.id === "paths.<id>");
  const id = () => name() ?? locationName(path());
  const draft = createMemo<ManagedLocationDraft>(() => ({
    id: id(), path: path().trim(), mode: "observe", ...(type() ? { kind: type() } : {}),
    ...(chosen()?.retainDays != null && days() !== "" ? { retainDays: Number(days()) } : {}),
  }));
  const key = () => JSON.stringify(draft());
  const kindHasExpiry = () => chosen()?.retainDays != null;
  const ready = () => key() === validated();

  createEffect(() => {
    const current = draft();
    const signature = key();
    setValidated(undefined);
    setValidationError("");
    if (!current.path) return;
    if (current.retainDays != null && (!/^\d+$/.test(days()) || current.retainDays > 0xffffffff)) {
      setValidationError("Enter a whole number of days or leave the field blank for the type default.");
      return;
    }
    let active = true;
    const timer = setTimeout(async () => {
      try {
        await editManagedSettings({ action: "add-location", draft: current }, true);
        if (active) setValidated(signature);
      } catch (error) {
        if (active) setValidationError(managedSettingsError(error));
      }
    }, 175);
    onCleanup(() => { active = false; clearTimeout(timer); });
  });

  createEffect(() => {
    if (step() !== "preview") return;
    const current = draft();
    const start = offset();
    const refresh = refreshPreview;
    refreshPreview = false;
    let active = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    setPreview(undefined);
    setPreviewError("");
    async function read(refresh = false) {
      try {
        const reply = await query({ ManagedSettingsPreview: { draft: current, offset: start, limit: PREVIEW_ROWS, refresh } });
        if (!active) return;
        if (!("ManagedReportWindow" in reply)) throw new Error("Helm did not return a preview. Go back and try again.");
        if (reply.ManagedReportWindow.pending) timer = setTimeout(() => void read(), 150);
        else setPreview(reply.ManagedReportWindow);
      } catch (error) {
        if (active) setPreviewError(managedSettingsError(error));
      }
    }
    void read(refresh);
    onCleanup(() => { active = false; clearTimeout(timer); });
  });

  function navigate(target: Step) {
    if (target === "preview") {
      refreshPreview = true;
      setOffset(0);
    }
    setStep(target);
    queueMicrotask(() => {
      if (target === "folder") folderField?.focus();
      if (target === "type") kindField?.focus();
      if (target === "keep") (keepField ?? nextButton)?.focus();
      if (target === "preview") previewHeading?.focus();
    });
  }

  function next() {
    if (!ready() || props.busy) return;
    if (step() === "folder") navigate("type");
    else if (step() === "type") navigate("keep");
    else if (step() === "keep") navigate("preview");
  }

  function back() {
    if (step() === "type") navigate("folder");
    else if (step() === "keep") navigate("type");
    else if (step() === "preview") navigate("keep");
  }

  onMount(() => folderField?.focus());
  return (
    <form class="managed-settings__wizard" aria-label="Add a managed location" onSubmit={event => {
      event.preventDefault();
      if (step() === "preview") {
        if (preview() && ready() && !props.busy) void props.onSave({ action: "add-location", draft: draft() });
      } else next();
    }}>
      <Switch>
        <Match when={step() === "folder"}>
          <label for="managed-location-path">{pathDescription()?.label ?? "Folder on this machine"}</label>
          <input ref={folderField} id="managed-location-path" data-testid="managed-location-path"
            class="shell-overlay__filter" value={path()} onInput={event => setPath(event.currentTarget.value)}
            autocomplete="off" aria-describedby="managed-location-field-help" aria-invalid={!!validationError()} />
          <p id="managed-location-field-help">{pathDescription()?.allowedValues ?? "Enter the full path to an existing folder."}</p>
          <label for="managed-location-name">Managed location name</label>
          <input id="managed-location-name" class="shell-overlay__filter" value={id()}
            onInput={event => setName(event.currentTarget.value)} autocomplete="off" />
        </Match>
        <Match when={step() === "type"}>
          <label for="managed-location-type">What does this location hold?</label>
          <select ref={kindField} id="managed-location-type" data-testid="managed-location-type"
            class="shell-overlay__filter" onChange={event => {
              setType(event.currentTarget.value);
              setDays(String(chosen()?.retainDays ?? ""));
            }}>
            <For each={props.settings.kinds}>{kind =>
              <option value={kind.id} selected={type() === kind.id}>{kind.label}</option>
            }</For>
          </select>
          <p>{chosen()?.example}</p>
        </Match>
        <Match when={step() === "keep"}>
          <Show when={kindHasExpiry()} fallback={<p>Folders of this type have no age-based expiry.</p>}>
            <label for="managed-location-days">{keepDescription()?.label ?? "Keep for"} (days)</label>
            <input ref={keepField} id="managed-location-days" data-testid="managed-location-days" inputmode="numeric"
              class="shell-overlay__filter" value={days()} onInput={event => setDays(event.currentTarget.value)}
              aria-describedby="managed-location-keep-help" aria-invalid={!!validationError()} />
            <p id="managed-location-keep-help">{keepDescription()?.description} Suggested keep time is {chosen()?.retainDays} days.</p>
          </Show>
        </Match>
        <Match when={step() === "preview"}>
          <h4 ref={previewHeading} tabIndex={-1}>Preview what Helm will report</h4>
          <p>Saving watches this location. No folders are moved or deleted.</p>
          <Show when={previewError()}><p role="alert">{previewError()}</p></Show>
          <Show when={preview()} fallback={<Show when={!previewError()}><p role="status">Reading the folder…</p></Show>}>
            {page => <>
              <p>{page().total} {page().total === 1 ? "folder" : "folders"} found.</p>
              <ul class="managed-settings__preview" aria-label="Folders in preview">
                <For each={page().rows}>{({ folder, group }) => <li>
                  <strong>{displayPath(folder.path)}</strong>
                  <span>{[group, folder.size.state === "known" ? formatBytes(folder.size.bytes) : "Size pending",
                    folder.retainUntil ? `Keep until ${new Date(folder.retainUntil).toLocaleDateString()}` : undefined].filter(Boolean).join(" · ")}</span>
                </li>}</For>
              </ul>
              <For each={page().issues}>{issue => <p>{displayPathText(issue)}</p>}</For>
              <Show when={page().total > PREVIEW_ROWS}>
                <div class="managed-settings__actions">
                  <button type="button" class="shell-overlay__btn" disabled={props.busy || offset() === 0}
                    onClick={() => setOffset(offset() - PREVIEW_ROWS)}>Previous page</button>
                  <button type="button" class="shell-overlay__btn" disabled={props.busy || offset() + PREVIEW_ROWS >= page().total}
                    onClick={() => setOffset(offset() + PREVIEW_ROWS)}>Next page</button>
                </div>
              </Show>
            </>}
          </Show>
        </Match>
      </Switch>
      <Show when={validationError()}><p class="shell-overlay__error" role="alert">{validationError()}</p></Show>
      <Show when={path().trim() && !ready() && !validationError()}><p role="status">Checking the settings…</p></Show>
      <div class="managed-settings__actions">
        <Show when={step() !== "folder"}>
          <button type="button" class="shell-overlay__btn" disabled={props.busy} onClick={back}>Back</button>
        </Show>
        <button type="button" class="shell-overlay__btn" disabled={props.busy} onClick={props.onCancel}>Cancel</button>
        <Show when={step() === "preview"} fallback={
          <button ref={nextButton} type="submit" class="shell-overlay__btn shell-overlay__btn--primary"
            data-testid="managed-location-next" disabled={props.busy || !ready()}>
            {step() === "keep" ? "Preview" : "Next"}
          </button>
        }>
          <button type="submit" class="shell-overlay__btn shell-overlay__btn--primary" data-testid="managed-location-save"
            disabled={props.busy || !ready() || !preview()}>Save location</button>
        </Show>
      </div>
    </form>
  );
}
