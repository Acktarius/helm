import { createEffect, createMemo, createSignal, For, onCleanup, Show, type JSX } from "solid-js";
import { pickFolder } from "../api";
import { DeveloperStorage } from "./DeveloperStorage";
import { execute } from "../coreCommandGateway";
import type {
  FavoritePathSegment,
  FavoritePlaceTarget,
  ManagedConfigEdit,
  ManagedLocationKind,
  ManagedSettingDescription,
  ManagedSettingValue,
  ManagedSettingsSnapshot,
} from "../generated/api";
import { displayPath } from "../nativePath";
import { Glyph } from "./Glyph";
import { ManagedLocationWizard, type ManagedWizardSaveOptions } from "./ManagedLocationWizard";
import { ManagedRetentionReview } from "./ManagedRetentionReview";
import { ManagedToolWiring, runWiring } from "./ManagedToolWiring";
import { focusSettingWhenPresent, rafFocusClock } from "./focusSetting";
import {
  ADD_MANAGED_LOCATION,
  SCHEDULE_DAILY_SETTING,
  autoPurgeLabel,
  editManagedSettings,
  formatByteThreshold,
  isRetentionSetting,
  locationIdForSetting,
  managedSettingsError,
  managedValueContext,
  setManagedSchedule,
  tabForManagedSetting,
  toolLabel,
  toolSettingId,
  type ManagedSettingsTab,
} from "./managedSettings";
import "./managed-settings.css";

type WriteTracker = <A extends unknown[], R>(write: (...args: A) => Promise<R>) => (...args: A) => Promise<R>;

const TABS: ReadonlyArray<{ id: ManagedSettingsTab; label: string }> = [
  { id: "locations", label: "Locations" },
  { id: "automation", label: "Automation" },
  { id: "tools", label: "Tools & Shells" },
  { id: "protection", label: "Protection" },
];

const UI_LABEL_OVERRIDES: Record<string, string> = {
  "root.mode": "How Helm uses this folder",
  "root.<id>.quarantine_days": "Keep set-aside for",
  "root.<id>.auto_quarantine": "Set aside expired folders",
  "root.<id>.low_free_space_bytes": "Low free space warning",
  "sessions.root": "Session folder",
  "sessions.caches": "Tool cache",
  "sessions.scratch": "Tool scratch",
};

const UI_HELP_OVERRIDES: Record<string, string> = {
  "paths.<id>": "Absolute path to this managed folder on this machine.",
  "root.mode": "Watch existing folders, or also create new session folders here.",
  "root.<id>.layout": "Put folders directly here (Flat) or in subfolders by type.",
  "root.<id>.retain_days": "Override how many days to keep folders here before they can be set aside.",
  "root.<id>.quarantine_days": "Wait this many days in set-aside before permanent deletion is allowed. Leave blank to block deletion.",
  "root.<id>.low_free_space_bytes": "Warn when this drive drops below this free space (e.g. 10G, 500M).",
  "root.<id>.auto_quarantine": "During the daily check, moves expired folders from closed sessions into set-aside. Open sessions stay untouched.",
  "root.<id>.auto_purge": "During the daily check, permanently removes set-aside folders once their keep time ends. Deleted folders cannot be restored.",
};

function isDaysSetting(descriptionId: string): boolean {
  return descriptionId === "policy.max_retain_days"
    || descriptionId === "kind.retain_days"
    || descriptionId === "root.<id>.retain_days"
    || descriptionId === "root.<id>.quarantine_days";
}

