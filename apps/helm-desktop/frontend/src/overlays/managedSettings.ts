import { query } from "../api";
import { dispatch } from "../coreCommandGateway";
import type {
  ManagedConfigEdit,
  ManagedScheduleState,
  ManagedSettingValue,
  ManagedSettingsSnapshot,
} from "../generated/api";
import type { SettingsSearchEntry } from "./settingsSearch";

export const ADD_MANAGED_LOCATION = "managed.add-location";
export const SCHEDULE_DAILY_SETTING = "schedule.daily";

export function isAutomaticCleanupSetting(key: string): boolean {
  return /^root\.[^.]+\.(auto_quarantine|auto_purge)$/.test(key);
}

export function isRetentionSetting(key: string): boolean {
  return key === "policy.max_retain_days" || /^root\.[^.]+\.(retain_days|kind)$/.test(key)
    || /^kind\.[^.]+\.retain_days$/.test(key);
}

export async function loadManagedSettings(): Promise<{ snapshot?: ManagedSettingsSnapshot; error?: string }> {
  try {
    const reply = await query("ManagedSettings");
    if (!("ManagedSettings" in reply)) throw new Error("Helm did not return the managed settings.");
    return { snapshot: reply.ManagedSettings };
  } catch (error) {
    return { error: managedSettingsError(error) };
  }
}

export async function editManagedSettings(edit: ManagedConfigEdit, dryRun: boolean): Promise<void> {
  const reply = await dispatch({ EditManagedSettings: { edit, dry_run: dryRun } });
  if (!reply || !("ManagedSettingsChange" in reply) || reply.ManagedSettingsChange.dryRun !== dryRun) {
    throw new Error("Helm did not confirm the settings change. Reload the settings to check the saved value.");
  }
}

export async function setManagedSchedule(enabled: boolean): Promise<ManagedScheduleState> {
  const reply = await dispatch({ SetManagedSchedule: { enabled } });
  if (!reply || !("ManagedSchedule" in reply)) {
    throw new Error("Helm did not confirm the daily check change. Reload the settings to check its status.");
  }
  return reply.ManagedSchedule;
}

export function managedSettingsError(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export function locationName(path: string): string {
  return (path.split(/[\\/]/).filter(Boolean).at(-1) ?? "Location")
    .replace(/[^a-zA-Z0-9_-]+/g, "-").slice(0, 64);
}

export function managedValueContext(value: ManagedSettingValue, snapshot: ManagedSettingsSnapshot): string | undefined {
  const [scope, id] = value.key.split(".");
  if (scope === "kind") return snapshot.kinds?.find(kind => kind.id === id)?.label ?? id;
  if (scope === "local") return "This machine";
  if (scope === "root" || scope === "paths") return id;
  return undefined;
}

const TOOL_LABELS: Record<string, string> = {
  cargo: "Cargo",
  go: "Go",
  gradle: "Gradle",
  jest: "Jest",
  npm: "npm",
  pip: "pip",
  playwright: "Playwright",
  pnpm: "pnpm",
  sccache: "sccache",
  uv: "uv",
  vitest: "Vitest",
};

export function toolLabel(id: string): string {
  return TOOL_LABELS[id] ?? id;
}

export function toolSettingId(id: string): string {
  return `profiles.${id}`;
}

export function managedSettingsSearch(snapshot?: ManagedSettingsSnapshot): SettingsSearchEntry[] {
  const entries: SettingsSearchEntry[] = [{
    id: ADD_MANAGED_LOCATION, section: "managed", label: "Add a managed location",
    description: "Choose a folder, a type, and how long to keep folders there.",
    keywords: [ADD_MANAGED_LOCATION, "folder", "setup", "location"],
  }];
  if (!snapshot) return entries;
  const descriptions = new Map(snapshot.descriptions.map(item => [item.id, item]));
  const scheduleDesc = descriptions.get(SCHEDULE_DAILY_SETTING);
  if (scheduleDesc) {
    entries.push({
      id: SCHEDULE_DAILY_SETTING,
      section: "managed",
      label: scheduleDesc.label,
      description: scheduleDesc.description,
      keywords: [SCHEDULE_DAILY_SETTING, ...scheduleDesc.synonyms],
    });
  }
  for (const value of snapshot.values) {
    const description = descriptions.get(value.descriptionId);
    if (!description) continue;
    const context = managedValueContext(value, snapshot);
    entries.push({
      id: value.key, section: "managed", label: context ? `${description.label} (${context})` : description.label,
      description: description.description, keywords: [value.key, description.id, ...description.synonyms],
    });
    if (value.descriptionId === "root.id" && value.source.kind !== "project") {
      const id = String(value.value);
      entries.push({ id: `managed.stop.${id}`, section: "managed", label: `Stop managing ${id}`,
        description: "Removes this location from the managed report and leaves its folders in place.",
        keywords: [`managed.stop.${id}`, "stop", "remove", "location"] });
    }
  }
  for (const tool of snapshot.tools) {
    entries.push({ id: toolSettingId(tool.id), section: "managed", label: toolLabel(tool.id),
      description: tool.description, keywords: [toolSettingId(tool.id), "tools", "enable", "profile"] });
  }
  return entries;
}
