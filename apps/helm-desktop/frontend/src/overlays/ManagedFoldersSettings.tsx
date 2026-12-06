import { createEffect, createSignal, For, onCleanup, Show, type JSX } from "solid-js";
import type { ManagedConfigEdit, ManagedSettingDescription, ManagedSettingValue, ManagedSettingsSnapshot } from "../generated/api";
import { ManagedLocationWizard } from "./ManagedLocationWizard";
import { ManagedRetentionReview } from "./ManagedRetentionReview";
import { focusSettingWhenPresent, rafFocusClock } from "./focusSetting";
import {
  ADD_MANAGED_LOCATION, editManagedSettings, isRetentionSetting, managedSettingsError, managedValueContext, toolLabel, toolSettingId,
} from "./managedSettings";
import "./managed-settings.css";

type WriteTracker = <A extends unknown[], R>(write: (...args: A) => Promise<R>) => (...args: A) => Promise<R>;

export function ManagedFoldersSettings(props: {
  snapshot?: ManagedSettingsSnapshot;
  loadError?: string;
  onReload: () => unknown;
  trackWrite: WriteTracker;
}) {
  const [adding, setAdding] = createSignal(false);
  const [saving, setSaving] = createSignal(false);
  const [stopping, setStopping] = createSignal<string>();
  const [reviewing, setReviewing] = createSignal<string>();
  const [failure, setFailure] = createSignal("");
  const [notice, setNotice] = createSignal("");
  let section: HTMLElement | undefined;
  const descriptions = () => new Map(props.snapshot?.descriptions.map(item => [item.id, item]));
  const values = () => props.snapshot?.values ?? [];
  const locations = () => values().filter(value => value.descriptionId === "root.id").map(value => String(value.value));
  const locationPath = (id: string) => values().find(value => value.key === `paths.${id}`)?.value;
  const otherValues = () => values().filter(value => !value.key.startsWith("root.") && !value.key.startsWith("paths."));
  const toolsSource = () => values().find(value => value.key === "profiles")?.source;
  const focus = (id: string) => focusSettingWhenPresent(section, id, rafFocusClock);

  async function save(edit: ManagedConfigEdit, target: string) {
    if (saving()) return;
    setSaving(true);
    setFailure("");
    setNotice("");
    try {
      if (edit.action === "remove-root") await editManagedSettings(edit, true);
      await props.trackWrite(() => editManagedSettings(edit, false))();
      if (edit.action === "add-location") {
        setAdding(false);
        setNotice("Location saved.");
      } else if (edit.action === "remove-root") {
        setStopping(undefined);
        setNotice("Location removed.");
      } else {
        setNotice("Setting saved.");
      }
      setReviewing(undefined);
      await props.onReload();
    } catch (error) {
      setFailure(managedSettingsError(error));
    } finally {
      setSaving(false);
      if (notice()) focus(target);
    }
  }

  function valueControl(value: ManagedSettingValue) {
    const description = descriptions().get(value.descriptionId);
    const snapshot = props.snapshot;
    if (!description || !snapshot) return;
    return <ManagedValueControl value={value} description={description} snapshot={snapshot} locations={locations()}
      busy={saving() || adding() || !!stopping() || (!!reviewing() && reviewing() !== value.key)}
      onReview={open => setReviewing(open ? value.key : undefined)} onSave={edit => save(edit, value.key)} />;
  }

  return (
    <section ref={section} class="managed-settings">
      <h3 class="settings-overlay__panel-title">Managed Folders</h3>
      <p class="settings-overlay__panel-copy">Helm reports what you keep in these locations and lets you review folders before setting any aside.</p>
      <Show when={props.loadError}>
        <p class="shell-overlay__error" role="alert">{props.loadError}</p>
        <button type="button" class="shell-overlay__btn" onClick={props.onReload}>Reload managed settings</button>
      </Show>
      <Show when={props.snapshot} fallback={<Show when={!props.loadError}><p role="status">Loading managed settings…</p></Show>}>
        {snapshot => <>
          <Show when={adding()} fallback={
            <button type="button" class="shell-overlay__btn shell-overlay__btn--primary" data-testid="managed-settings-add"
              data-setting-id={ADD_MANAGED_LOCATION} disabled={saving() || !!stopping() || !!reviewing()} onClick={() => {
                setAdding(true);
                setFailure("");
                setNotice("");
              }}>Add a managed location</button>
          }>
            <ManagedLocationWizard settings={snapshot()} busy={saving()} onCancel={() => {
              setAdding(false);
              setFailure("");
              focus(ADD_MANAGED_LOCATION);
            }} onSave={edit => save(edit, ADD_MANAGED_LOCATION)} />
          </Show>
          <Show when={failure()}><p class="shell-overlay__error" role="alert">{failure()}</p></Show>
          <Show when={notice()}><p role="status">{notice()}</p></Show>

          <For each={locations()}>{id => <section class="managed-settings__location">
            <h4>{id}</h4>
            <For each={values().filter(value => value.key.startsWith(`root.${id}.`) || value.key === `paths.${id}`)}>
              {valueControl}
            </For>
            <Show when={values().find(value => value.key === `root.${id}.id`)?.source.kind !== "project"}>
              <Show when={stopping() === id} fallback={
                <button type="button" class="shell-overlay__btn" data-testid={`managed-location-stop-${id}`}
                  data-setting-id={`managed.stop.${id}`} aria-label={`Stop managing ${id}`}
                  disabled={saving() || adding() || !!stopping() || !!reviewing()} onClick={() => {
                    setStopping(id);
                    setFailure("");
                    setNotice("");
                    focus(`managed.stop.cancel.${id}`);
                  }}>Stop managing</button>
              }>
                <section data-testid="managed-location-stop-confirmation" class="managed-settings__control">
                  <h4>Stop managing {id}?</h4>
                  <Show when={locationPath(id)}>{path => <p>{String(path())}</p>}</Show>
                  <p>This removes the location from Helm’s managed report. Your folders and files stay where they are.</p>
                  <div class="managed-settings__actions">
                    <button type="button" class="shell-overlay__btn" data-setting-id={`managed.stop.cancel.${id}`}
                      disabled={saving()} onClick={() => {
                        setStopping(undefined);
                        setFailure("");
                        focus(`managed.stop.${id}`);
                      }}>Cancel</button>
                    <button type="button" class="shell-overlay__btn" data-testid="managed-location-stop-confirm"
                      disabled={saving()} onClick={() => void save({ action: "remove-root", id }, ADD_MANAGED_LOCATION)}>
                      Confirm stop managing
                    </button>
                  </div>
                </section>
              </Show>
            </Show>
          </section>}</For>

          <Show when={snapshot().tools.length}>
            <section class="managed-settings__location">
              <h4 tabIndex={-1} data-setting-id="managed.tools-heading">Tools</h4>
              <p>Detection checks the active local folder for project files.</p>
              <p>{descriptions().get("profiles")?.riskNote}</p>
              <For each={snapshot().tools}>{tool => <div class="managed-settings__control">
                <div class="managed-settings__actions">
                  <button type="button" class="shell-overlay__btn" role="switch" aria-checked={tool.active}
                    aria-label={toolLabel(tool.id)} data-setting-id={toolSettingId(tool.id)} disabled={saving() || adding() || !!reviewing() || !!stopping()}
                    onClick={() => void save({ action: "set-profile", id: tool.id, active: !tool.active }, toolSettingId(tool.id))}>
                    {toolLabel(tool.id)} {tool.active ? "On" : "Off"}
                  </button>
                  <span>{tool.detected ? "Detected" : "Not detected"}</span>
                  <button type="button" class="shell-overlay__btn settings-reset-btn" disabled={saving() || adding() || !!reviewing() || !!stopping() || !tool.active}
                    aria-label={`Reset ${toolLabel(tool.id)} to default`}
                    onClick={() => void save({ action: "set-profile", id: tool.id, active: false }, toolSettingId(tool.id))}>
                    Reset to default
                  </button>
                </div>
                <p>{tool.description}</p>
                <Show when={toolsSource()}>{source => <Source source={source()} />}</Show>
                <details><summary>Setting id</summary><code>{toolSettingId(tool.id)}</code></details>
              </div>}</For>
            </section>
          </Show>

          <Show when={otherValues().length}>
            <section class="managed-settings__location">
              <h4>Defaults and protection</h4>
              <For each={otherValues()}>{valueControl}</For>
            </section>
          </Show>
        </>}
      </Show>
    </section>
  );
}