function isBytesSetting(descriptionId: string): boolean {
  return descriptionId === "root.<id>.low_free_space_bytes";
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
  targetSetting?: { id: string; seq: number };
  onReload: () => unknown;
  onOpenScanMove?: () => void;
  trackWrite: WriteTracker;
}) {
  const [activeTab, setActiveTab] = createSignal<ManagedSettingsTab>("locations");
  const [expanded, setExpanded] = createSignal<string>();
  const [advanced, setAdvanced] = createSignal(false);
  const [filter, setFilter] = createSignal("");
  const [adding, setAdding] = createSignal(false);
  const [saving, setSaving] = createSignal(false);
  const [missing, setMissing] = createSignal<Record<string, string>>();
  const [stopping, setStopping] = createSignal<string>();
  const [reviewing, setReviewing] = createSignal<string>();
  const [failure, setFailure] = createSignal("");
  const [notice, setNotice] = createSignal("");
  const [offerScanAfterSave, setOfferScanAfterSave] = createSignal(false);
  const [autoConfigRoot, setAutoConfigRoot] = createSignal("");
  let section: HTMLElement | undefined;
  let handledTargetSeq = -1;

  const descriptions = createMemo(() => new Map(props.snapshot?.descriptions.map(item => [item.id, item])));
  const values = () => props.snapshot?.values ?? [];
  const valueByKey = createMemo(() => new Map(values().map(item => [item.key, item])));
  const schedule = () => props.snapshot?.schedule ?? { installed: false };
  const scheduleDesc = () => descriptions().get(SCHEDULE_DAILY_SETTING);
  const locations = () => values().filter(value => value.descriptionId === "root.id").map(value => String(value.value));
  const visibleLocations = createMemo(() => {
    const term = filter().trim().toLowerCase();
    return locations().filter(id => !term || id.toLowerCase().includes(term)
      || displayPath(String(valueByKey().get(`paths.${id}`)?.value ?? "")).toLowerCase().includes(term));
  });
  const otherValues = () => values().filter(value =>
    !value.key.startsWith("root.") && !value.key.startsWith("paths.") && value.key !== "profiles");
  const policyValues = () => otherValues().filter(value =>
    value.key.startsWith("policy.") || value.key.startsWith("local.policy."));
  const sessionValues = () => otherValues().filter(value => value.key.startsWith("sessions."));
  const remainingValues = () => otherValues().filter(value =>
    !value.key.startsWith("kind.") && !value.key.startsWith("policy.")
    && !value.key.startsWith("local.policy.") && !value.key.startsWith("sessions."));
  const profilesValue = () => valueByKey().get("profiles");
  const toolsSource = () => profilesValue()?.source;

  const detectedToolCount = () => (props.snapshot?.tools ?? []).filter(t => t.detected).length;
  const activeToolCount = () => (props.snapshot?.tools ?? []).filter(t => t.active).length;

  const allocateLocations = createMemo(() =>
    locations().filter(id => valueByKey().get(`root.${id}.mode`)?.value === "allocate"),
  );

  const selectedAutoConfigRoot = () => {
    const candidates = allocateLocations();
    const chosen = autoConfigRoot();
    if (chosen && candidates.includes(chosen)) return chosen;
    return candidates[0] ?? "";
  };

  function rootAcceptsKind(rootId: string, kind: string): boolean {
    const kindsVal = valueByKey().get(`root.${rootId}.kinds`)?.value;
    if (Array.isArray(kindsVal)) {
      return kindsVal.includes("all") || kindsVal.includes(kind);
    }
    const single = valueByKey().get(`root.${rootId}.kind`)?.value;
    return single == null || single === "" || single === kind;
  }

  const autoConfigPlan = createMemo<ManagedConfigEdit[]>(() => {
    const rootId = selectedAutoConfigRoot();
    if (!rootId || !props.snapshot) return [];
    const edits: ManagedConfigEdit[] = [];
    const sessionSlots: ReadonlyArray<readonly [string, string]> = [
      ["sessions.root", "tmp"],
      ["sessions.caches", "cache"],
      ["sessions.scratch", "scratch"],
    ];
    for (const [key, kind] of sessionSlots) {
      if (rootAcceptsKind(rootId, kind) && valueByKey().get(key)?.value !== rootId) {
        edits.push({ action: "set", setting: key, value: rootId });
      }
    }
    if (valueByKey().get("sessions.auto_env")?.value !== true) {
      edits.push({ action: "set", setting: "sessions.auto_env", value: "true" });
    }
    for (const tool of props.snapshot.tools) {
      if (!tool.active) {
        edits.push({ action: "set-profile", id: tool.id, active: true });
      }
    }
    return edits;
  });

  async function runAutoConfigureTools() {
    const rootId = selectedAutoConfigRoot();
    const edits = autoConfigPlan();
    if (saving() || !rootId || edits.length === 0) return;
    setSaving(true);
    setFailure("");
    setNotice("");
    try {
      await props.trackWrite(async () => {
        for (const edit of edits) {
          await editManagedSettings(edit, false);
        }
      })();
      setNotice(`Auto-configured session folders and tools for ${rootId}.`);
    } catch (error) {
      setFailure(managedSettingsError(error));
    } finally {
      await props.onReload();
      setSaving(false);
    }
  }

  const kindRows = createMemo(() => {
    const kindMeta = new Map((props.snapshot?.kinds ?? []).map(k => [k.id, k]));
    const ids: string[] = [];
    const seen = new Set<string>();
    for (const k of props.snapshot?.kinds ?? []) {
      if (!seen.has(k.id)) {
        seen.add(k.id);
        ids.push(k.id);
      }
    }
    for (const v of values()) {
      const m = /^kind\.([^.]+)\./.exec(v.key);
      if (m && !seen.has(m[1]!)) {
        seen.add(m[1]!);
        ids.push(m[1]!);
      }
    }
    return ids
      .map(id => ({
        id,
        meta: kindMeta.get(id),
        retain: valueByKey().get(`kind.${id}.retain_days`),
        autoQuarantine: valueByKey().get(`kind.${id}.auto_quarantine`),
        autoPurge: valueByKey().get(`kind.${id}.auto_purge`),
      }))
      .filter(row => row.retain || row.autoQuarantine || row.autoPurge);
  });

  const focus = (id: string) => focusSettingWhenPresent(section, id, rafFocusClock);

  createEffect(() => {
    const target = props.targetSetting;
    if (!props.snapshot || !target || target.seq === handledTargetSeq) return;
    handledTargetSeq = target.seq;
    const nextTab = tabForManagedSetting(target.id);
    setAdding(false);
    setMissing(undefined);
    setFilter("");
    setAdvanced(true);
    setActiveTab(nextTab);
    const locId = locationIdForSetting(target.id);
    if (locId) {
      setExpanded(locId);
    }
    focus(target.id);
  });

  function jumpToTab(tab: ManagedSettingsTab, settingId?: string) {
    if (tab !== "locations") setAdvanced(true);
    setActiveTab(tab);
    if (settingId) focus(settingId);
  }

  function onTabKeyDown(event: KeyboardEvent, index: number) {
    let next: number | undefined;
    if (event.key === "ArrowRight") next = (index + 1) % TABS.length;
    else if (event.key === "ArrowLeft") next = (index - 1 + TABS.length) % TABS.length;
    else if (event.key === "Home") next = 0;
    else if (event.key === "End") next = TABS.length - 1;
    if (next === undefined) return;
    event.preventDefault();
    const targetTab = TABS[next]!;
    setActiveTab(targetTab.id);
    queueMicrotask(() => {
      section?.querySelector<HTMLButtonElement>(`[data-testid="managed-tab-${targetTab.id}"]`)?.focus();
    });
  }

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
        setFilter("");
        setOfferScanAfterSave(true);
        const notes: string[] = [];
        if (options?.pinToFavorites) {
          try {
            await execute("hotlist.add", {
              record: {
                id: "",
                name: edit.draft.id,
                target: localFavoriteTarget(edit.draft.path),
              },
            });
            notes.push("Location saved and pinned to Favorites.");
          } catch (pinError) {
            notes.push(`Location saved, but could not pin to Favorites: ${managedSettingsError(pinError)}`);
          }
        }
        if (options?.wiring) {
          try {
            const wired = await runWiring({ action: "repair", ...options.wiring });
            notes.push(notes.length ? "Tool wiring set up." : "Location saved and tool wiring set up.");
            if (wired.restartNeeded) {
              notes.push("Restart programs that are already open (for example T3 Code or your terminal) so they use the managed folders.");
            }
          } catch (wiringError) {
            notes.push(
              `${notes.length ? "Tool" : "Location saved, but tool"} wiring failed: ${managedSettingsError(wiringError)}. Use Repair wiring under Tool wiring.`,
            );
          }
        }
        setNotice(notes.length ? notes.join(" ") : "Location saved.");
      } else if (edit.action === "remove-missing") {
        const count = Object.keys(edit.reviewed ?? {}).length;
        setMissing(undefined);
        setFilter("");
        setExpanded(undefined);
        setNotice(`Removed ${count} missing ${count === 1 ? "location" : "locations"} from Settings. No files were deleted.`);
      } else if (edit.action === "remove-root") {
        setStopping(undefined);
        setFilter("");
        setExpanded(undefined);
        setNotice("Location removed.");
      } else {
        setNotice("Setting saved.");
      }
      setReviewing(undefined);
      await props.onReload();
    } catch (error) {
      if (edit.action === "remove-missing") setMissing(undefined);
      setFailure(managedSettingsError(error));
    } finally {
      setSaving(false);
      if (notice()) focus(target);
      else if (edit.action === "remove-missing") focus("managed.missing");
    }
  }

  async function checkMissing() {
    setSaving(true);
    setFailure("");
    setNotice("");
    setOfferScanAfterSave(false);
    try {
      const result = await editManagedSettings({ action: "remove-missing" }, true);
      const paths = result.missingLocations;
      if (paths && Object.keys(paths).length) {
        setMissing(paths);
      } else {
        setNotice("No missing locations to remove. Helm keeps session locations and skips unavailable parent folders.");
      }
    } catch (error) {
      setFailure(managedSettingsError(error));
    } finally {
      setSaving(false);
      focus(missing() ? "managed.missing.cancel" : "managed.missing");
    }
  }

  function openWizard() {
    setActiveTab("locations");
    setAdding(true);
    setFailure("");
    setNotice("");
  }

  const isBusyFor = (key?: string) =>
    saving() || adding() || !!missing() || !!stopping() || (!!reviewing() && reviewing() !== key);

  return (
    <section ref={section} class="managed-settings">
      <header class="managed-settings__hero">
        <div class="managed-settings__hero-row">
          <div class="managed-settings__hero-copy">
            <h3 class="settings-overlay__panel-title">Developer Storage</h3>
            <p class="settings-overlay__panel-copy">
              Monitor free space and clean up idle build files where they are.
            </p>
          </div>
          <Show when={props.snapshot && !adding() && locations().length > 0}>
            <button
              hidden={!advanced()}
              type="button"
              class="shell-overlay__btn shell-overlay__btn--primary managed-btn-with-icon"
              data-testid="managed-settings-add"
              data-setting-id={ADD_MANAGED_LOCATION}
              disabled={isBusyFor()}
              onClick={openWizard}
            >
              <Glyph name="plus" class="managed-btn-icon" />Add location
            </button>
          </Show>
        </div>

        <Show when={!adding() && !advanced()}><DeveloperStorage /></Show>
        <Show when={props.snapshot}>
          {snapshot => (
            <>
              <Show when={!adding()}>
                <div class="managed-summary-strip">
                  <button
                    type="button"
                    class="shell-overlay__btn managed-btn-with-icon"
                    data-testid="managed-advanced"
                    aria-expanded={advanced()}
                    disabled={isBusyFor()}
                    onClick={() => {
                      setActiveTab("locations");
                      setAdvanced(!advanced());
                    }}
                  >
                    <Glyph name={advanced() ? "caretDown" : "caretRight"} class="managed-btn-icon" />
                    Advanced settings
                  </button>
                  <span class="managed-control__help">
                    {advanced() ? "Automation, tools and protection" : `${locations().length} ${locations().length === 1 ? "location" : "locations"}`}
                    {!advanced() && schedule().installed ? " | Daily check on" : ""}
                  </span>
                  <Show when={activeTab() === "locations" && locations().length > 0}>
                    <button
                      hidden={!advanced()}
                      type="button"
                      class="shell-overlay__btn managed-remove-missing"
                      data-testid="managed-remove-missing"
                      data-setting-id="managed.missing"
                      disabled={isBusyFor()}
                      onClick={() => void checkMissing()}
                    >Remove missing locations…</button>
                  </Show>
                </div>
                <Show when={advanced() && !missing()}>
                  <div class="managed-summary-strip">
                    <Show when={scheduleDesc()}>
                      <button
                        type="button"
                        class="managed-summary-chip"
                        classList={{ "managed-summary-chip--on": schedule().installed }}
                        onClick={() => jumpToTab("automation", SCHEDULE_DAILY_SETTING)}
                      >
                        <span
                          class="managed-status-dot"
                          classList={{ "managed-status-dot--on": schedule().installed }}
                          aria-hidden="true"
                        />
                        <span>Daily check: {schedule().installed ? "On" : "Off"}</span>
                      </button>
                    </Show>
                    <Show when={snapshot().tools.length > 0}>
                      <button
                        type="button"
                        class="managed-summary-chip"
                        classList={{ "managed-summary-chip--on": activeToolCount() > 0 }}
                        onClick={() => jumpToTab("tools")}
                      >
                        <Glyph name="wrench" class="managed-summary-chip__icon" />
                        <span>
                          {activeToolCount()} of {snapshot().tools.length} tools on
                        </span>
                        <Show when={detectedToolCount() > 0}>
                          <span class="managed-summary-chip__note">· {detectedToolCount()} in active folder</span>
                        </Show>
                      </button>
                    </Show>
                  </div>

                  <div
                    class="managed-tabs"
                    role="tablist"
                    aria-label="Managed folders settings"
                    data-testid="managed-settings-tabs"
                  >
                    <For each={TABS}>{(tab, index) => {
                      const selected = () => activeTab() === tab.id;
                      return (
                        <button
                          type="button"
                          role="tab"
                          id={`managed-tab-${tab.id}`}
                          aria-selected={selected()}
                          aria-controls={`managed-tabpanel-${tab.id}`}
                          tabIndex={selected() ? 0 : -1}
                          class="managed-tab"
                          classList={{ "managed-tab--active": selected() }}
                          data-testid={`managed-tab-${tab.id}`}
                          onClick={() => setActiveTab(tab.id)}
                          onKeyDown={event => onTabKeyDown(event, index())}
                        >
                          <span>{tab.label}</span>
                          <Show when={tab.id === "locations" && locations().length > 0}>
                            <span class="managed-tab__count">{locations().length}</span>
                          </Show>
                          <Show when={tab.id === "automation" && schedule().installed}>
                            <span class="managed-status-dot managed-status-dot--on" aria-hidden="true" />
                          </Show>
                          <Show when={tab.id === "tools" && activeToolCount() > 0}>
                            <span class="managed-tab__count">{activeToolCount()}</span>
                          </Show>
                        </button>
                      );
                    }}</For>
                  </div>
                </Show>
              </Show>
            </>
          )}
        </Show>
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

          {/* ---- TAB 1: LOCATIONS ---- */}
          <Show when={activeTab() === "locations"}>
            <div
              id="managed-tabpanel-locations"
              hidden={!advanced() && !adding() && !missing()}
              role={advanced() && !adding() && !missing() ? "tabpanel" : undefined}
              aria-labelledby={advanced() && !adding() && !missing() ? "managed-tab-locations" : undefined}
              class="managed-tabpanel"
            >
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
                      Add a folder for temporary builds, caches, or scratch work. Saving only sets it up — nothing is moved or deleted.
                    </p>
                  </div>
                  <button
                    type="button"
                    class="shell-overlay__btn shell-overlay__btn--primary managed-btn-with-icon"
                    data-testid="managed-settings-add"
                    data-setting-id={ADD_MANAGED_LOCATION}
                    disabled={isBusyFor()}
                    onClick={openWizard}
                  >
                    <Glyph name="plus" class="managed-btn-icon" />Add a managed location
                  </button>
                </div>
              </Show>

              <Show when={missing()}>{paths => (
                <section class="managed-confirm" data-testid="managed-missing-review">
                  <h4 class="managed-confirm__title">
                    Remove {Object.keys(paths()).length} missing {Object.keys(paths()).length === 1 ? "location" : "locations"}?
                  </h4>
                  <p class="managed-confirm__copy">
                    Helm checked all saved locations. Only the entries listed below will be removed from Settings.
                    No files will be deleted. Session locations and folders with unavailable parents are skipped.
                  </p>
                  <ul class="managed-missing-list" aria-label="Missing locations" tabIndex={0}>
                    <For each={Object.entries(paths())}>{([id, path]) => (
                      <li class="managed-confirm__path"><strong>{id}</strong> {displayPath(path)}</li>
                    )}</For>
                  </ul>
                  <div class="managed-settings__actions">
                    <button type="button" class="shell-overlay__btn" data-testid="managed-missing-cancel"
                      data-setting-id="managed.missing.cancel" disabled={saving()}
                      onClick={() => { setMissing(undefined); focus("managed.missing"); }}>Cancel</button>
                    <button type="button" class="shell-overlay__btn shell-overlay__btn--danger"
                      data-testid="managed-missing-confirm" disabled={saving()}
                      onClick={() => void save({ action: "remove-missing", reviewed: paths() }, ADD_MANAGED_LOCATION)}>
                      Remove {Object.keys(paths()).length} from Settings
                    </button>
                  </div>
                </section>
              )}</Show>
              <Show when={!adding() && !missing() && locations().length > 1}>
                <input
                  class="shell-overlay__filter"
                  type="search"
                  aria-label="Find a location by name or path"
                  placeholder="Find a location by name or path"
                  data-testid="managed-filter"
                  value={filter()}
                  disabled={isBusyFor()}
                  onInput={event => setFilter(event.currentTarget.value)}
                />
                <Show when={!visibleLocations().length}>
                  <p class="managed-control__help">No matching locations. Try another name or path.</p>
                </Show>
              </Show>
              <div class="managed-cards" hidden={adding() || !!missing()}>
                <For each={visibleLocations()}>{id => (
                  <ManagedLocationCard
                    id={id}
                    snapshot={snapshot()}
                    descriptions={descriptions()}
                    valueByKey={valueByKey()}
                    locations={locations()}
                    collapsed={expanded() !== id}
                    onToggleCollapse={() => setExpanded(current => current === id ? undefined : id)}
                    scheduleInstalled={schedule().installed}
                    stopping={stopping() === id}
                    busyFor={isBusyFor}
                    saving={saving()}
                    onRequestStop={() => {
                      setStopping(id);
                      setFailure("");
                      setNotice("");
                      focus(`managed.stop.cancel.${id}`);
                    }}
                    onCancelStop={() => {
                      setStopping(undefined);
                      setFailure("");
                      focus(`managed.stop.${id}`);
                    }}
                    onConfirmStop={() => void save({ action: "remove-root", id }, ADD_MANAGED_LOCATION)}
                    onReview={(key, open) => setReviewing(open ? key : undefined)}
                    onSave={(edit, key) => save(edit, key)}
                    onOpenAutomation={() => jumpToTab("automation", SCHEDULE_DAILY_SETTING)}
                  />
                )}</For>
              </div>
            </div>
          </Show>

          {/* ---- TAB 2: AUTOMATION ---- */}
          <Show when={activeTab() === "automation"}>
            <div
              id="managed-tabpanel-automation"
              role="tabpanel"
              aria-labelledby="managed-tab-automation"
              class="managed-tabpanel"
            >
              <Show when={scheduleDesc()}>{desc => (
                <section class="managed-section" data-testid="managed-schedule-section">
                  <div class="managed-section__head">
                    <h4 class="managed-section__title">Daily check</h4>
                    <Show when={schedule().backend}>
                      {backend => <span class="managed-pill">{backend()}</span>}
                    </Show>
                  </div>
                  <div class="managed-card">
                    <div class="managed-settings__control">
                      <div class="managed-control__main">
                        <div class="managed-control__copy">
                          <div class="managed-control__label-row">
                            <span class="managed-control__label">{desc().label}</span>
                            <span
                              class="managed-pill"
                              classList={{ "managed-pill--detected": schedule().installed }}
                            >
                              {schedule().installed ? "Scheduled" : "Off"}
                            </span>
                            <SettingIdDisclosure
                              settingId={SCHEDULE_DAILY_SETTING}
                              allowedValues={desc().allowedValues}
                              defaultValue={desc().default}
                            />
                          </div>
                          <p class="managed-control__help">
                            {schedule().installed
                              ? "Runs once per day via your operating system’s scheduler — no background daemon. Report-only unless automatic cleanup is enabled below or on a location."
                              : "Installs a daily task in your operating system’s scheduler (no background daemon). Report-only by default — changes no files unless you opt in."}
                          </p>
                        </div>
                        <div class="managed-switch-cluster">
                          <Show when={schedule().installed}>
                            <button
                              type="button"
                              class="shell-overlay__btn settings-reset-btn"
                              disabled={isBusyFor(SCHEDULE_DAILY_SETTING)}
                              aria-label={`Reset ${desc().label} to default`}
                              onClick={() => void toggleSchedule(false)}
                            >Reset</button>
                          </Show>
                          <button
                            type="button"
                            class="managed-switch"
                            role="switch"
                            aria-checked={schedule().installed}
                            aria-label={desc().label}
                            data-setting-id={SCHEDULE_DAILY_SETTING}
                            data-testid="managed-schedule-toggle"
                            disabled={isBusyFor(SCHEDULE_DAILY_SETTING) || !!schedule().unavailableReason}
                            onClick={() => void toggleSchedule(!schedule().installed)}
                          />
                        </div>
                      </div>
                      <Show when={schedule().unavailableReason}>
                        {reason => (
                          <p class="managed-control__error" role="alert">
                            <Glyph name="warning" class="managed-control__error-icon" />
                            <span>{reason()}</span>
                          </p>
                        )}
                      </Show>
                    </div>
                  </div>
                </section>
              )}</Show>

              <Show when={kindRows().length > 0}>
                <section class="managed-section">
                  <div class="managed-section__head">
                    <h4 class="managed-section__title">Folder types</h4>
                  </div>
                  <p class="managed-section__copy">
                    Default keep time and automatic daily cleanup for each folder type. Individual locations can override these.
                  </p>
                  <div class="managed-card">
                    <div class="managed-kind-table" role="region" aria-label="Folder type defaults">
                      <div class="managed-kind-table__head" aria-hidden="true">
                        <span>Folder type</span>
                        <span>Keep for</span>
                        <span>Auto set-aside</span>
                        <span>Auto delete</span>
                      </div>
                      <For each={kindRows()}>{row => (
                        <ManagedKindRow
                          id={row.id}
                          meta={row.meta}
                          retain={row.retain}
                          autoQuarantine={row.autoQuarantine}
                          autoPurge={row.autoPurge}
                          descriptions={descriptions()}
                          scheduleInstalled={schedule().installed}
                          busyFor={isBusyFor}
                          onReview={(key, open) => setReviewing(open ? key : undefined)}
                          onSave={(edit, key) => save(edit, key)}
                        />
                      )}</For>
                    </div>
                  </div>
                </section>
              </Show>
            </div>
          </Show>

          {/* ---- TAB 3: TOOLS & SHELLS ---- */}
          <Show when={activeTab() === "tools"}>
            <div
              id="managed-tabpanel-tools"
              role="tabpanel"
              aria-labelledby="managed-tab-tools"
              class="managed-tabpanel"
            >
              <section class="managed-card managed-quick-setup" data-testid="managed-auto-configure-card">
                <div class="managed-quick-setup__copy">
                  <div class="managed-control__label-row">
                    <span class="managed-control__label">Auto-configure tools</span>
                    <Show when={selectedAutoConfigRoot() && autoConfigPlan().length === 0}>
                      <span class="managed-pill managed-pill--detected">Configured</span>
                    </Show>
                  </div>
                  <p class="managed-control__help">
                    <Show
                      when={allocateLocations().length > 0}
                      fallback="Add a location with 'Create folders here' on the Locations tab to auto-configure session folders and tools."
                    >
                      Sets Session, Cache, and Scratch folders to this location, turns on Helm terminal auto-apply, and enables all tools.
                    </Show>
                  </p>
                </div>
                <Show when={allocateLocations().length > 0}>
                  <div class="managed-quick-setup__actions">
                    <Show when={allocateLocations().length > 1}>
                      <select
                        aria-label="Managed location for auto-configure"
                        data-testid="managed-auto-configure-location"
                        class="shell-overlay__filter managed-select managed-select--compact"
                        value={selectedAutoConfigRoot()}
                        disabled={isBusyFor("managed.auto-configure")}
                        onChange={event => setAutoConfigRoot(event.currentTarget.value)}
                      >
                        <For each={allocateLocations()}>{id => (
                          <option value={id} selected={selectedAutoConfigRoot() === id}>{id}</option>
                        )}</For>
                      </select>
                    </Show>
                    <button
                      type="button"
                      class="shell-overlay__btn shell-overlay__btn--primary"
                      data-testid="managed-auto-configure-btn"
                      disabled={isBusyFor("managed.auto-configure") || autoConfigPlan().length === 0}
                      onClick={() => void runAutoConfigureTools()}
                    >
                      {autoConfigPlan().length === 0
                        ? "All tools configured"
                        : `Auto-configure for ${selectedAutoConfigRoot()}`}
                    </button>
                  </div>
                </Show>
              </section>

              <Show when={sessionValues().length > 0}>
                <section class="managed-section">
                  <div class="managed-section__head">
                    <h4 class="managed-section__title">Session folders</h4>
                  </div>
                  <p class="managed-section__copy">
                    Where enabled tools place temporary, cache, and scratch folders during managed sessions.
                  </p>
                  <div class="managed-card">
                    <Show when={valueByKey().get("sessions.auto_env")}>{autoEnv => {
                      const desc = () => descriptions().get(autoEnv().descriptionId);
                      const enabled = () => autoEnv().value === true;
                      const readOnly = () => autoEnv().source.kind === "project";
                      return (
                        <Show when={desc()}>{d => (
                          <div class="managed-settings__control">
                            <div class="managed-control__main">
                              <div class="managed-control__copy">
                                <div class="managed-control__label-row">
                                  <span class="managed-control__label">{d().label}</span>
                                  <SourceBadge source={autoEnv().source} />
                                  <SettingIdDisclosure
                                    settingId={autoEnv().key}
                                    allowedValues={d().allowedValues}
                                    defaultValue={d().default}
                                  />
                                </div>
                                <p class="managed-control__help">{d().description}</p>
                              </div>
                              <div class="managed-switch-cluster">
                                <Show when={!readOnly() && autoEnv().source.kind !== "default"}>
                                  <button
                                    type="button"
                                    class="shell-overlay__btn settings-reset-btn"
                                    disabled={isBusyFor(autoEnv().key)}
                                    aria-label={`Reset ${d().label} to default`}
                                    onClick={() => void save({ action: "reset", setting: autoEnv().key }, autoEnv().key)}
                                  >Reset</button>
                                </Show>
                                <button
                                  type="button"
                                  class="managed-switch"
                                  role="switch"
                                  aria-checked={enabled()}
                                  aria-label={d().label}
                                  data-setting-id={autoEnv().key}
                                  disabled={isBusyFor(autoEnv().key) || readOnly()}
                                  onClick={() => void save(
                                    { action: "set", setting: autoEnv().key, value: enabled() ? "false" : "true" },
                                    autoEnv().key,
                                  )}
                                />
                              </div>
                            </div>
                          </div>
                        )}</Show>
                      );
                    }}</Show>
                    <Show when={sessionValues().some(v => v.key !== "sessions.auto_env")}>
                      <div class="managed-field-grid managed-field-grid--sessions">
                        <For each={sessionValues().filter(v => v.key !== "sessions.auto_env")}>{item => {
                          const desc = descriptions().get(item.descriptionId);
                          return desc ? (
                            <ManagedValueControl
                              value={item}
                              description={desc}
                              snapshot={snapshot()}
                              locations={locations()}
                              compact
                              busy={isBusyFor(item.key)}
                              onReview={open => setReviewing(open ? item.key : undefined)}
                              onSave={edit => save(edit, item.key)}
                            />
                          ) : null;
                        }}</For>
                      </div>
                    </Show>
                  </div>
                </section>
              </Show>

              <Show when={snapshot().tools.length > 0}>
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
                    <Show when={profilesValue() && toolsSource()?.kind !== "default"}>
                      <button
                        type="button"
                        class="shell-overlay__btn settings-reset-btn"
                        disabled={isBusyFor("profiles")}
                        aria-label="Reset Enabled tools to default"
                        onClick={() => void save({ action: "reset", setting: "profiles" }, "managed.tools-heading")}
                      >Reset all tools</button>
                    </Show>
                  </div>
                  <p class="managed-section__copy">
                    Redirects build and cache folders for enabled tools into your Session folders. Turn on any tool you use across projects.
                  </p>
                  <Show when={props.activeFolderPath}>
                    {folder => (
                      <p class="managed-section__checked">
                        Project match checked in <code>{displayPath(folder())}</code>
                      </p>
                    )}
                  </Show>
                  <div class="managed-card">
                    <div class="managed-tool-grid">
                      <For each={snapshot().tools}>{tool => (
                        <div
                          class="managed-tool-tile"
                          classList={{
                            "managed-tool-tile--active": tool.active,
                            "managed-tool-tile--detected": tool.detected,
                          }}
                        >
                          <div class="managed-tool-tile__top">
                            <div class="managed-tool-tile__title">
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
                            </div>
                            <button
                              type="button"
                              class="managed-switch"
                              role="switch"
                              aria-checked={tool.active}
                              aria-label={toolLabel(tool.id)}
                              data-setting-id={toolSettingId(tool.id)}
                              disabled={isBusyFor(toolSettingId(tool.id))}
                              onClick={() => void save(
                                { action: "set-profile", id: tool.id, active: !tool.active },
                                toolSettingId(tool.id),
                              )}
                            />
                          </div>
                          <p class="managed-tool-row__desc">{tool.description}</p>
                          <div class="managed-tool-tile__foot">
                            <details class="managed-id-details">
                              <summary title="Show setting id">id</summary>
                              <code>{toolSettingId(tool.id)}</code>
                            </details>
                            <button
                              type="button"
                              class="shell-overlay__btn settings-reset-btn"
                              disabled={isBusyFor(toolSettingId(tool.id)) || !tool.active}
                              aria-label={`Reset ${toolLabel(tool.id)} to default`}
                              onClick={() => void save(
                                { action: "set-profile", id: tool.id, active: false },
                                toolSettingId(tool.id),
                              )}
                            >Reset</button>
                          </div>
                        </div>
                      )}</For>
                    </div>
                    <Show when={toolsSource() && toolsSource()!.kind !== "default"}>
                      <div class="managed-card__foot" tabIndex={-1} data-setting-id="profiles">
                        <Source source={toolsSource()!} />
                      </div>
                    </Show>
                  </div>
                </section>
              </Show>

              <ManagedToolWiring />
            </div>
          </Show>

          {/* ---- TAB 4: PROTECTION ---- */}
          <Show when={activeTab() === "protection"}>
            <div
              id="managed-tabpanel-protection"
              role="tabpanel"
              aria-labelledby="managed-tab-protection"
              class="managed-tabpanel"
            >
              <Show when={policyValues().length > 0}>
                <section class="managed-section">
                  <div class="managed-section__head">
                    <h4 class="managed-section__title">Protection and limits</h4>
                  </div>
                  <p class="managed-section__copy">
                    Maximum keep period across all folders, and name patterns Helm will never touch.
                  </p>
                  <div class="managed-card">
                    <div class="managed-card__rows">
                      <For each={policyValues()}>{item => {
                        const desc = descriptions().get(item.descriptionId);
                        return desc ? (
                          <ManagedValueControl
                            value={item}
                            description={desc}
                            snapshot={snapshot()}
                            locations={locations()}
                            busy={isBusyFor(item.key)}
                            onReview={open => setReviewing(open ? item.key : undefined)}
                            onSave={edit => save(edit, item.key)}
                          />
                        ) : null;
                      }}</For>
                    </div>
                  </div>
                </section>
              </Show>

              <Show when={remainingValues().length > 0}>
                <section class="managed-section">
                  <div class="managed-section__head">
                    <h4 class="managed-section__title">Other settings</h4>
                  </div>
                  <div class="managed-card">
                    <div class="managed-card__rows">
                      <For each={remainingValues()}>{item => {
                        const desc = descriptions().get(item.descriptionId);
                        return desc ? (
                          <ManagedValueControl
                            value={item}
                            description={desc}
                            snapshot={snapshot()}
                            locations={locations()}
                            busy={isBusyFor(item.key)}
                            onReview={open => setReviewing(open ? item.key : undefined)}
                            onSave={edit => save(edit, item.key)}
                          />
                        ) : null;
                      }}</For>
                    </div>
                  </div>
                </section>
              </Show>
            </div>
          </Show>
        </>}
      </Show>
    </section>
  );
}

