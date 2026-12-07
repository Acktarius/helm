import { createEffect, createSignal, For, onCleanup, Show, type JSX } from "solid-js";
import { query } from "../api";
import { execute } from "../coreCommandGateway";
import type {
  FavoritePathSegment, FavoritePlaceTarget,
  ManagedConfigEdit, ManagedSettingDescription, ManagedSettingValue,
  ManagedSettingsSnapshot, ManagedShellHookAction, ManagedShellHookReport,
  ManagedShellHookShell,
} from "../generated/api";
import { displayPath } from "../nativePath";
import { Glyph } from "./Glyph";
import { ManagedLocationWizard, type ManagedWizardSaveOptions } from "./ManagedLocationWizard";
import { ManagedRetentionReview } from "./ManagedRetentionReview";
import { focusSettingWhenPresent, rafFocusClock } from "./focusSetting";
import {
  ADD_MANAGED_LOCATION,
  SCHEDULE_DAILY_SETTING,
  editManagedSettings,
  isAutomaticCleanupSetting,
  isRetentionSetting,
  managedSettingsError,
  managedValueContext,
  setManagedSchedule,
  toolLabel,
  toolSettingId,
} from "./managedSettings";
import "./managed-settings.css";

type WriteTracker = <A extends unknown[], R>(write: (...args: A) => Promise<R>) => (...args: A) => Promise<R>;

const LOCATION_FIELD_ORDER: Record<string, number> = {
  "paths.<id>": 0,
  "root.mode": 1,
  "root.<id>.kind": 2,
  "root.<id>.retain_days": 3,
  "root.<id>.quarantine_days": 4,
  "root.<id>.auto_quarantine": 5,
  "root.<id>.auto_purge": 6,
  "root.<id>.low_free_space_bytes": 7,
};

function isDaysSetting(descriptionId: string): boolean {
  return descriptionId === "policy.max_retain_days"
    || descriptionId === "kind.retain_days"
    || descriptionId === "root.<id>.retain_days"
    || descriptionId === "root.<id>.quarantine_days";
}

function sourceSummary(source: ManagedSettingValue["source"]): { kind: string; path?: string } {
  if (source.kind === "default") return { kind: "Default" };
  const label = source.kind === "project" ? "Project" : source.kind === "machine" ? "This machine" : "User";
  return { kind: label, path: displayPath(source.path) };
}

/** Build a `FavoriteTarget::Local` wire value matching `VPath::from_os_path`. */
export function localFavoriteTarget(rawPath: string): FavoritePlaceTarget {
  const trimmed = rawPath.trim();
  const stripped = trimmed.startsWith("\\\\?\\") && /^[A-Za-z]:/.test(trimmed.slice(4))
    ? trimmed.slice(4)
    : trimmed;
  const segments: FavoritePathSegment[] = [];
  const drive = /^([A-Za-z]):(?:[\\/](.*))?$/.exec(stripped);
  let rest: string;
  if (drive) {
    segments.push({ kind: "text", value: drive[1]!.toUpperCase() });
    rest = drive[2] ?? "";
  } else if (stripped.startsWith("/")) {
    rest = stripped.slice(1);
  } else {
    throw new Error("Pinning to Favorites requires an absolute local folder path.");
  }
  for (const part of rest.split(/[\\/]+/)) {
    if (!part) continue;
    if (part === "." || part === "..") {
      throw new Error("Folder path cannot contain '.' or '..' segments.");
    }
    segments.push({ kind: "text", value: part });
  }
  return { kind: "local", segments };
}