function Source(props: { source: ManagedSettingValue["source"] }) {
  return <p class="managed-settings__source">
    {props.source.kind === "default" ? "Default value" : <>From <span>{props.source.path}</span></>}
  </p>;
}

function ManagedValueControl(props: {
  value: ManagedSettingValue;
  description: ManagedSettingDescription;
  snapshot: ManagedSettingsSnapshot;
  locations: string[];
  busy: boolean;
  onReview: (open: boolean) => void;
  onSave: (edit: ManagedConfigEdit) => Promise<void>;
}) {
  const value = () => props.value.value;
  const context = () => managedValueContext(props.value, props.snapshot);
  const label = () => context() && props.value.key.startsWith("kind.") ? `${props.description.label} (${context()})` : props.description.label;
  const fieldId = `managed-setting-${props.value.key}`;
  const source = () => props.value.source;
  const array = () => Array.isArray(value());
  const isProfiles = props.value.key === "profiles";
  const readOnly = () => props.description.id === "root.id" || source().kind === "project" || isProfiles;
  const text = () => Array.isArray(value()) ? (value() as string[]).join("\n") : String(value() ?? "");
  const [input, setInput] = createSignal(text());
  const [validated, setValidated] = createSignal<string>();
  const [error, setError] = createSignal("");
  const [proposal, setProposal] = createSignal<ManagedConfigEdit>();
  const reviewRequired = () => isRetentionSetting(props.value.key);
  const dirty = () => input() !== text();
  const toEdit = (next: string): ManagedConfigEdit => ({
    action: "set", setting: props.value.key,
    value: array() ? JSON.stringify(next.split("\n").filter(line => line.trim() !== ""))
      : next || (props.description.id === "kind.retain_days" ? "none" : "unset"),
  });
  const choices = (): Array<[string, string]> | undefined => {
    if (props.description.id === "root.mode") return [["observe", "Watch existing folders"], ["allocate", "Create folders here"]];
    if (props.description.id === "root.<id>.kind") {
      return [["", "Use each folder’s type"], ...(props.snapshot.kinds ?? []).map(kind => [kind.id, kind.label] as [string, string])];
    }
    if (props.value.key.startsWith("sessions.")) return [["", "Unset"], ...props.locations.map(id => [id, id] as [string, string])];
  };

  createEffect(() => {
    const next = input();
    setValidated(undefined);
    setError("");
    if (readOnly() || !dirty()) return;
    let active = true;
    const timer = setTimeout(async () => {
      try {
        await editManagedSettings(toEdit(next), true);
        if (active) setValidated(next);
      } catch (failure) {
        if (active) setError(managedSettingsError(failure));
      }
    }, 175);
    onCleanup(() => { active = false; clearTimeout(timer); });
  });

  const controlProps = {
    id: fieldId,
    "data-setting-id": props.value.key,
    "aria-describedby": `${fieldId}-help`,
    get "aria-invalid"() { return !!error(); },
    get disabled() { return props.busy || !!proposal(); },
    class: "shell-overlay__filter",
  };

  let control: () => JSX.Element = () => <input {...controlProps} type="text" autocomplete="off"
    value={input()} onInput={event => setInput(event.currentTarget.value)} />;
  if (array()) control = () => <textarea {...controlProps} value={input()}
    onInput={event => setInput(event.currentTarget.value)} />;
  if (choices()) control = () => <select {...controlProps} value={input()}
    onChange={event => setInput(event.currentTarget.value)}>
    <For each={choices()}>{([id, label]) => <option value={id} selected={input() === id}>{label}</option>}</For>
  </select>;

  function reviewOrSave(edit: ManagedConfigEdit) {
    if (reviewRequired()) {
      setProposal(edit);
      props.onReview(true);
    }
    else void props.onSave(edit);
  }

  return <form class="managed-settings__control" onSubmit={event => {
    event.preventDefault();
    if (!props.busy && !proposal() && !readOnly() && dirty() && validated() === input()) reviewOrSave(toEdit(input()));
  }}>
    <Show when={!readOnly()} fallback={<p id={fieldId} tabIndex={0} data-setting-id={props.value.key}>
      <strong>{label()}</strong>{props.description.id !== "root.id" ? ` ${text()}` : ""}
    </p>}>
      <label for={fieldId}>{label()}</label>
      {control()}
    </Show>
    <p id={`${fieldId}-help`}>{props.description.description}</p>
    <Show when={props.description.riskNote}><p>{props.description.riskNote}</p></Show>
    <Source source={source()} />
    <Show when={error()}><p class="shell-overlay__error" role="alert">{error()}</p></Show>
    <Show when={props.description.id === "root.<id>.kind" && text()}>
      <p>Resetting the type also resets Keep for at this location.</p>
    </Show>
    <div class="managed-settings__actions">
      <Show when={!proposal() && !readOnly() && dirty()}>
        <button type="submit" class="shell-overlay__btn" disabled={props.busy || validated() !== input()}
          data-testid={reviewRequired() ? "managed-retention-review" : undefined}>
          {reviewRequired() ? "Preview" : "Save setting"}
        </button>
      </Show>
      <Show when={!proposal() && Object.hasOwn(props.value, "defaultValue")
        && props.value.hasLocationOverride !== false && (!readOnly() || isProfiles)}>
        <button type="button" class="shell-overlay__btn settings-reset-btn" disabled={props.busy || source().kind === "default"}
          aria-label={`Reset ${label()} to default`} onClick={() => reviewOrSave({ action: "reset", setting: props.value.key })}>
          Reset to default
        </button>
      </Show>
    </div>
    <Show when={proposal()} keyed>
      {edit => <ManagedRetentionReview edit={edit} busy={props.busy} onSave={() => void props.onSave(edit)} onBack={() => {
        setProposal(undefined);
        props.onReview(false);
        queueMicrotask(() => document.getElementById(fieldId)?.focus());
      }} />}
    </Show>
    <details><summary>Setting id</summary><code>{props.value.key}</code><p>{props.description.allowedValues}</p>
      <p>Default {props.description.default}</p></details>
  </form>;
}