/* ---- Location Card ---- */

function ManagedLocationCard(props: {
  id: string;
  snapshot: ManagedSettingsSnapshot;
  descriptions: Map<string, ManagedSettingDescription>;
  valueByKey: Map<string, ManagedSettingValue>;
  locations: string[];
  collapsed: boolean;
  onToggleCollapse: () => void;
  scheduleInstalled: boolean;
  stopping: boolean;
  busyFor: (key?: string) => boolean;
  saving: boolean;
  onRequestStop: () => void;
  onCancelStop: () => void;
  onConfirmStop: () => void;
  onReview: (key: string, open: boolean) => void;
  onSave: (edit: ManagedConfigEdit, key: string) => Promise<void>;
  onOpenAutomation: () => void;
}) {
  const field = (suffix: string) => props.valueByKey.get(`root.${props.id}.${suffix}`);
  const pathVal = () => props.valueByKey.get(`paths.${props.id}`);
  const idVal = () => field("id");
  const modeVal = () => field("mode");
  const layoutVal = () => field("layout");
  const kindVal = () => field("kind");
  const kindsVal = () => field("kinds");
  const retainVal = () => field("retain_days");
  const quarantineVal = () => field("quarantine_days");
  const lowSpaceVal = () => field("low_free_space_bytes");
  const autoQVal = () => field("auto_quarantine");
  const autoPVal = () => field("auto_purge");

  const locSource = () => idVal()?.source;
  const locPath = () => {
    const raw = pathVal()?.value;
    return raw ? displayPath(String(raw)) : undefined;
  };
  const quarantineDays = (): number | undefined => {
    const raw = quarantineVal()?.value;
    return typeof raw === "number" ? raw : undefined;
  };

  const modeSummary = () => {
    const m = modeVal()?.value;
    if (m === "allocate") return "Create here";
    if (m === "observe") return "Watch only";
    return undefined;
  };

  const typesSummary = () => {
    const ks = kindsVal()?.value;
    if (Array.isArray(ks) && ks.length > 0) {
      if (ks.includes("all")) return "All types";
      if (ks.length === 1) {
        return props.snapshot.kinds?.find(k => k.id === ks[0])?.label ?? String(ks[0]);
      }
      return `${ks.length} types`;
    }
    const single = kindVal()?.value;
    if (typeof single === "string" && single) {
      return props.snapshot.kinds?.find(k => k.id === single)?.label ?? single;
    }
    return undefined;
  };

  const hasStorage = () => !!(pathVal() || modeVal() || layoutVal() || kindVal() || kindsVal());
  const hasRetention = () => !!(retainVal() || quarantineVal() || lowSpaceVal());
  const hasAutoCleanup = () => !!(autoQVal() || autoPVal());

  const renderField = (val: ManagedSettingValue | undefined, compact = false) => {
    if (!val) return null;
    const desc = props.descriptions.get(val.descriptionId);
    if (!desc) return null;
    return (
      <ManagedValueControl
        value={val}
        description={desc}
        snapshot={props.snapshot}
        locations={props.locations}
        compact={compact}
        busy={props.busyFor(val.key)}
        onReview={open => props.onReview(val.key, open)}
        onSave={edit => props.onSave(edit, val.key)}
      />
    );
  };

  return (
    <section class="managed-card" data-testid={`managed-location-card-${props.id}`}>
      <div class="managed-card__head">
        <div class="managed-card__identity">
          <Glyph name="dir" class="managed-card__folder-icon" />
          <div class="managed-card__identity-text">
            <div class="managed-card__title-line">
              <h5
                id={`managed-setting-root.${props.id}.id`}
                tabIndex={-1}
                data-setting-id={`root.${props.id}.id`}
                class="managed-card__name"
              >{props.id}</h5>
              <Show when={locSource()?.kind === "project"}>
                <span class="managed-pill managed-pill--project">Project</span>
              </Show>
              <Show when={modeSummary()}>
                {m => <span class="managed-pill">{m()}</span>}
              </Show>
              <Show when={typesSummary()}>
                {t => <span class="managed-pill">{t()}</span>}
              </Show>
            </div>
            <Show when={locPath()}>
              {path => <p class="managed-card__path" title={path()}>{path()}</p>}
            </Show>
          </div>
        </div>
        <div class="managed-card__head-actions">
          <Show when={!props.collapsed && locSource()?.kind !== "project" && !props.stopping}>
            <button
              type="button"
              class="shell-overlay__btn managed-stop-btn"
              data-testid={`managed-location-stop-${props.id}`}
              data-setting-id={`managed.stop.${props.id}`}
              aria-label={`Stop managing ${props.id}`}
              disabled={props.busyFor(`managed.stop.${props.id}`)}
              onClick={props.onRequestStop}
            >Stop managing</button>
          </Show>
          <button
            type="button"
            class="shell-overlay__btn managed-btn-with-icon"
            data-testid={`managed-details-${props.id}`}
            disabled={props.busyFor()}
            aria-expanded={!props.collapsed}
            aria-label={`${props.collapsed ? "Show" : "Hide"} details for ${props.id}`}
            onClick={props.onToggleCollapse}
          >
            {props.collapsed ? "Details" : "Hide details"}
            <Glyph name={props.collapsed ? "caretRight" : "caretDown"} class="managed-btn-icon" />
          </button>
        </div>
      </div>

      <Show when={props.stopping}>
        <section data-testid="managed-location-stop-confirmation" class="managed-confirm">
          <div class="managed-confirm__head">
            <Glyph name="warning" class="managed-confirm__icon" />
            <div>
              <h5 class="managed-confirm__title">Stop managing {props.id}?</h5>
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
              data-setting-id={`managed.stop.cancel.${props.id}`}
              disabled={props.saving}
              onClick={props.onCancelStop}
            >Cancel</button>
            <button
              type="button"
              class="shell-overlay__btn shell-overlay__btn--danger"
              data-testid="managed-location-stop-confirm"
              disabled={props.saving}
              onClick={props.onConfirmStop}
            >Confirm stop managing</button>
          </div>
        </section>
      </Show>

      <Show when={!props.collapsed}>
        <div class="managed-card__body">
          <Show when={hasStorage()}>
            <div class="managed-subgroup">
              <div class="managed-subgroup__head">Storage &amp; types</div>
              <div class="managed-subgroup__rows">
                {renderField(pathVal())}
                <Show when={modeVal() || layoutVal()}>
                  <div class="managed-field-grid managed-field-grid--two">
                    {renderField(modeVal(), true)}
                    {renderField(layoutVal(), true)}
                  </div>
                </Show>
                <Show when={kindsVal() || kindVal()}>
                  <ManagedLocationTypesControl
                    rootId={props.id}
                    kindVal={kindVal()}
                    kindsVal={kindsVal()}
                    kindDesc={props.descriptions.get("root.<id>.kind")}
                    kindsDesc={props.descriptions.get("root.<id>.kinds")}
                    snapshot={props.snapshot}
                    busy={props.busyFor(`root.${props.id}.kinds`) || props.busyFor(`root.${props.id}.kind`)}
                    onReview={(key, open) => props.onReview(key, open)}
                    onSave={(edit, key) => props.onSave(edit, key)}
                  />
                </Show>
              </div>
            </div>
          </Show>

          <Show when={hasRetention()}>
            <div class="managed-subgroup">
              <div class="managed-subgroup__head">Keep times &amp; disk warning</div>
              <div class="managed-subgroup__rows">
                {renderField(retainVal())}
                {renderField(quarantineVal())}
                {renderField(lowSpaceVal())}
              </div>
            </div>
          </Show>

          <Show when={hasAutoCleanup()}>
            <div class="managed-subgroup">
              <div class="managed-subgroup__head">Automatic cleanup (during Daily check)</div>
              <Show when={!props.scheduleInstalled}>
                <div class="managed-schedule-gate" data-testid={`managed-schedule-gate-${props.id}`}>
                  <Glyph name="info" class="managed-note__icon" />
                  <span class="managed-schedule-gate__text">
                    Daily check is off. Turn on <strong>Check daily</strong> in Automation to enable automatic cleanup.
                  </span>
                  <button
                    type="button"
                    class="shell-overlay__btn managed-schedule-gate__btn"
                    data-testid={`managed-open-automation-${props.id}`}
                    onClick={props.onOpenAutomation}
                  >Open Automation</button>
                </div>
              </Show>
              <div class="managed-subgroup__rows">
                <Show when={autoQVal()}>{val => {
                  const desc = props.descriptions.get(val().descriptionId);
                  return desc ? (
                    <ManagedAutoCleanupControl
                      value={val()}
                      rootId={props.id}
                      description={desc}
                      quarantineDays={quarantineDays()}
                      scheduleInstalled={props.scheduleInstalled}
                      busy={props.busyFor(val().key)}
                      onReview={open => props.onReview(val().key, open)}
                      onSave={edit => props.onSave(edit, val().key)}
                    />
                  ) : null;
                }}</Show>
                <Show when={autoPVal()}>{val => {
                  const desc = props.descriptions.get(val().descriptionId);
                  return desc ? (
                    <ManagedAutoCleanupControl
                      value={val()}
                      rootId={props.id}
                      description={desc}
                      quarantineDays={quarantineDays()}
                      scheduleInstalled={props.scheduleInstalled}
                      busy={props.busyFor(val().key)}
                      onReview={open => props.onReview(val().key, open)}
                      onSave={edit => props.onSave(edit, val().key)}
                    />
                  ) : null;
                }}</Show>
              </div>
            </div>
          </Show>
        </div>
      </Show>
    </section>
  );
}