export function ManagedFoldersSettings(props: {
  snapshot?: ManagedSettingsSnapshot;
  loadError?: string;
  activeFolderPath?: string;
  onReload: () => unknown;
  onOpenScanMove?: () => void;
  trackWrite: WriteTracker;
}) {
  const [adding, setAdding] = createSignal(false);
  const [saving, setSaving] = createSignal(false);
  const [stopping, setStopping] = createSignal<string>();
  const [reviewing, setReviewing] = createSignal<string>();
  const [failure, setFailure] = createSignal("");
  const [notice, setNotice] = createSignal("");
  const [offerScanAfterSave, setOfferScanAfterSave] = createSignal(false);
  const [hookShell, setHookShell] = createSignal<ManagedShellHookShell>("pwsh");
  const [hookReport, setHookReport] = createSignal<ManagedShellHookReport>();
  const [hookBusy, setHookBusy] = createSignal(false);
  const [hookError, setHookError] = createSignal("");
  let section: HTMLElement | undefined;
  const descriptions = () => new Map(props.snapshot?.descriptions.map(item => [item.id, item]));
  const values = () => props.snapshot?.values ?? [];
  const schedule = () => props.snapshot?.schedule ?? { installed: false };
  const scheduleDesc = () => descriptions().get(SCHEDULE_DAILY_SETTING);
  const locations = () => values().filter(value => value.descriptionId === "root.id").map(value => String(value.value));
  const locationPath = (id: string) => values().find(value => value.key === `paths.${id}`)?.value;
  const locationQuarantineDays = (id: string): number | undefined => {
    const raw = values().find(value => value.key === `root.${id}.quarantine_days`)?.value;
    return typeof raw === "number" ? raw : undefined;
  };
  const locationSource = (id: string) => values().find(value => value.key === `root.${id}.id`)?.source;
  const locationFields = (id: string) => values()
    .filter(value => (value.key.startsWith(`root.${id}.`) && value.descriptionId !== "root.id") || value.key === `paths.${id}`)
    .sort((a, b) => (LOCATION_FIELD_ORDER[a.descriptionId] ?? 99) - (LOCATION_FIELD_ORDER[b.descriptionId] ?? 99));

  const otherValues = () => values().filter(value =>
    !value.key.startsWith("root.") && !value.key.startsWith("paths.") && value.key !== "profiles");
  const kindValues = () => otherValues().filter(value => value.key.startsWith("kind."));
  const policyValues = () => otherValues().filter(value =>
    value.key.startsWith("policy.") || value.key.startsWith("local.policy."));
  const sessionValues = () => otherValues().filter(value => value.key.startsWith("sessions."));
  const remainingValues = () => otherValues().filter(value =>
    !value.key.startsWith("kind.") && !value.key.startsWith("policy.")
    && !value.key.startsWith("local.policy.") && !value.key.startsWith("sessions."));
  const profilesValue = () => values().find(value => value.key === "profiles");
  const toolsSource = () => profilesValue()?.source;
  const focus = (id: string) => focusSettingWhenPresent(section, id, rafFocusClock);

  const detectedToolCount = () => (props.snapshot?.tools ?? []).filter(t => t.detected).length;
  const activeToolCount = () => (props.snapshot?.tools ?? []).filter(t => t.active).length;

  async function toggleSchedule(enabled: boolean) {
    if (saving()) return;
    setSaving(true);
    setFailure("");
    setNotice("");
    try {
      await props.trackWrite(() => setManagedSchedule(enabled))();
      setNotice(enabled ? "Daily check installed." : "Daily check removed.");
      await props.onReload();
    } catch (error) {
      setFailure(managedSettingsError(error));
    } finally {
      setSaving(false);
      if (notice()) focus(SCHEDULE_DAILY_SETTING);
    }
  }

  async function save(
    edit: ManagedConfigEdit,
    target: string,
    options?: ManagedWizardSaveOptions,
  ) {
    if (saving()) return;
    setSaving(true);
    setFailure("");
    setNotice("");
    setOfferScanAfterSave(false);
    try {
      if (edit.action === "remove-root") await editManagedSettings(edit, true);
      await props.trackWrite(() => editManagedSettings(edit, false))();
      if (edit.action === "add-location") {
        setAdding(false);
        setOfferScanAfterSave(true);
        if (options?.pinToFavorites) {
          try {
            await execute("hotlist.add", {
              record: {
                id: "",
                name: edit.draft.id,
                target: localFavoriteTarget(edit.draft.path),
              },
            });
            setNotice("Location saved and pinned to Favorites.");
          } catch (pinError) {
            setNotice(`Location saved, but could not pin to Favorites: ${managedSettingsError(pinError)}`);
          }
        } else {
          setNotice("Location saved.");
        }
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

  async function runShellHook(action: ManagedShellHookAction, dryRun: boolean) {
    if (hookBusy()) return;
    setHookBusy(true);
    setHookError("");
    try {
      const reply = await query({
        ManagedShellHook: {
          shell: hookShell(),
          action,
          dry_run: dryRun,
        },
      });
      if (!("ManagedShellHook" in reply)) throw new Error("Helm did not return shell-hook status.");
      setHookReport(reply.ManagedShellHook);
    } catch (error) {
      setHookError(managedSettingsError(error));
    } finally {
      setHookBusy(false);
    }
  }

  function valueControl(value: ManagedSettingValue, compact = false) {
    const description = descriptions().get(value.descriptionId);
    const snapshot = props.snapshot;
    if (!description || !snapshot) return;
    if (isAutomaticCleanupSetting(value.key)) {
      const rootId = value.key.split(".")[1] ?? "";
      return (
        <ManagedAutoCleanupControl
          value={value}
          rootId={rootId}
          description={description}
          quarantineDays={locationQuarantineDays(rootId)}
          scheduleInstalled={schedule().installed}
          busy={saving() || adding() || !!stopping() || (!!reviewing() && reviewing() !== value.key)}
          onReview={open => setReviewing(open ? value.key : undefined)}
          onSave={edit => save(edit, value.key)}
        />
      );
    }
    return (
      <ManagedValueControl
        value={value}
        description={description}
        snapshot={snapshot}
        locations={locations()}
        compact={compact}
        busy={saving() || adding() || !!stopping() || (!!reviewing() && reviewing() !== value.key)}
        onReview={open => setReviewing(open ? value.key : undefined)}
        onSave={edit => save(edit, value.key)}
      />
    );
  }

  function openWizard() {
    setAdding(true);
    setFailure("");
    setNotice("");
  }

  return (
    <section ref={section} class="managed-settings">
      <header class="managed-settings__hero">
        <h3 class="settings-overlay__panel-title">Managed Folders</h3>
        <p class="settings-overlay__panel-copy">
          Helm reports what you keep in these locations and lets you review folders before setting any aside.
        </p>
      </header>

      <Show when={props.loadError}>
        <div class="managed-banner managed-banner--error" role="alert">
          <Glyph name="warning" class="managed-banner__icon" />
          <div class="managed-banner__body">
            <p>{props.loadError}</p>
            <button type="button" class="shell-overlay__btn" onClick={props.onReload}>Reload managed settings</button>
          </div>
        </div>
      </Show>

      <Show
        when={props.snapshot}
        fallback={
          <Show when={!props.loadError}>
            <div class="managed-loading" role="status">
              <span class="action-spinner" aria-hidden="true" />
              <span>Loading managed settings…</span>
            </div>
          </Show>
        }
      >
        {snapshot => <>
          <Show when={failure()}>
            <div class="managed-banner managed-banner--error" role="alert">
              <Glyph name="warning" class="managed-banner__icon" />
              <p class="managed-banner__text">{failure()}</p>
            </div>
          </Show>
          <Show when={notice()}>
            <div class="managed-banner managed-banner--success" role="status">
              <Glyph name="checkCircle" class="managed-banner__icon" />
              <span class="managed-banner__text">{notice()}</span>
              <Show when={offerScanAfterSave() && props.onOpenScanMove}>
                <button
                  type="button"
                  class="shell-overlay__btn shell-overlay__btn--primary"
                  data-testid="managed-post-save-scan"
                  onClick={() => props.onOpenScanMove?.()}
                >Scan &amp; Move existing folders</button>
              </Show>
            </div>
          </Show>

          <Show when={scheduleDesc()}>{desc => (
            <section class="managed-section" data-testid="managed-schedule-section">
              <div class="managed-section__head">
                <h4 class="managed-section__title">Daily check</h4>
              </div>
              <div class="managed-card">
                <div class="managed-card__rows">
                  <div class="managed-settings__control">
                    <div class="managed-settings__actions">
                      <button
                        type="button"
                        class="shell-overlay__btn"
                        role="switch"
                        aria-checked={schedule().installed}
                        aria-label={desc().label}
                        data-setting-id={SCHEDULE_DAILY_SETTING}
                        data-testid="managed-schedule-toggle"
                        disabled={saving() || adding() || !!stopping() || !!reviewing() || !!schedule().unavailableReason}
                        onClick={() => void toggleSchedule(!schedule().installed)}
                      >
                        {desc().label} {schedule().installed ? "On" : "Off"}
                      </button>
                      <Show when={schedule().backend}>{backend => <span class="managed-pill">{backend()}</span>}</Show>
                      <button
                        type="button"
                        class="shell-overlay__btn settings-reset-btn"
                        disabled={saving() || adding() || !!stopping() || !!reviewing() || !schedule().installed}
                        aria-label={`Reset ${desc().label} to default`}
                        onClick={() => void toggleSchedule(false)}
                      >
                        Reset to default
                      </button>
                    </div>
                    <p class="managed-control__help">{desc().description}</p>
                    <Show when={desc().riskNote}>
                      {note => (
                        <p class="managed-note managed-note--inline">
                          <Glyph name="info" class="managed-note__icon" />
                          <span>{note()}</span>
                        </p>
                      )}
                    </Show>
                    <Show when={schedule().unavailableReason}>
                      {reason => (
                        <p class="managed-control__error" role="alert">
                          <Glyph name="warning" class="managed-control__error-icon" />
                          <span>{reason()}</span>
                        </p>
                      )}
                    </Show>
                    <details class="managed-id-details">
                      <summary>Setting id</summary>
                      <div class="managed-id-details__body">
                        <code>{SCHEDULE_DAILY_SETTING}</code>
                        <span>{desc().allowedValues}</span>
                        <span>Default: {desc().default}</span>
                      </div>
                    </details>
                  </div>
                </div>
              </div>
            </section>
          )}</Show>

          <section class="managed-section">
            <div class="managed-section__head">
              <div class="managed-section__title-group">
                <h4 class="managed-section__title">Managed locations</h4>
                <span class="managed-pill">{locations().length}</span>
              </div>
              <Show when={!adding() && locations().length > 0}>
                <button
                  type="button"
                  class="shell-overlay__btn shell-overlay__btn--primary managed-btn-with-icon"
                  data-testid="managed-settings-add"
                  data-setting-id={ADD_MANAGED_LOCATION}
                  disabled={saving() || !!stopping() || !!reviewing()}
                  onClick={openWizard}
                >
                  <Glyph name="plus" class="managed-btn-icon" />Add a managed location</button>
              </Show>
            </div>

            <Show when={adding()}>
              <ManagedLocationWizard
                settings={snapshot()}
                busy={saving()}
                onCancel={() => {
                  setAdding(false);
                  setFailure("");
                  focus(ADD_MANAGED_LOCATION);
                }}
                onSave={(edit, options) => save(edit, ADD_MANAGED_LOCATION, options)}
              />
            </Show>

            <Show when={!adding() && locations().length === 0}>
              <div class="managed-empty">
                <div class="managed-empty__icon-wrap" aria-hidden="true">
                  <Glyph name="folderPlus" class="managed-empty__icon" />
                </div>
                <div class="managed-empty__copy">
                  <p class="managed-empty__title">No managed locations yet</p>
                  <p class="managed-empty__detail">
                    Add a folder for temporary builds, caches, or scratch work. Saving only watches it — nothing is moved or deleted.
                  </p>
                </div>
                <button
                  type="button"
                  class="shell-overlay__btn shell-overlay__btn--primary managed-btn-with-icon"
                  data-testid="managed-settings-add"
                  data-setting-id={ADD_MANAGED_LOCATION}
                  disabled={saving() || !!stopping() || !!reviewing()}
                  onClick={openWizard}
                >
                  <Glyph name="plus" class="managed-btn-icon" />Add a managed location</button>
              </div>
            </Show>

            <div class="managed-cards">
              <For each={locations()}>{id => {
                const locSource = () => locationSource(id);
                const locPath = () => {
                  const raw = locationPath(id);
                  return raw ? displayPath(String(raw)) : undefined;
                };
                return (
                  <section class="managed-card">
                    <div class="managed-card__head">
                      <div class="managed-card__identity">
                        <Glyph name="dir" class="managed-card__folder-icon" />
                        <div class="managed-card__identity-text">
                          <div class="managed-card__title-line">
                            <h5
                              id={`managed-setting-root.${id}.id`}
                              tabIndex={-1}
                              data-setting-id={`root.${id}.id`}
                              class="managed-card__name"
                            >{id}</h5>
                            <Show when={locSource()}>
                              {src => (
                                <span class="managed-pill" classList={{ "managed-pill--project": src().kind === "project" }}>
                                  {sourceSummary(src()).kind}
                                </span>
                              )}
                            </Show>
                          </div>
                          <Show when={locPath()}>
                            {path => <p class="managed-card__path" title={path()}>{path()}</p>}
                          </Show>
                        </div>
                      </div>
                      <Show when={locSource()?.kind !== "project" && stopping() !== id}>
                        <button
                          type="button"
                          class="shell-overlay__btn managed-stop-btn"
                          data-testid={`managed-location-stop-${id}`}
                          data-setting-id={`managed.stop.${id}`}
                          aria-label={`Stop managing ${id}`}
                          disabled={saving() || adding() || !!stopping() || !!reviewing()}
                          onClick={() => {
                            setStopping(id);
                            setFailure("");
                            setNotice("");
                            focus(`managed.stop.cancel.${id}`);
                          }}
                        >Stop managing</button>
                      </Show>
                    </div>

                    <Show when={stopping() === id}>
                      <section data-testid="managed-location-stop-confirmation" class="managed-confirm">
                        <div class="managed-confirm__head">
                          <Glyph name="warning" class="managed-confirm__icon" />
                          <div>
                            <h5 class="managed-confirm__title">Stop managing {id}?</h5>
                            <Show when={locPath()}>{path => <p class="managed-confirm__path">{path()}</p>}</Show>
                            <p class="managed-confirm__copy">
                              This removes the location from Helm’s managed report. Your folders and files stay where they are.
                            </p>
                          </div>
                        </div>
                        <div class="managed-settings__actions">
                          <button
                            type="button"
                            class="shell-overlay__btn"
                            data-setting-id={`managed.stop.cancel.${id}`}
                            disabled={saving()}
                            onClick={() => {
                              setStopping(undefined);
                              setFailure("");
                              focus(`managed.stop.${id}`);
                            }}
                          >Cancel</button>
                          <button
                            type="button"
                            class="shell-overlay__btn shell-overlay__btn--danger"
                            data-testid="managed-location-stop-confirm"
                            disabled={saving()}
                            onClick={() => void save({ action: "remove-root", id }, ADD_MANAGED_LOCATION)}
                          >Confirm stop managing</button>
                        </div>
                      </section>
                    </Show>

                    <div class="managed-card__rows">
                      <For each={locationFields(id)}>{field => valueControl(field)}</For>
                    </div>
                  </section>
                );
              }}</For>
            </div>
          </section>

          <Show when={snapshot().tools.length}>
            <section class="managed-section">
              <div class="managed-section__head">
                <div class="managed-section__title-group">
                  <h4 class="managed-section__title" tabIndex={-1} data-setting-id="managed.tools-heading">Tools</h4>
                  <Show when={detectedToolCount() > 0}>
                    <span class="managed-pill managed-pill--detected">
                      {detectedToolCount()} in active folder
                    </span>
                  </Show>
                  <Show when={activeToolCount() > 0}>
                    <span class="managed-pill managed-pill--active">{activeToolCount()} enabled</span>
                  </Show>
                </div>
              </div>
              <p class="managed-section__copy">
                Redirects each enabled tool’s build and cache folders into your Session folders when you start a managed
                session. You can turn on any tool you use across your projects — even if it isn’t in the open folder.
              </p>
              <Show when={props.activeFolderPath}>
                {folder => (
                  <p class="managed-section__checked">
                    Project match checked in <code>{displayPath(folder())}</code>
                  </p>
                )}
              </Show>
              <Show when={descriptions().get("profiles")?.riskNote}>
                {note => (
                  <p class="managed-note">
                    <Glyph name="info" class="managed-note__icon" />
                    <span>{note()}</span>
                  </p>
                )}
              </Show>

              <div class="managed-card">
                <div class="managed-tool-list">
                  <For each={snapshot().tools}>{tool => (
                    <div class="managed-tool-row" classList={{ "managed-tool-row--active": tool.active, "managed-tool-row--detected": tool.detected }}>
                      <div class="managed-tool-row__info">
                        <div class="managed-tool-row__headline">
                          <span class="managed-tool-row__name">{toolLabel(tool.id)}</span>
                          <Show when={tool.detected}>
                            <span
                              class="managed-tool-row__badge managed-tool-row__badge--detected"
                              title="A matching project file was found in the active pane’s folder"
                            >
                              <span class="managed-tool-row__dot" aria-hidden="true" />
                              In active folder
                            </span>
                          </Show>
                          <details class="managed-id-details">
                            <summary title="Show setting id">id</summary>
                            <code>{toolSettingId(tool.id)}</code>
                          </details>
                        </div>
                        <p class="managed-tool-row__desc">{tool.description}</p>
                      </div>
                      <div class="managed-tool-row__controls">
                        <button
                          type="button"
                          class="shell-overlay__btn settings-reset-btn"
                          disabled={saving() || adding() || !!reviewing() || !!stopping() || !tool.active}
                          aria-label={`Reset ${toolLabel(tool.id)} to default`}
                          onClick={() => void save({ action: "set-profile", id: tool.id, active: false }, toolSettingId(tool.id))}
                        >Reset</button>
                        <button
                          type="button"
                          class="managed-switch"
                          role="switch"
                          aria-checked={tool.active}
                          aria-label={toolLabel(tool.id)}
                          data-setting-id={toolSettingId(tool.id)}
                          disabled={saving() || adding() || !!reviewing() || !!stopping()}
                          onClick={() => void save({ action: "set-profile", id: tool.id, active: !tool.active }, toolSettingId(tool.id))}
                        />
                      </div>
                    </div>
                  )}</For>
                </div>
                <Show when={toolsSource() || profilesValue()}>
                  <div class="managed-card__foot" tabIndex={-1} data-setting-id="profiles">
                    <Show when={toolsSource()}>{source => <Source source={source()} />}</Show>
                    <Show when={profilesValue() && toolsSource()?.kind !== "default"}>
                      <button
                        type="button"
                        class="shell-overlay__btn settings-reset-btn"
                        disabled={saving() || adding() || !!reviewing() || !!stopping()}
                        aria-label="Reset Enabled tools to default"
                        onClick={() => void save({ action: "reset", setting: "profiles" }, "managed.tools-heading")}
                      >Reset all tools</button>
                    </Show>
                  </div>
                </Show>
              </div>
            </section>
          </Show>

          <Show when={kindValues().length}>
            <section class="managed-section">
              <div class="managed-section__head">
                <h4 class="managed-section__title">Folder types</h4>
              </div>
              <p class="managed-section__copy">Default keep period for each folder type before it can be set aside.</p>
              <div class="managed-card">
                <div class="managed-card__rows">
                  <For each={kindValues()}>{item => valueControl(item, true)}</For>
                </div>
              </div>
            </section>
          </Show>

          <Show when={policyValues().length}>
            <section class="managed-section">
              <div class="managed-section__head">
                <h4 class="managed-section__title">Protection and limits</h4>
              </div>
              <p class="managed-section__copy">Caps on keep periods and folder patterns Helm will never touch.</p>
              <div class="managed-card">
                <div class="managed-card__rows">
                  <For each={policyValues()}>{item => valueControl(item)}</For>
                </div>
              </div>
            </section>
          </Show>

          <Show when={sessionValues().length}>
            <section class="managed-section">
              <div class="managed-section__head">
                <h4 class="managed-section__title">Session folders</h4>
              </div>
              <p class="managed-section__copy">Managed locations used when tools create temporary, cache, or scratch folders.</p>
              <div class="managed-card">
                <div class="managed-card__rows">
                  <For each={sessionValues()}>{item => valueControl(item, true)}</For>
                </div>
              </div>
            </section>
          </Show>

          <section class="managed-section" data-testid="managed-shell-hook-card">
            <div class="managed-section__head">
              <h4 class="managed-section__title">External shell hook</h4>
            </div>
            <p class="managed-section__copy">
              Optional startup block for terminals launched outside Helm. Always previewable and removable without touching the rest of your profile.
            </p>
            <div class="managed-card">
              <div class="managed-card__rows">
                <div class="managed-settings__actions">
                  <label for="managed-shell-hook-select" class="managed-control__label">Shell</label>
                  <select
                    id="managed-shell-hook-select"
                    data-testid="managed-shell-hook-select"
                    class="shell-overlay__filter managed-select"
                    value={hookShell()}
                    onChange={event => setHookShell(event.currentTarget.value as ManagedShellHookShell)}
                    disabled={hookBusy()}
                  >
                    <option value="pwsh">PowerShell</option>
                    <option value="bash">Bash</option>
                    <option value="zsh">Zsh</option>
                    <option value="fish">Fish</option>
                  </select>
                  <button
                    type="button"
                    class="shell-overlay__btn"
                    data-testid="managed-shell-hook-preview"
                    disabled={hookBusy()}
                    onClick={() => void runShellHook("print", true)}
                  >Preview</button>
                  <button
                    type="button"
                    class="shell-overlay__btn shell-overlay__btn--primary"
                    data-testid="managed-shell-hook-install"
                    disabled={hookBusy()}
                    onClick={() => void runShellHook("install", false)}
                  >Install hook</button>
                  <button
                    type="button"
                    class="shell-overlay__btn"
                    data-testid="managed-shell-hook-remove"
                    disabled={hookBusy()}
                    onClick={() => void runShellHook("remove", false)}
                  >Remove hook</button>
                </div>
                <Show when={hookError()}>
                  <p class="managed-control__error" role="alert">{hookError()}</p>
                </Show>
                <Show when={hookReport()}>{report => (
                  <div class="managed-settings__control">
                    <p class="managed-control__help">
                      Profile: <code>{displayPath(report().profilePath)}</code>
                      {" · "}
                      {report().installed ? "Installed" : "Not installed"}
                      {report().dryRun ? " (preview)" : ""}
                    </p>
                    <pre class="managed-control__help" data-testid="managed-shell-hook-snippet">{report().snippet}</pre>
                    <Show when={(report().advisoryOnlyTools?.length ?? 0) > 0}>
                      <p class="managed-control__help">
                        Advisory tools without a global env var ({report().advisoryOnlyTools!.map((t) => t.id).join(", ")}) are managed through Scan &amp; Move.
                      </p>
                    </Show>
                  </div>
                )}</Show>
              </div>
            </div>
          </section>

          <Show when={remainingValues().length}>
            <section class="managed-section">
              <div class="managed-section__head">
                <h4 class="managed-section__title">Defaults and protection</h4>
              </div>
              <div class="managed-card">
                <div class="managed-card__rows">
                  <For each={remainingValues()}>{item => valueControl(item)}</For>
                </div>
              </div>
            </section>
          </Show>
        </>}
      </Show>
    </section>
  );
}

function Source(props: { source: ManagedSettingValue["source"] }) {
  const info = () => sourceSummary(props.source);
  return (
    <span class="managed-settings__source" title={info().path}>
      <Show when={props.source.kind !== "default"} fallback={<>Default value</>}>
        <span class="managed-settings__source-kind">{info().kind}</span>
        <span class="managed-settings__source-path">{info().path}</span>
      </Show>
    </span>
  );
}

function ManagedValueControl(props: {
  value: ManagedSettingValue;
  description: ManagedSettingDescription;
  snapshot: ManagedSettingsSnapshot;
  locations: string[];
  compact?: boolean;
  busy: boolean;
  onReview: (open: boolean) => void;
  onSave: (edit: ManagedConfigEdit) => Promise<void>;
}) {
  const value = () => props.value.value;
  const context = () => managedValueContext(props.value, props.snapshot);
  const label = () => context() && props.value.key.startsWith("kind.")
    ? `${props.description.label} (${context()})`
    : props.description.label;
  const displayTitle = () => props.value.key.startsWith("kind.") && context()
    ? context()!
    : props.description.label;
  const scopeBadge = () => {
    if (props.value.key.startsWith("local.")) return "This machine";
    if (props.value.key === "policy.never_touch") return "Shared";
    return undefined;
  };
  const fieldId = `managed-setting-${props.value.key}`;
  const source = () => props.value.source;
  const array = () => Array.isArray(value());
  const daysField = () => isDaysSetting(props.description.id);
  const isProfiles = props.value.key === "profiles";
  const readOnly = () => props.description.id === "root.id" || source().kind === "project" || isProfiles;
  const text = () => Array.isArray(value()) ? (value() as string[]).join("\n") : String(value() ?? "");
  const [input, setInput] = createSignal(text());
  const [validated, setValidated] = createSignal<string>();
  const [error, setError] = createSignal("");
  const [proposal, setProposal] = createSignal<ManagedConfigEdit>();
  const reviewRequired = () => isRetentionSetting(props.value.key);
  const dirty = () => input() !== text();
  const wideInput = () => array() || props.description.id === "paths.<id>";

  const toEdit = (next: string): ManagedConfigEdit => ({
    action: "set",
    setting: props.value.key,
    value: array()
      ? JSON.stringify(next.split("\n").filter(line => line.trim() !== ""))
      : next || (props.description.id === "kind.retain_days" ? "none" : "unset"),
  });

  const choices = (): Array<[string, string]> | undefined => {
    if (props.value.key === "sessions.auto_env") {
      return [["false", "Off"], ["true", "On"]];
    }
    if (
      props.value.key.endsWith(".auto_quarantine")
      || props.value.key.endsWith(".auto_purge")
    ) {
      return [["", "Off (default)"], ["false", "Off"], ["true", "On"]];
    }
    if (props.description.id === "root.mode") {
      return [["observe", "Watch existing folders"], ["allocate", "Create folders here"]];
    }
    if (props.description.id === "root.<id>.layout") {
      return [["flat", "Flat folder"], ["by-kind", "Per-type subfolders (by-kind)"]];
    }
    if (props.description.id === "root.<id>.kind") {
      return [
        ["", "Use each folder’s type"],
        ...(props.snapshot.kinds ?? []).map(kind => [kind.id, kind.label] as [string, string]),
      ];
    }
    if (props.value.key.startsWith("sessions.")) {
      return [["", "Unset"], ...props.locations.map(id => [id, id] as [string, string])];
    }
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
    class: daysField() ? "shell-overlay__filter managed-input--days" : "shell-overlay__filter managed-input",
  };

  let control: () => JSX.Element = () => (
    <div class="managed-field-wrap">
      <input
        {...controlProps}
        type="text"
        inputmode={daysField() ? "numeric" : undefined}
        placeholder={daysField() ? (props.description.id === "kind.retain_days" ? "none" : "default") : undefined}
        autocomplete="off"
        value={input()}
        onInput={event => setInput(event.currentTarget.value)}
      />
      <Show when={daysField()}>
        <span class="managed-field-unit">days</span>
      </Show>
    </div>
  );
  if (array()) {
    control = () => (
      <textarea
        {...controlProps}
        class="shell-overlay__filter managed-textarea"
        rows={3}
        placeholder="One folder name or pattern per line (e.g. keep-*)"
        value={input()}
        onInput={event => setInput(event.currentTarget.value)}
      />
    );
  }
  if (choices()) {
    control = () => (
      <select
        {...controlProps}
        class="shell-overlay__filter managed-select"
        value={input()}
        onChange={event => setInput(event.currentTarget.value)}
      >
        <For each={choices()}>{([id, optLabel]) => <option value={id} selected={input() === id}>{optLabel}</option>}</For>
      </select>
    );
  }

  function reviewOrSave(edit: ManagedConfigEdit) {
    if (reviewRequired()) {
      setProposal(edit);
      props.onReview(true);
    } else {
      void props.onSave(edit);
    }
  }

  const canShowReset = () =>
    !proposal()
    && Object.hasOwn(props.value, "defaultValue")
    && props.value.hasLocationOverride !== false
    && (!readOnly() || isProfiles);

  return (
    <form
      class="managed-settings__control"
      classList={{ "managed-settings__control--wide": wideInput(), "managed-settings__control--dirty": dirty() }}
      onSubmit={event => {
        event.preventDefault();
        if (!props.busy && !proposal() && !readOnly() && dirty() && validated() === input()) {
          reviewOrSave(toEdit(input()));
        }
      }}
    >
      <div class="managed-control__main">
        <div class="managed-control__copy">
          <div class="managed-control__label-row">
            <Show
              when={!readOnly()}
              fallback={
                <span id={fieldId} tabIndex={0} data-setting-id={props.value.key} class="managed-control__label">
                  {displayTitle()}
                  <Show when={props.description.id !== "root.id"}>
                    <span class="managed-control__readonly-val">{text() || "Unset"}</span>
                  </Show>
                </span>
              }
            >
              <label for={fieldId} class="managed-control__label">{displayTitle()}</label>
            </Show>
            <Show when={scopeBadge()}>
              {badge => <span class="managed-pill">{badge()}</span>}
            </Show>
            <Show when={source().kind === "project"}>
              <span class="managed-pill managed-pill--project">Read-only (project)</span>
            </Show>
          </div>
          <p id={`${fieldId}-help`} class="managed-control__help">
            {props.value.key.startsWith("kind.")
              ? props.snapshot.kinds?.find(k => `kind.${k.id}.retain_days` === props.value.key)?.example ?? props.description.description
              : props.description.description}
          </p>
        </div>

        <Show when={!readOnly() && !wideInput()}>
          <div class="managed-control__widget">
            {control()}
          </div>
        </Show>
      </div>

      <Show when={!readOnly() && wideInput()}>
        <div class="managed-control__wide-widget">
          {control()}
        </div>
      </Show>

      <Show when={props.description.riskNote}>
        {note => (
          <p class="managed-note managed-note--inline">
            <Glyph name="info" class="managed-note__icon" />
            <span>{note()}</span>
          </p>
        )}
      </Show>

      <Show when={props.description.id === "root.<id>.kind" && text()}>
        <p class="managed-note managed-note--inline">
          <Glyph name="info" class="managed-note__icon" />
          <span>Resetting the type also resets Keep for at this location.</span>
        </p>
      </Show>

      <Show when={error()}>
        <p class="managed-control__error" role="alert">
          <Glyph name="warning" class="managed-control__error-icon" />
          <span>{error()}</span>
        </p>
      </Show>

      <div class="managed-control__foot">
        <div class="managed-control__meta">
          <Source source={source()} />
          <details class="managed-id-details">
            <summary>Setting id</summary>
            <div class="managed-id-details__body">
              <code>{props.value.key}</code>
              <span>{props.description.allowedValues}</span>
              <span>Default: {props.description.default}</span>
            </div>
          </details>
        </div>
        <div class="managed-settings__actions">
          <Show when={!proposal() && !readOnly() && dirty()}>
            <button
              type="button"
              class="shell-overlay__btn settings-reset-btn"
              disabled={props.busy}
              onClick={() => setInput(text())}
            >Discard</button>
            <button
              type="submit"
              class="shell-overlay__btn shell-overlay__btn--primary"
              disabled={props.busy || validated() !== input()}
              data-testid={reviewRequired() ? "managed-retention-review" : undefined}
            >
              {reviewRequired() ? "Preview" : "Save setting"}
            </button>
          </Show>
          <Show when={canShowReset()}>
            <button
              type="button"
              class="shell-overlay__btn settings-reset-btn"
              disabled={props.busy || source().kind === "default"}
              aria-label={`Reset ${label()} to default`}
              onClick={() => reviewOrSave({ action: "reset", setting: props.value.key })}
            >Reset to default</button>
          </Show>
        </div>
      </div>

      <Show when={proposal()} keyed>
        {edit => (
          <ManagedRetentionReview
            edit={edit}
            busy={props.busy}
            onSave={() => void props.onSave(edit)}
            onBack={() => {
              setProposal(undefined);
              props.onReview(false);
              queueMicrotask(() => document.getElementById(fieldId)?.focus());
            }}
          />
        )}
      </Show>
    </form>
  );
}

function ManagedAutoCleanupControl(props: {
  value: ManagedSettingValue;
  rootId: string;
  description: ManagedSettingDescription;
  quarantineDays?: number;
  scheduleInstalled: boolean;
  busy: boolean;
  onReview: (open: boolean) => void;
  onSave: (edit: ManagedConfigEdit) => Promise<void>;
}) {
  const enabled = () => props.value.value === true;
  const isPurge = () => props.description.id === "root.<id>.auto_purge";
  const label = () => {
    if (isPurge() && props.quarantineDays !== undefined) {
      return `Delete set-aside folders after ${props.quarantineDays} days`;
    }
    return props.description.label;
  };
  const readOnly = () => props.value.source.kind === "project";
  const lockedBySchedule = () => !props.scheduleInstalled && !enabled();
  const [confirming, setConfirming] = createSignal(false);
  const [error, setError] = createSignal("");
  const fieldId = `managed-setting-${props.value.key}`;

  const consequenceText = () => {
    const base = props.description.riskNote ?? props.description.description;
    if (isPurge() && props.quarantineDays !== undefined) {
      return `${props.rootId}: ${base} (after ${props.quarantineDays} days in quarantine).`;
    }
    return `${props.rootId}: ${base}`;
  };

  async function requestToggle() {
    setError("");
    if (enabled()) {
      await props.onSave({ action: "set", setting: props.value.key, value: "false" });
      return;
    }
    try {
      await editManagedSettings({ action: "set", setting: props.value.key, value: "true" }, true);
      setConfirming(true);
      props.onReview(true);
    } catch (failure) {
      setError(managedSettingsError(failure));
    }
  }

  return <section class="managed-settings__control">
    <div class="managed-settings__actions">
      <button type="button" class="shell-overlay__btn" role="switch"
        id={fieldId}
        aria-checked={enabled()}
        aria-label={label()}
        aria-describedby={`${fieldId}-help`}
        data-setting-id={props.value.key}
        data-testid={`managed-auto-toggle-${props.value.key}`}
        disabled={props.busy || readOnly() || confirming() || lockedBySchedule()}
        onClick={() => void requestToggle()}>
        {label()} {enabled() ? "On" : "Off"}
      </button>
      <button type="button" class="shell-overlay__btn settings-reset-btn"
        disabled={props.busy || readOnly() || confirming() || props.value.source.kind === "default"}
        aria-label={`Reset ${label()} to default`}
        onClick={() => void props.onSave({ action: "reset", setting: props.value.key })}>
        Reset to default
      </button>
    </div>
    <p id={`${fieldId}-help`}>{props.description.description}</p>
    <Show when={props.description.riskNote}><p>{props.description.riskNote}</p></Show>
    <Show when={lockedBySchedule()}>
      <p>Install Check daily above to enable this automatic option.</p>
    </Show>
    <Source source={props.value.source} />
    <Show when={error()}><p class="shell-overlay__error" role="alert">{error()}</p></Show>
    <Show when={confirming()}>
      <section class="managed-settings__control" data-testid={`managed-auto-confirm-${props.value.key}`}>
        <h4>Enable {label()} for {props.rootId}?</h4>
        <p>{consequenceText()}</p>
        <div class="managed-settings__actions">
          <button type="button" class="shell-overlay__btn" disabled={props.busy}
            data-testid={`managed-auto-cancel-${props.value.key}`}
            onClick={() => {
              setConfirming(false);
              props.onReview(false);
              queueMicrotask(() => document.getElementById(fieldId)?.focus());
            }}>Cancel</button>
          <button type="button" class="shell-overlay__btn shell-overlay__btn--primary" disabled={props.busy}
            data-testid={`managed-auto-accept-${props.value.key}`}
            onClick={() => {
              setConfirming(false);
              void props.onSave({ action: "set", setting: props.value.key, value: "true" });
            }}>Confirm</button>
        </div>
      </section>
    </Show>
    <details><summary>Setting id</summary><code>{props.value.key}</code><p>{props.description.allowedValues}</p>
      <p>Default {props.description.default}</p></details>
  </section>;
}
