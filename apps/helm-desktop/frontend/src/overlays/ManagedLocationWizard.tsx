import { createEffect, createMemo, createSignal, For, Match, onCleanup, onMount, Show, Switch } from "solid-js";
import { pickFolder, query } from "../api";
import type {
  ManagedConfigEdit,
  ManagedLocationDraft,
  ManagedReportWindow,
  ManagedSettingsSnapshot,
  ManagedWiringItem,
} from "../generated/api";
import { displayPath, displayPathText } from "../nativePath";
import { formatBytes } from "../panel/format";
import { Glyph } from "./Glyph";
import { editManagedSettings, locationName, managedSettingsError } from "./managedSettings";
import { runWiring, SYSTEM_TEMP_WARNING, wiringStateLabel } from "./ManagedToolWiring";

const PREVIEW_ROWS = 15;
type Step = "folder" | "type" | "keep" | "preview";
type KindScope = "all" | "selected" | "one";
const STEPS: readonly { id: Step; label: string }[] = [
  { id: "folder", label: "Folder" },
  { id: "type", label: "Type" },
  { id: "keep", label: "Keep time" },
  { id: "preview", label: "Preview" },
];

export interface ManagedWizardSaveOptions {
  pinToFavorites: boolean;
  /** Tool wiring to apply after saving (absent: none). */
  wiring?: { only: string[]; systemTemp?: boolean };
}

/** Wiring the wizard offers as a choice; the session folders always come along. */
const wiringChoice = (item: ManagedWiringItem) =>
  ["user-env", "system-temp", "claude-hook"].includes(item.id) || item.id.startsWith("shell-hook:");