/* ---- Unified Location Types Control (replaces conflicting kind + raw kinds fields) ---- */

function ManagedLocationTypesControl(props: {
  rootId: string;
  kindVal?: ManagedSettingValue;
  kindsVal?: ManagedSettingValue;
  kindDesc?: ManagedSettingDescription;
  kindsDesc?: ManagedSettingDescription;
  snapshot: ManagedSettingsSnapshot;
  busy: boolean;
  onReview: (key: string, open: boolean) => void;
  onSave: (edit: ManagedConfigEdit, key: string) => Promise<void>;
}) {
  const allKinds = () => props.snapshot.kinds ?? [];
  const storedKindsList = (): string[] | null => {
    const v = props.kindsVal?.value;
    return Array.isArray(v) ? v.map(String) : null;
  };
  const storedSingleKind = (): string => {
    const v = props.kindVal?.value;
    return typeof v === "string" ? v : "";
  };
  const isMultiConfigured = () => storedKindsList() !== null;
  const readOnly = () =>
    props.kindsVal?.source.kind === "project" || props.kindVal?.source.kind === "project";

  // Mode: "all" | "selected" | "one"
  const derivedMode = (): "all" | "selected" | "one" => {
    const list = storedKindsList();
    if (list && list.includes("all")) return "all";
    if (list && list.length > 0) return "selected";
    return "one";
  };

  const [mode, setMode] = createSignal<"all" | "selected" | "one">(derivedMode());
  const [selected, setSelected] = createSignal<string[]>(
    storedKindsList()?.filter(k => k !== "all") ?? [],
  );
  const [single, setSingle] = createSignal(storedSingleKind());
  const [validated, setValidated] = createSignal<string>();
  const [error, setError] = createSignal("");
  const [proposal, setProposal] = createSignal<ManagedConfigEdit>();

  let lastSignature = "";
  createEffect(() => {
    const sig = JSON.stringify([storedKindsList(), storedSingleKind()]);
    if (sig !== lastSignature) {
      lastSignature = sig;
      setMode(derivedMode());
      setSelected(storedKindsList()?.filter(k => k !== "all") ?? []);
      setSingle(storedSingleKind());
      setError("");
      setProposal(undefined);
    }
  });

  const activeKey = () =>
    mode() === "one"
      ? (props.kindVal?.key ?? `root.${props.rootId}.kind`)
      : (props.kindsVal?.key ?? `root.${props.rootId}.kinds`);

  const dirty = () => {
    if (mode() !== derivedMode()) return true;
    if (mode() === "selected") {
      const a = [...selected()].sort().join(",");
      const b = [...(storedKindsList() ?? [])].sort().join(",");
      return a !== b;
    }
    if (mode() === "one") return single() !== storedSingleKind();
    return false;
  };

  const toEdit = (): ManagedConfigEdit => {
    if (mode() === "all") {
      return { action: "set", setting: `root.${props.rootId}.kinds`, value: "all" };
    }
    if (mode() === "selected") {
      return {
        action: "set",
        setting: `root.${props.rootId}.kinds`,
        value: selected().length > 0 ? JSON.stringify(selected()) : "unset",
      };
    }
    return {
      action: "set",
      setting: `root.${props.rootId}.kind`,
      value: single() || "unset",
    };
  };

  const draftSignature = () => JSON.stringify([mode(), selected(), single()]);

  createEffect(() => {
    const sig = draftSignature();
    setValidated(undefined);
    setError("");
    if (readOnly() || !dirty()) return;
    if (mode() === "selected" && selected().length === 0) {
      setError("Pick at least one folder type, or switch to All types.");
      return;
    }
    let active = true;
    const timer = setTimeout(async () => {
      try {
        await editManagedSettings(toEdit(), true);
        if (active) setValidated(sig);
      } catch (err) {
        if (active) setError(managedSettingsError(err));
      }
    }, 175);
    onCleanup(() => { active = false; clearTimeout(timer); });
  });

  function toggleType(kindId: string) {
    setSelected(prev =>
      prev.includes(kindId) ? prev.filter(id => id !== kindId) : [...prev, kindId],
    );
  }

  function submitEdit() {
    if (props.busy || readOnly() || !dirty() || validated() !== draftSignature()) return;
    const edit = toEdit();
    if (edit.action === "set" && isRetentionSetting(edit.setting)) {
      setProposal(edit);
      props.onReview(edit.setting, true);
    } else {
      void props.onSave(edit, activeKey());
    }
  }

  const activeSource = () =>
    (isMultiConfigured() ? props.kindsVal?.source : props.kindVal?.source) ?? { kind: "default" as const };
  const activeDesc = () => (mode() === "one" ? props.kindDesc : props.kindsDesc) ?? props.kindDesc ?? props.kindsDesc;
  const fieldId = `managed-setting-types-${props.rootId}`;

  return (
    <form
      class="managed-settings__control"
      classList={{ "managed-settings__control--dirty": dirty() }}
      onSubmit={event => {
        event.preventDefault();
        submitEdit();
      }}
    >
      <div class="managed-control__main">
        <div class="managed-control__copy">
          <div class="managed-control__label-row">
            <span class="managed-control__label">Folder types</span>
            <SourceBadge source={activeSource()} />
            <Show when={activeDesc()}>{desc => (
              <SettingIdDisclosure
                settingId={activeKey()}
                allowedValues={desc().allowedValues}
                defaultValue={desc().default}
              />
            )}</Show>
          </div>
          <p class="managed-control__help">
            Choose whether this location holds all folder types, a selected set, or one type.
          </p>
        </div>

        <Show when={!readOnly() && props.kindsVal}>
          <div
            class="managed-segmented"
            role="radiogroup"
            aria-label={`Folder types scope for ${props.rootId}`}
            data-setting-id={props.kindsVal?.key}
          >
            <button
              type="button"
              role="radio"
              aria-checked={mode() === "all"}
              class="managed-segmented__btn"
              classList={{ "managed-segmented__btn--active": mode() === "all" }}
              disabled={props.busy || !!proposal()}
              onClick={() => setMode("all")}
            >All types</button>
            <button
              type="button"
              role="radio"
              aria-checked={mode() === "selected"}
              class="managed-segmented__btn"
              classList={{ "managed-segmented__btn--active": mode() === "selected" }}
              disabled={props.busy || !!proposal()}
              onClick={() => {
                setMode("selected");
                if (selected().length === 0) {
                  setSelected(allKinds().slice(0, 2).map(k => k.id));
                }
              }}
            >Selected</button>
            <button
              type="button"
              role="radio"
              aria-checked={mode() === "one"}
              class="managed-segmented__btn"
              classList={{ "managed-segmented__btn--active": mode() === "one" }}
              disabled={props.busy || !!proposal()}
              onClick={() => setMode("one")}
            >Single type</button>
          </div>
        </Show>
      </div>

      <Show when={mode() === "selected" && !readOnly()}>
        <div class="managed-type-chips" role="group" aria-label={`Selected folder types for ${props.rootId}`}>
          <For each={allKinds()}>{kind => {
            const checked = () => selected().includes(kind.id);
            return (
              <button
                type="button"
                class="managed-type-chip"
                classList={{ "managed-type-chip--active": checked() }}
                aria-pressed={checked()}
                disabled={props.busy || !!proposal()}
                onClick={() => toggleType(kind.id)}
              >
                <Show when={checked()}>
                  <Glyph name="check" class="managed-type-chip__check" />
                </Show>
                <span>{kind.label}</span>
              </button>
            );
          }}</For>
        </div>
      </Show>

      <Show when={mode() === "one" && props.kindVal}>
        <div class="managed-control__inline-row">
          <Show
            when={!readOnly()}
            fallback={
              <span
                id={fieldId}
                tabIndex={0}
                data-setting-id={props.kindVal!.key}
                class="managed-control__readonly-val"
              >
                {allKinds().find(k => k.id === single())?.label ?? (single() || "Use each folder’s type")}
              </span>
            }
          >
            <select
              id={fieldId}
              data-setting-id={props.kindVal!.key}
              aria-label={`Type at ${props.rootId}`}
              class="shell-overlay__filter managed-select"
              value={single()}
              disabled={props.busy || !!proposal()}
              onChange={event => setSingle(event.currentTarget.value)}
            >
              <option value="" selected={single() === ""}>Use each folder’s type</option>
              <For each={allKinds()}>{kind => (
                <option value={kind.id} selected={single() === kind.id}>{kind.label}</option>
              )}</For>
            </select>
          </Show>
          <Show when={single()}>
            <span class="managed-control__hint">Resetting the type also resets Keep for here.</span>
          </Show>
        </div>
      </Show>

      <Show when={error()}>
        <p class="managed-control__error" role="alert">
          <Glyph name="warning" class="managed-control__error-icon" />
          <span>{error()}</span>
        </p>
      </Show>

      <Show when={!proposal() && !readOnly() && dirty()}>
        <div class="managed-control__foot">
          <div class="managed-control__meta">
            <Source source={activeSource()} hideDefault />
          </div>
          <div class="managed-settings__actions">
            <button
              type="button"
              class="shell-overlay__btn settings-reset-btn"
              disabled={props.busy}
              onClick={() => {
                setMode(derivedMode());
                setSelected(storedKindsList()?.filter(k => k !== "all") ?? []);
                setSingle(storedSingleKind());
              }}
            >Discard</button>
            <button
              type="submit"
              class="shell-overlay__btn shell-overlay__btn--primary"
              disabled={props.busy || validated() !== draftSignature()}
              data-testid={mode() === "one" ? "managed-retention-review" : undefined}
            >{mode() === "one" ? "Preview" : "Save"}</button>
          </div>
        </div>
      </Show>

      <Show when={proposal()} keyed>
        {edit => (
          <ManagedRetentionReview
            edit={edit}
            busy={props.busy}
            onSave={() => void props.onSave(edit, activeKey())}
            onBack={() => {
              setProposal(undefined);
              props.onReview(activeKey(), false);
              queueMicrotask(() => document.getElementById(fieldId)?.focus());
            }}
          />
        )}
      </Show>
    </form>
  );
}

/* ---- Folder Type Matrix Row (Automation tab) ---- */

function ManagedKindRow(props: {
  id: string;
  meta?: ManagedLocationKind;
  retain?: ManagedSettingValue;
  autoQuarantine?: ManagedSettingValue;
  autoPurge?: ManagedSettingValue;
  descriptions: Map<string, ManagedSettingDescription>;
  scheduleInstalled: boolean;
  busyFor: (key?: string) => boolean;
  onReview: (key: string, open: boolean) => void;
  onSave: (edit: ManagedConfigEdit, key: string) => Promise<void>;
}) {
  const isCache = () => props.id === "cache";
  const label = () => props.meta?.label ?? props.id;
  const example = () => props.meta?.example ?? "Custom folder type";

  const retainText = () => {
    const v = props.retain?.value;
    return v == null ? "" : String(v);
  };
  const [daysInput, setDaysInput] = createSignal(retainText());
  const [validated, setValidated] = createSignal<string>();
  const [error, setError] = createSignal("");
  const [proposal, setProposal] = createSignal<ManagedConfigEdit>();
  const [confirmAuto, setConfirmAuto] = createSignal<"auto_quarantine" | "auto_purge">();

  let lastRetainText = retainText();
  createEffect(() => {
    const next = retainText();
    if (next !== lastRetainText) {
      lastRetainText = next;
      setDaysInput(next);
      setError("");
      setProposal(undefined);
    }
  });

  const retainDirty = () => props.retain !== undefined && daysInput() !== retainText();
  const retainReadOnly = () => props.retain?.source.kind === "project";
  const retainKey = () => props.retain?.key ?? `kind.${props.id}.retain_days`;

  const toRetainEdit = (next: string): ManagedConfigEdit => ({
    action: "set",
    setting: retainKey(),
    value: next.trim() === "" ? "none" : next.trim(),
  });

  createEffect(() => {
    const next = daysInput();
    setValidated(undefined);
    setError("");
    if (!props.retain || retainReadOnly() || !retainDirty()) return;
    let active = true;
    const timer = setTimeout(async () => {
      try {
        await editManagedSettings(toRetainEdit(next), true);
        if (active) setValidated(next);
      } catch (err) {
        if (active) setError(managedSettingsError(err));
      }
    }, 175);
    onCleanup(() => { active = false; clearTimeout(timer); });
  });

  const autoQOn = () => props.autoQuarantine?.value === true;
  const autoPOn = () => props.autoPurge?.value === true;

  async function toggleKindAuto(field: "auto_quarantine" | "auto_purge") {
    const val = field === "auto_quarantine" ? props.autoQuarantine : props.autoPurge;
    if (!val) return;
    setError("");
    const isOn = val.value === true;
    if (isOn) {
      await props.onSave({ action: "set", setting: val.key, value: "false" }, val.key);
      return;
    }
    try {
      await editManagedSettings({ action: "set", setting: val.key, value: "true" }, true);
      setConfirmAuto(field);
      props.onReview(val.key, true);
    } catch (err) {
      setError(managedSettingsError(err));
    }
  }

  const anyCustomized = () =>
    (props.retain && props.retain.source.kind !== "default")
    || (props.autoQuarantine && props.autoQuarantine.source.kind !== "default")
    || (props.autoPurge && props.autoPurge.source.kind !== "default");

  return (
    <div class="managed-kind-table__row-wrap" classList={{ "managed-kind-table__row-wrap--dirty": retainDirty() }}>
      <div class="managed-kind-table__row">
        <div class="managed-kind-table__type">
          <div class="managed-control__label-row">
            <span class="managed-control__label">{label()}</span>
            <Show when={anyCustomized() && props.retain}>
              {r => <SourceBadge source={r().source} />}
            </Show>
            <details class="managed-id-details">
              <summary title="Show setting ids">id</summary>
              <div class="managed-id-details__body">
                <code>kind.{props.id}.retain_days</code>
                <Show when={!isCache()}>
                  <code>kind.{props.id}.auto_quarantine</code>
                  <code>kind.{props.id}.auto_purge</code>
                </Show>
              </div>
            </details>
          </div>
          <p class="managed-control__help">{example()}</p>
        </div>

        <div class="managed-kind-table__keep">
          <Show when={props.retain}>{r => (
            <form
              class="managed-kind-keep-form"
              onSubmit={event => {
                event.preventDefault();
                if (!props.busyFor(r().key) && !proposal() && !retainReadOnly() && retainDirty() && validated() === daysInput()) {
                  const edit = toRetainEdit(daysInput());
                  setProposal(edit);
                  props.onReview(r().key, true);
                }
              }}
            >
              <div class="managed-field-wrap">
                <input
                  id={`managed-setting-${r().key}`}
                  data-setting-id={r().key}
                  aria-label={`Keep ${label()} folders for (days)`}
                  type="text"
                  inputmode="numeric"
                  autocomplete="off"
                  placeholder="none"
                  class="shell-overlay__filter managed-input--days"
                  disabled={props.busyFor(r().key) || retainReadOnly() || !!proposal()}
                  aria-invalid={!!error()}
                  value={daysInput()}
                  onInput={event => setDaysInput(event.currentTarget.value)}
                />
                <span class="managed-field-unit">days</span>
              </div>
              <Show when={!retainDirty() && !retainReadOnly() && r().source.kind !== "default"}>
                <button
                  type="button"
                  class="shell-overlay__btn settings-reset-btn"
                  disabled={props.busyFor(r().key)}
                  aria-label={`Reset Days to keep this type (${label()}) to default`}
                  onClick={() => {
                    const edit: ManagedConfigEdit = { action: "reset", setting: r().key };
                    setProposal(edit);
                    props.onReview(r().key, true);
                  }}
                >Reset</button>
              </Show>
              <Show when={retainDirty() && !proposal()}>
                <button
                  type="button"
                  class="shell-overlay__btn settings-reset-btn"
                  disabled={props.busyFor(r().key)}
                  onClick={() => setDaysInput(retainText())}
                >Discard</button>
                <button
                  type="submit"
                  class="shell-overlay__btn shell-overlay__btn--primary"
                  data-testid={`managed-kind-preview-${props.id}`}
                  disabled={props.busyFor(r().key) || validated() !== daysInput()}
                >Preview</button>
              </Show>
            </form>
          )}</Show>
        </div>

        <div class="managed-kind-table__toggle">
          <Show
            when={!isCache()}
            fallback={
              <span class="managed-muted-tag" title="Cache folders are never automatically set aside.">
                Never
              </span>
            }
          >
            <Show when={props.autoQuarantine} fallback={<span class="managed-muted-tag">—</span>}>{val => (
              <button
                type="button"
                class="managed-switch"
                role="switch"
                aria-checked={autoQOn()}
                aria-label={`Set aside expired ${label()} folders automatically`}
                data-setting-id={val().key}
                data-testid={`managed-kind-auto-quarantine-${props.id}`}
                disabled={props.busyFor(val().key) || val().source.kind === "project" || !!confirmAuto()}
                onClick={() => void toggleKindAuto("auto_quarantine")}
              />
            )}</Show>
          </Show>
        </div>

        <div class="managed-kind-table__toggle">
          <Show
            when={!isCache()}
            fallback={
              <span class="managed-muted-tag" title="Cache folders are never automatically deleted.">
                Never
              </span>
            }
          >
            <Show when={props.autoPurge} fallback={<span class="managed-muted-tag">—</span>}>{val => (
              <button
                type="button"
                class="managed-switch"
                role="switch"
                aria-checked={autoPOn()}
                aria-label={`Delete set-aside ${label()} folders automatically`}
                data-setting-id={val().key}
                data-testid={`managed-kind-auto-purge-${props.id}`}
                disabled={props.busyFor(val().key) || val().source.kind === "project" || !!confirmAuto()}
                onClick={() => void toggleKindAuto("auto_purge")}
              />
            )}</Show>
          </Show>
        </div>
      </div>

      <Show when={error()}>
        <div class="managed-kind-table__extra">
          <p class="managed-control__error" role="alert">
            <Glyph name="warning" class="managed-control__error-icon" />
            <span>{error()}</span>
          </p>
        </div>
      </Show>

      <Show when={confirmAuto()}>{field => {
        const isPurge = field() === "auto_purge";
        const settingKey = `kind.${props.id}.${field()}`;
        return (
          <div class="managed-kind-table__extra">
            <section class="managed-confirm" data-testid={`managed-kind-confirm-${settingKey}`}>
              <div class="managed-confirm__head">
                <Glyph name="warning" class="managed-confirm__icon" />
                <div>
                  <h5 class="managed-confirm__title">
                    {isPurge
                      ? `Enable automatic permanent deletion for ${label()}?`
                      : `Enable automatic set-aside for ${label()}?`}
                  </h5>
                  <p class="managed-confirm__copy">
                    {isPurge
                      ? "During the daily check, Helm will permanently delete set-aside folders of this type once their location’s set-aside keep time ends. Deleted folders cannot be restored."
                      : "During the daily check, Helm will move expired folders of this type from closed sessions into set-aside. Open sessions stay untouched."}
                    {!props.scheduleInstalled ? " Takes effect once Check daily is turned on above." : ""}
                  </p>
                </div>
              </div>
              <div class="managed-settings__actions">
                <button
                  type="button"
                  class="shell-overlay__btn"
                  disabled={props.busyFor(settingKey)}
                  onClick={() => {
                    setConfirmAuto(undefined);
                    props.onReview(settingKey, false);
                  }}
                >Cancel</button>
                <button
                  type="button"
                  class="shell-overlay__btn"
                  classList={{
                    "shell-overlay__btn--danger": isPurge,
                    "shell-overlay__btn--primary": !isPurge,
                  }}
                  disabled={props.busyFor(settingKey)}
                  onClick={() => {
                    setConfirmAuto(undefined);
                    void props.onSave({ action: "set", setting: settingKey, value: "true" }, settingKey);
                  }}
                >Confirm</button>
              </div>
            </section>
          </div>
        );
      }}</Show>

      <Show when={proposal()} keyed>{edit => (
        <div class="managed-kind-table__extra">
          <ManagedRetentionReview
            edit={edit}
            busy={props.busyFor(retainKey())}
            onSave={() => void props.onSave(edit, retainKey())}
            onBack={() => {
              setProposal(undefined);
              props.onReview(retainKey(), false);
              queueMicrotask(() => document.getElementById(`managed-setting-${retainKey()}`)?.focus());
            }}
          />
        </div>
      )}</Show>
    </div>
  );
}