export function ManagedLocationWizard(props: {
  settings: ManagedSettingsSnapshot;
  busy: boolean;
  onCancel: () => void;
  onSave: (edit: ManagedConfigEdit, options?: ManagedWizardSaveOptions) => Promise<void>;
}) {
  const firstType = props.settings.kinds?.find(kind => kind.id === "tmp") ?? props.settings.kinds?.[0];
  const [step, setStep] = createSignal<Step>("folder");
  const [path, setPath] = createSignal("");
  const [name, setName] = createSignal<string>();
  const [custom, setCustom] = createSignal(false);
  const [customScope, setScope] = createSignal<KindScope>("all");
  const [selectedKinds, setSelectedKinds] = createSignal<string[]>(
    (props.settings.kinds ?? []).slice(0, 2).map(k => k.id),
  );
  const [type, setType] = createSignal(firstType?.id ?? "");
  const [configureTools, setAutoTools] = createSignal(true);
  const [pinFavorite, setPinFavorite] = createSignal(false);
  const [customDays, setDays] = createSignal("");
  const [pickingFolder, setPickingFolder] = createSignal(false);
  const [validated, setValidated] = createSignal<string>();
  const [validationError, setValidationError] = createSignal("");
  const [previewError, setPreviewError] = createSignal("");
  const [preview, setPreview] = createSignal<ManagedReportWindow>();
  const [offset, setOffset] = createSignal(0);
  const [wiring, setWiring] = createSignal<ManagedWiringItem[]>();
  const [wiringError, setWiringError] = createSignal("");
  const [wiringChecked, setWiringChecked] = createSignal<string[]>([]);
  let folderField: HTMLInputElement | undefined;
  let kindField: HTMLSelectElement | undefined;
  let scopeAllField: HTMLInputElement | undefined;
  let keepField: HTMLInputElement | undefined;
  let nextButton: HTMLButtonElement | undefined;
  let previewHeading: HTMLHeadingElement | undefined;
  let refreshPreview = false;

  const scope = () => custom() ? customScope() : "all";
  const autoTools = () => custom() && configureTools();
  const days = () => custom() ? customDays() : "";
  const steps = createMemo(() => custom() ? STEPS : STEPS.filter(item => item.id === "folder" || item.id === "preview"));
  const chosen = () => props.settings.kinds?.find(kind => kind.id === type());
  const keepDescription = () => props.settings.descriptions.find(setting => setting.id === "root.<id>.retain_days");
  const pathDescription = () => props.settings.descriptions.find(setting => setting.id === "paths.<id>");
  const id = () => name() ?? locationName(path());
  const isUnified = () => scope() === "all" || scope() === "selected";
  const kindHasExpiry = () => isUnified() || chosen()?.retainDays != null;
  const draft = createMemo<ManagedLocationDraft>(() => {
    const trimmed = path().trim();
    const base: ManagedLocationDraft = {
      id: id(),
      path: trimmed,
      mode: isUnified() ? "allocate" : "observe",
    };
    if (scope() === "all") {
      base.kinds = ["all"];
      base.layout = "by-kind";
      if (autoTools()) base.autoConfigureTools = true;
    } else if (scope() === "selected") {
      base.kinds = selectedKinds();
      base.layout = "by-kind";
      if (autoTools()) base.autoConfigureTools = true;
    } else if (type()) {
      base.kind = type();
    }
    if (kindHasExpiry() && days() !== "") {
      base.retainDays = Number(days());
    }
    return base;
  });
  const key = () => JSON.stringify(draft());
  const ready = () => key() === validated() && (scope() !== "selected" || selectedKinds().length > 0);
  const stepIndex = () => steps().findIndex(item => item.id === step());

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

  createEffect(() => {
    if (step() !== "preview" || !isUnified() || !autoTools() || wiring()) return;
    let active = true;
    setWiringError("");
    runWiring({ action: "status" })
      .then(report => {
        if (!active) return;
        const items = report.items.filter(wiringChoice);
        setWiring(items);
        setWiringChecked(items.filter(item => item.id !== "system-temp" && item.state !== "unsupported").map(item => item.id));
      })
      .catch(error => {
        if (active) setWiringError(managedSettingsError(error));
      });
    onCleanup(() => { active = false; });
  });

  /** Saving waits for the wiring check, so a checked item is never skipped. */
  const wiringPending = () => isUnified() && autoTools() && !wiring() && !wiringError();

  const toggleWiring = (id: string) =>
    setWiringChecked(list => (list.includes(id) ? list.filter(item => item !== id) : [...list, id]));

  /** In the order Helm listed the items. */
  const wiringOption = (): ManagedWizardSaveOptions["wiring"] => {
    const checked = wiringChecked();
    const only = (wiring() ?? []).map(item => item.id).filter(id => checked.includes(id));
    if (!isUnified() || !autoTools() || only.length === 0) return undefined;
    return only.includes("system-temp") ? { only: [...only, "folders"], systemTemp: true } : { only: [...only, "folders"] };
  };

  function selectKind(kindId: string) {
    setType(kindId);
    const nextKind = props.settings.kinds?.find(kind => kind.id === kindId);
    setDays(String(nextKind?.retainDays ?? ""));
  }

  function toggleSelectedKind(kindId: string) {
    setSelectedKinds(prev =>
      prev.includes(kindId) ? prev.filter(item => item !== kindId) : [...prev, kindId],
    );
  }

  function navigate(target: Step) {
    if (target === "preview") {
      refreshPreview = true;
      setOffset(0);
    }
    setStep(target);
    queueMicrotask(() => {
      if (target === "folder") folderField?.focus();
      if (target === "type") (scope() === "one" ? kindField : scopeAllField)?.focus();
      if (target === "keep") (keepField ?? nextButton)?.focus();
      if (target === "preview") previewHeading?.focus();
    });
  }

  function next() {
    if (!ready() || props.busy) return;
    const target = steps()[stepIndex() + 1];
    if (target) navigate(target.id);
  }

  function back() {
    const target = steps()[stepIndex() - 1];
    if (target) navigate(target.id);
  }

  async function browseFolder() {
    if (pickingFolder() || props.busy) return;
    setPickingFolder(true);
    try {
      const picked = await pickFolder("Choose managed location folder");
      if (picked) {
        setPath(displayPath(picked));
      }
    } catch (error) {
      setValidationError(managedSettingsError(error));
    } finally {
      setPickingFolder(false);
    }
  }

  onMount(() => folderField?.focus());

  return (
    <form
      class="managed-settings__wizard"
      aria-label="Add a managed location"
      onSubmit={event => {
        event.preventDefault();
        if (step() === "preview") {
          if (preview() && ready() && !props.busy && !wiringPending()) {
            void props.onSave(
              { action: "add-location", draft: draft() },
              { pinToFavorites: pinFavorite(), ...(wiringOption() ? { wiring: wiringOption() } : {}) },
            );
          }
        } else next();
      }}
    >
      <div class="managed-wizard__head">
        <div class="managed-wizard__title-row">
          <Glyph name="folderPlus" class="managed-wizard__title-icon" />
          <h4 class="managed-wizard__title">Add a managed location</h4>
        </div>
        <ol class="managed-stepper" aria-label="Setup steps">
          <For each={steps()}>{(item, index) => (
            <li
              class="managed-stepper__step"
              classList={{
                "managed-stepper__step--current": index() === stepIndex(),
                "managed-stepper__step--done": index() < stepIndex(),
              }}
              aria-current={index() === stepIndex() ? "step" : undefined}
            >
              <span class="managed-stepper__num" aria-hidden="true">
                <Show when={index() < stepIndex()} fallback={index() + 1}>
                  <Glyph name="check" class="managed-stepper__check" />
                </Show>
              </span>
              <span>{item.label}</span>
            </li>
          )}</For>
        </ol>
      </div>

      <div class="managed-wizard__body">
        <Switch>
          <Match when={step() === "folder"}>
            <div class="managed-wizard__field">
              <label for="managed-location-path" class="managed-control__label">
                {pathDescription()?.label ?? "Folder on this machine"}
              </label>
              <div class="managed-path-row">
                <input
                  ref={folderField}
                  id="managed-location-path"
                  data-testid="managed-location-path"
                  class="shell-overlay__filter managed-input"
                  placeholder="e.g. C:\Scratch or /tmp/scratch"
                  spellcheck={false}
                  value={path()}
                  onInput={event => setPath(event.currentTarget.value)}
                  autocomplete="off"
                  aria-describedby="managed-location-field-help"
                  aria-invalid={!!validationError()}
                />
                <button
                  type="button"
                  class="shell-overlay__btn managed-btn-with-icon"
                  data-testid="managed-location-browse"
                  disabled={props.busy || pickingFolder()}
                  onClick={() => void browseFolder()}
                >
                  <Glyph name="dirOpen" class="managed-btn-icon" />
                  {pickingFolder() ? "Opening…" : "Browse…"}
                </button>
              </div>
              <p id="managed-location-field-help" class="managed-control__help">
                {pathDescription()?.allowedValues ?? "Enter or browse for the full path to an existing folder."}
              </p>
            </div>
            <div class="managed-wizard__field">
              <label for="managed-location-name" class="managed-control__label">Name</label>
              <input
                id="managed-location-name"
                class="shell-overlay__filter managed-input"
                value={id()}
                onInput={event => setName(event.currentTarget.value)}
                autocomplete="off"
              />
              <p class="managed-control__help">
                Helm suggests a name from the folder you choose.
              </p>
            </div>
            <label class="managed-check-card">
              <input
                type="checkbox"
                data-testid="managed-customize"
                checked={custom()}
                onChange={event => setCustom(event.currentTarget.checked)}
              />
              <span class="managed-check-card__body">
                <span class="managed-control__label">Customize folder types, keep times and tools</span>
                <span class="managed-control__help">
                  Leave this off to group folders by type and use the default keep times.
                </span>
              </span>
            </label>
          </Match>

          <Match when={step() === "type"}>
            <fieldset class="managed-wizard__fieldset">
              <legend class="managed-control__label">What should this managed location hold?</legend>
              <div class="managed-scope-options">
                <label class="managed-scope-card" classList={{ "managed-scope-card--selected": scope() === "all" }}>
                  <input
                    ref={scopeAllField}
                    type="radio"
                    name="managed-scope"
                    data-testid="managed-scope-all"
                    checked={scope() === "all"}
                    onChange={() => { setScope("all"); setDays(""); }}
                  />
                  <span class="managed-scope-card__body">
                    <span class="managed-scope-card__title">
                      All types <span class="managed-pill managed-pill--active">Recommended</span>
                    </span>
                    <span class="managed-scope-card__desc">
                      Organizes temporary, scratch, caches, evidence, and worktrees into subfolders.
                    </span>
                  </span>
                </label>
                <label class="managed-scope-card" classList={{ "managed-scope-card--selected": scope() === "selected" }}>
                  <input
                    type="radio"
                    name="managed-scope"
                    data-testid="managed-scope-selected"
                    checked={scope() === "selected"}
                    onChange={() => { setScope("selected"); setDays(""); }}
                  />
                  <span class="managed-scope-card__body">
                    <span class="managed-scope-card__title">Selected types</span>
                    <span class="managed-scope-card__desc">
                      Pick a subset of folder types to store in subfolders here.
                    </span>
                  </span>
                </label>
                <label class="managed-scope-card" classList={{ "managed-scope-card--selected": scope() === "one" }}>
                  <input
                    type="radio"
                    name="managed-scope"
                    data-testid="managed-scope-one"
                    checked={scope() === "one"}
                    onChange={() => {
                      setScope("one");
                      setDays(String(chosen()?.retainDays ?? ""));
                    }}
                  />
                  <span class="managed-scope-card__body">
                    <span class="managed-scope-card__title">One type (flat folder)</span>
                    <span class="managed-scope-card__desc">
                      Watch an existing folder holding one type of files without subfolders.
                    </span>
                  </span>
                </label>
              </div>
            </fieldset>

            <Show when={scope() === "selected"}>
              <div class="managed-kind-grid" role="group" aria-label="Choose folder types">
                <For each={props.settings.kinds}>{kind => {
                  const checked = () => selectedKinds().includes(kind.id);
                  return (
                    <label
                      class="managed-kind-card"
                      classList={{ "managed-kind-card--selected": checked() }}
                    >
                      <span class="managed-kind-card__head">
                        <span class="managed-kind-card__check-label">
                          <input
                            type="checkbox"
                            data-testid={`managed-kind-check-${kind.id}`}
                            checked={checked()}
                            onChange={() => toggleSelectedKind(kind.id)}
                          />
                          <strong>{kind.label}</strong>
                        </span>
                        <Show when={kind.retainDays != null}>
                          <span class="managed-pill">{kind.retainDays}d</span>
                        </Show>
                      </span>
                      <span class="managed-kind-card__example">{kind.example}</span>
                    </label>
                  );
                }}</For>
              </div>
            </Show>

            <Show when={scope() === "one"}>
              <div class="managed-wizard__field">
                <label for="managed-location-type" class="managed-control__label">Folder type</label>
                <select
                  ref={kindField}
                  id="managed-location-type"
                  data-testid="managed-location-type"
                  class="shell-overlay__filter managed-select"
                  value={type()}
                  onChange={event => selectKind(event.currentTarget.value)}
                >
                  <For each={props.settings.kinds}>{kind =>
                    <option value={kind.id} selected={type() === kind.id}>{kind.label}</option>
                  }</For>
                </select>
                <Show when={chosen()?.example}>
                  {example => <p class="managed-control__help">{example()}</p>}
                </Show>
              </div>
            </Show>

            <Show when={isUnified()}>
              <label class="managed-check-card">
                <input
                  type="checkbox"
                  data-testid="managed-location-auto-tools"
                  checked={autoTools()}
                  onChange={event => setAutoTools(event.currentTarget.checked)}
                />
                <span class="managed-check-card__body">
                  <span class="managed-control__label">
                    Auto-configure tools (Cargo, npm/pnpm, Go, Gradle, pip/uv, Playwright, Helm terminals)
                  </span>
                  <span class="managed-control__help">
                    Wires unset session paths to this root, enables bundled tool profiles, and passes them into Helm terminals and Command Dock.
                  </span>
                </span>
              </label>
            </Show>
          </Match>

          <Match when={step() === "keep"}>
            <Show
              when={kindHasExpiry()}
              fallback={
                <div class="managed-note">
                  <Glyph name="info" class="managed-note__icon" />
                  <span>Folders of this type have no age-based expiry.</span>
                </div>
              }
            >
              <div class="managed-wizard__field">
                <label for="managed-location-days" class="managed-control__label">
                  {keepDescription()?.label ?? "Keep for"} (days)
                </label>
                <div class="managed-field-wrap">
                  <input
                    ref={keepField}
                    id="managed-location-days"
                    data-testid="managed-location-days"
                    inputmode="numeric"
                    class="shell-overlay__filter managed-input--days"
                    value={days()}
                    onInput={event => setDays(event.currentTarget.value)}
                    aria-describedby="managed-location-keep-help"
                    aria-invalid={!!validationError()}
                  />
                  <span class="managed-field-unit">days</span>
                </div>
                <p id="managed-location-keep-help" class="managed-control__help">
                  {isUnified()
                    ? "Optional override in whole days for timed folders in this root. Leave blank to use each type’s own keep time (caches stay until you clean them)."
                    : `${keepDescription()?.description ?? ""} Suggested keep time is ${chosen()?.retainDays ?? ""} days.`}
                </p>
              </div>
            </Show>
          </Match>

          <Match when={step() === "preview"}>
            <h4 ref={previewHeading} tabIndex={-1} class="managed-wizard__preview-title">
              Review this location
            </h4>
            <div class="managed-draft-summary">
              <span class="managed-pill">{id()}</span>
              <span class="managed-draft-summary__path" title={displayPath(path().trim())}>{displayPath(path().trim())}</span>
              <Show when={scope() === "all"}>
                <span class="managed-pill">All types</span>
              </Show>
              <Show when={scope() === "selected"}>
                <span class="managed-pill">{selectedKinds().join(", ")}</span>
              </Show>
              <Show when={scope() === "one" && chosen()}>
                {k => <span class="managed-pill">{k().label}</span>}
              </Show>
              <Show when={isUnified() && autoTools()}>
                <span class="managed-pill">Auto-configure tools</span>
              </Show>
              <Show when={kindHasExpiry() && days()}>
                <span class="managed-pill">{days()} days</span>
              </Show>
            </div>
            <Show when={!custom()}>
              <p class="managed-control__help">
                Helm will use this location for any missing session folders and turn on managed folders for
                new Helm terminals and commands. Saving won’t move or delete files or install shell hooks.
              </p>
            </Show>
            <label class="managed-check-card">
              <input
                type="checkbox"
                data-testid="managed-location-pin-favorite"
                checked={pinFavorite()}
                onChange={event => setPinFavorite(event.currentTarget.checked)}
              />
              <span class="managed-check-card__body">
                <span class="managed-control__label">Pin this managed location to Favorites</span>
                <span class="managed-control__help">Adds a shortcut to the Favorites menu for quick access.</span>
              </span>
            </label>
            <Show when={isUnified() && autoTools()}>
              <fieldset class="managed-check-card managed-wizard__wiring" data-testid="managed-location-wiring">
                <legend class="managed-control__label">Set up tool wiring after saving</legend>
                <Show when={wiringError()}>
                  <p class="managed-control__error" role="alert">
                    <Glyph name="warning" class="managed-control__error-icon" />
                    <span>
                      Tool wiring could not be checked: {wiringError()}. You can set it up later under Tool wiring.
                    </span>
                  </p>
                </Show>
                <Show when={!wiring() && !wiringError()}>
                  <span class="managed-control__help">Checking tool wiring…</span>
                </Show>
                <For each={wiring()}>
                  {item => (
                    <label class="managed-wiring__option">
                      <input
                        type="checkbox"
                        data-testid={`managed-location-wiring-${item.id}`}
                        checked={wiringChecked().includes(item.id)}
                        disabled={item.state === "unsupported"}
                        onChange={() => toggleWiring(item.id)}
                      />
                      <span>{item.label}</span>
                      <span class="managed-pill">{wiringStateLabel(item.state)}</span>
                    </label>
                  )}
                </For>
                <Show when={wiringChecked().includes("system-temp")}>
                  <span class="managed-control__help managed-wiring__warning">{SYSTEM_TEMP_WARNING}</span>
                </Show>
              </fieldset>
            </Show>
            <p class="managed-note">
              <Glyph name="info" class="managed-note__icon" />
              <span>Saving sets up this location without moving or deleting any existing folders. You can run Scan &amp; Move afterward.</span>
            </p>
            <Show when={previewError()}>
              <p class="managed-control__error" role="alert">
                <Glyph name="warning" class="managed-control__error-icon" />
                <span>{previewError()}</span>
              </p>
            </Show>
            <Show
              when={preview()}
              fallback={
                <Show when={!previewError()}>
                  <div class="managed-loading" role="status">
                    <span class="action-spinner" aria-hidden="true" />
                    <span>Reading the folder…</span>
                  </div>
                </Show>
              }
            >
              {page => <>
                <p class="managed-preview-count">
                  {page().total} {page().total === 1 ? "folder" : "folders"} found.
                </p>
                <Show when={page().rows.length > 0}>
                  <ul class="managed-settings__preview" aria-label="Folders in preview">
                    <For each={page().rows}>{({ folder, group }) => (
                      <li class="managed-preview-row">
                        <div class="managed-preview-row__top">
                          <strong class="managed-preview-row__path">{displayPath(folder.path)}</strong>
                          <span class={`managed-group-pill managed-group-pill--${group}`}>{group}</span>
                        </div>
                        <span class="managed-preview-row__meta">
                          {[
                            folder.size.state === "known" ? formatBytes(folder.size.bytes) : "Size pending",
                            folder.retainUntil ? `Keep until ${new Date(folder.retainUntil).toLocaleDateString()}` : undefined,
                          ].filter(Boolean).join(" · ")}
                        </span>
                      </li>
                    )}</For>
                  </ul>
                </Show>
                <For each={page().issues}>{issue => (
                  <p class="managed-note managed-note--inline">
                    <Glyph name="warning" class="managed-note__icon" />
                    <span>{displayPathText(issue)}</span>
                  </p>
                )}</For>
                <Show when={page().total > PREVIEW_ROWS}>
                  <div class="managed-settings__actions">
                    <button
                      type="button"
                      class="shell-overlay__btn"
                      disabled={props.busy || offset() === 0}
                      onClick={() => setOffset(offset() - PREVIEW_ROWS)}
                    >Previous page</button>
                    <button
                      type="button"
                      class="shell-overlay__btn"
                      disabled={props.busy || offset() + PREVIEW_ROWS >= page().total}
                      onClick={() => setOffset(offset() + PREVIEW_ROWS)}
                    >Next page</button>
                  </div>
                </Show>
              </>}
            </Show>
          </Match>
        </Switch>

        <Show when={validationError()}>
          <p class="managed-control__error" role="alert">
            <Glyph name="warning" class="managed-control__error-icon" />
            <span>{validationError()}</span>
          </p>
        </Show>
        <Show when={path().trim() && !ready() && !validationError()}>
          <div class="managed-loading managed-loading--compact" role="status">
            <span class="action-spinner" aria-hidden="true" />
            <span>Checking the settings…</span>
          </div>
        </Show>
      </div>

      <div class="managed-wizard__foot">
        <div class="managed-settings__actions">
          <Show when={step() !== "folder"}>
            <button type="button" class="shell-overlay__btn" disabled={props.busy} onClick={back}>Back</button>
          </Show>
        </div>
        <div class="managed-settings__actions">
          <button type="button" class="shell-overlay__btn" disabled={props.busy} onClick={props.onCancel}>Cancel</button>
          <Show
            when={step() === "preview"}
            fallback={
              <button
                ref={nextButton}
                type="submit"
                class="shell-overlay__btn shell-overlay__btn--primary"
                data-testid="managed-location-next"
                disabled={props.busy || !ready()}
              >
                {steps()[stepIndex() + 1]?.id === "preview" ? "Preview" : "Next"}
              </button>
            }
          >
            <button
              type="submit"
              class="shell-overlay__btn shell-overlay__btn--primary"
              data-testid="managed-location-save"
              disabled={props.busy || !ready() || !preview() || wiringPending()}
            >Save location</button>
          </Show>
        </div>
      </div>
    </form>
  );
}