/* ---- Shared Metadata Helpers ---- */

function Source(props: { source: ManagedSettingValue["source"]; hideDefault?: boolean }) {
  const info = () => sourceSummary(props.source);
  return (
    <Show when={!props.hideDefault || props.source.kind !== "default"}>
      <span class="managed-settings__source" title={info().path}>
        <Show when={props.source.kind !== "default"} fallback={<>Default</>}>
          <span class="managed-settings__source-kind">{info().kind}</span>
          <span class="managed-settings__source-path">{info().path}</span>
        </Show>
      </span>
    </Show>
  );
}

function SourceBadge(props: { source: ManagedSettingValue["source"] }) {
  const info = () => sourceSummary(props.source);
  return (
    <Show when={props.source.kind !== "default"}>
      <span
        class="managed-pill"
        classList={{ "managed-pill--project": props.source.kind === "project" }}
        title={info().path}
      >
        {props.source.kind === "project" ? "Project (read-only)" : info().kind}
      </span>
    </Show>
  );
}

function SettingIdDisclosure(props: { settingId: string; allowedValues: string; defaultValue: string }) {
  return (
    <details class="managed-id-details">
      <summary title="Show setting id">id</summary>
      <div class="managed-id-details__body">
        <code>{props.settingId}</code>
        <span>{props.allowedValues}</span>
        <span>Default: {props.defaultValue}</span>
      </div>
    </details>
  );
}

/* ---- Standard Value Control ---- */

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
  const displayTitle = () =>
    UI_LABEL_OVERRIDES[props.description.id]
    ?? (props.value.key.startsWith("kind.") && context() ? context()! : props.description.label);
  const displayHelp = () =>
    UI_HELP_OVERRIDES[props.description.id]
    ?? (props.value.key.startsWith("kind.")
      ? props.snapshot.kinds?.find(k => `kind.${k.id}.retain_days` === props.value.key)?.example ?? props.description.description
      : props.description.description);
  const scopeBadge = () => {
    if (props.value.key.startsWith("local.")) return "This machine";
    if (props.value.key === "policy.never_touch") return "Shared";
    return undefined;
  };
  const fieldId = `managed-setting-${props.value.key}`;
  const source = () => props.value.source;
  const array = () => Array.isArray(value());
  const daysField = () => isDaysSetting(props.description.id);
  const bytesField = () => isBytesSetting(props.description.id);
  const isProfiles = props.value.key === "profiles";
  const readOnly = () => props.description.id === "root.id" || source().kind === "project" || isProfiles;

  const text = () => {
    if (bytesField()) return formatByteThreshold(value());
    if (Array.isArray(value())) return (value() as string[]).join("\n");
    return String(value() ?? "");
  };

  const [input, setInput] = createSignal(text());
  const [pickingFolder, setPickingFolder] = createSignal(false);
  const [validated, setValidated] = createSignal<string>();
  const [error, setError] = createSignal("");
  const [proposal, setProposal] = createSignal<ManagedConfigEdit>();
  const reviewRequired = () => isRetentionSetting(props.value.key);
  const dirty = () => input() !== text();
  const isPathField = () => props.description.id === "paths.<id>";
  const wideInput = () => array() || isPathField();

  let lastText = text();
  createEffect(() => {
    const next = text();
    if (next !== lastText) {
      lastText = next;
      setInput(next);
      setError("");
      setProposal(undefined);
    }
  });

  const toEdit = (next: string): ManagedConfigEdit => ({
    action: "set",
    setting: props.value.key,
    value: array()
      ? JSON.stringify(next.split("\n").filter(line => line.trim() !== ""))
      : next.trim() || (props.description.id === "kind.retain_days" ? "none" : "unset"),
  });

  const choices = (): Array<[string, string]> | undefined => {
    if (props.value.key === "sessions.auto_env") {
      return [["false", "Off"], ["true", "On"]];
    }
    if (props.description.id === "root.mode") {
      return [["observe", "Watch existing folders"], ["allocate", "Create folders here"]];
    }
    if (props.description.id === "root.<id>.layout") {
      return [["flat", "Flat folder"], ["by-kind", "Per-type subfolders"]];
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

  const placeholderText = () => {
    if (bytesField()) return "e.g. 10G, 500M";
    if (daysField()) {
      if (props.description.id === "kind.retain_days") return "none";
      if (props.description.id === "root.<id>.quarantine_days") return "off";
      return "default";
    }
    return undefined;
  };

  const controlProps = {
    id: fieldId,
    "data-setting-id": props.value.key,
    "aria-describedby": `${fieldId}-help`,
    get "aria-invalid"() { return !!error(); },
    get disabled() { return props.busy || !!proposal(); },
    class: daysField()
      ? "shell-overlay__filter managed-input--days"
      : bytesField()
        ? "shell-overlay__filter managed-input--size"
        : "shell-overlay__filter managed-input",
  };

  async function browseLocationFolder() {
    if (pickingFolder() || props.busy || !!proposal()) return;
    setPickingFolder(true);
    try {
      const picked = await pickFolder("Choose managed location folder");
      if (picked) {
        setInput(displayPath(picked));
      }
    } catch (failure) {
      setError(managedSettingsError(failure));
    } finally {
      setPickingFolder(false);
    }
  }

  let control: () => JSX.Element = () => (
    <div class="managed-field-wrap">
      <input
        {...controlProps}
        type="text"
        inputmode={daysField() ? "numeric" : undefined}
        placeholder={placeholderText()}
        spellcheck={isPathField() ? false : undefined}
        autocomplete="off"
        value={input()}
        onInput={event => setInput(event.currentTarget.value)}
      />
      <Show when={daysField()}>
        <span class="managed-field-unit">days</span>
      </Show>
      <Show when={isPathField()}>
        <button
          type="button"
          class="shell-overlay__btn managed-btn-with-icon"
          data-testid={`managed-path-browse-${props.value.key}`}
          disabled={props.busy || !!proposal() || pickingFolder()}
          onClick={() => void browseLocationFolder()}
        >
          <Glyph name="dirOpen" class="managed-btn-icon" />
          {pickingFolder() ? "Opening…" : "Browse…"}
        </button>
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

  const showFooter = () =>
    (!proposal() && !readOnly() && dirty())
    || (source().kind !== "default")
    || (canShowReset() && source().kind !== "default");

  return (
    <form
      class="managed-settings__control"
      classList={{
        "managed-settings__control--compact": !!props.compact,
        "managed-settings__control--wide": wideInput(),
        "managed-settings__control--dirty": dirty(),
      }}
      onSubmit={event => {
        event.preventDefault();
        if (!props.busy && !proposal() && !readOnly() && dirty() && validated() === input()) {
          reviewOrSave(toEdit(input()));
        }
      }}
    >
      <div class="managed-control__main" classList={{ "managed-control__main--stacked": !!props.compact }}>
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
              <span class="managed-pill managed-pill--project">Project (read-only)</span>
            </Show>
            <SettingIdDisclosure
              settingId={props.value.key}
              allowedValues={props.description.allowedValues}
              defaultValue={props.description.default}
            />
          </div>
          <p id={`${fieldId}-help`} class="managed-control__help">{displayHelp()}</p>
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

      <Show when={error()}>
        <p class="managed-control__error" role="alert">
          <Glyph name="warning" class="managed-control__error-icon" />
          <span>{error()}</span>
        </p>
      </Show>

      <Show when={showFooter()}>
        <div class="managed-control__foot">
          <div class="managed-control__meta">
            <Source source={source()} hideDefault />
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
                {reviewRequired() ? "Preview" : "Save"}
              </button>
            </Show>
            <Show when={canShowReset() && source().kind !== "default"}>
              <button
                type="button"
                class="shell-overlay__btn settings-reset-btn"
                disabled={props.busy}
                aria-label={`Reset ${label()} to default`}
                onClick={() => reviewOrSave({ action: "reset", setting: props.value.key })}
              >Reset to default</button>
            </Show>
          </div>
        </div>
      </Show>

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

/* ---- Automatic Cleanup Pill-Switch Control ---- */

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
  const label = () => (isPurge() ? autoPurgeLabel(props.quarantineDays) : (UI_LABEL_OVERRIDES[props.description.id] ?? props.description.label));
  const helpText = () => {
    if (isPurge() && props.quarantineDays === undefined && !enabled()) {
      return "Set 'Keep set-aside for' above first so Helm knows how long to wait before permanent deletion.";
    }
    return UI_HELP_OVERRIDES[props.description.id] ?? props.description.description;
  };
  const readOnly = () => props.value.source.kind === "project";
  const lockedBySchedule = () => !props.scheduleInstalled && !enabled();
  const [confirming, setConfirming] = createSignal(false);
  const [error, setError] = createSignal("");
  const fieldId = `managed-setting-${props.value.key}`;

  const consequenceText = () => {
    if (isPurge()) {
      const period = props.quarantineDays !== undefined ? ` after ${props.quarantineDays} days` : "";
      return `During the daily check, Helm will permanently delete set-aside folders in ${props.rootId}${period}. Deleted folders cannot be restored.`;
    }
    return `During the daily check, Helm will move expired folders from closed sessions in ${props.rootId} into set-aside. Open sessions stay untouched.`;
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

  return (
    <section
      class="managed-settings__control managed-auto-row"
      classList={{ "managed-auto-row--locked": lockedBySchedule() }}
    >
      <div class="managed-control__main">
        <div class="managed-control__copy">
          <div class="managed-control__label-row">
            <span class="managed-control__label">{label()}</span>
            <SourceBadge source={props.value.source} />
            <SettingIdDisclosure
              settingId={props.value.key}
              allowedValues={props.description.allowedValues}
              defaultValue={props.description.default}
            />
          </div>
          <p id={`${fieldId}-help`} class="managed-control__help">{helpText()}</p>
        </div>

        <div class="managed-switch-cluster">
          <Show when={!readOnly() && props.value.source.kind !== "default"}>
            <button
              type="button"
              class="shell-overlay__btn settings-reset-btn"
              disabled={props.busy || confirming()}
              aria-label={`Reset ${label()} to default`}
              onClick={() => void props.onSave({ action: "reset", setting: props.value.key })}
            >Reset</button>
          </Show>
          <button
            type="button"
            class="managed-switch"
            role="switch"
            id={fieldId}
            aria-checked={enabled()}
            aria-label={label()}
            aria-describedby={`${fieldId}-help`}
            data-setting-id={props.value.key}
            data-testid={`managed-auto-toggle-${props.value.key}`}
            disabled={props.busy || readOnly() || confirming() || lockedBySchedule()}
            onClick={() => void requestToggle()}
          />
        </div>
      </div>

      <Show when={error()}>
        <p class="managed-control__error" role="alert">
          <Glyph name="warning" class="managed-control__error-icon" />
          <span>{error()}</span>
        </p>
      </Show>

      <Show when={confirming()}>
        <section class="managed-confirm" data-testid={`managed-auto-confirm-${props.value.key}`}>
          <div class="managed-confirm__head">
            <Glyph name="warning" class="managed-confirm__icon" />
            <div>
              <h5 class="managed-confirm__title">Enable {label()} for {props.rootId}?</h5>
              <p class="managed-confirm__copy">{consequenceText()}</p>
            </div>
          </div>
          <div class="managed-settings__actions">
            <button
              type="button"
              class="shell-overlay__btn"
              disabled={props.busy}
              data-testid={`managed-auto-cancel-${props.value.key}`}
              onClick={() => {
                setConfirming(false);
                props.onReview(false);
                queueMicrotask(() => document.getElementById(fieldId)?.focus());
              }}
            >Cancel</button>
            <button
              type="button"
              class="shell-overlay__btn"
              classList={{
                "shell-overlay__btn--danger": isPurge(),
                "shell-overlay__btn--primary": !isPurge(),
              }}
              disabled={props.busy}
              data-testid={`managed-auto-accept-${props.value.key}`}
              onClick={() => {
                setConfirming(false);
                void props.onSave({ action: "set", setting: props.value.key, value: "true" });
              }}
            >Confirm</button>
          </div>
        </section>
      </Show>
    </section>
  );
}
