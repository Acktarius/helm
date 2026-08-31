/**
 * Config-load diagnostics, made visible (task 6.3).
 *
 * The shell reports queue, settings, session, connections, keymap, hotlist, and discovery
 * startup failures on its own bridge surface (`bridge.rs`'s
 * `ConfigDiagnostics`). Nothing
 * read it, so a malformed `settings.toml` or `keymap.toml` still opened a
 * window full of working defaults with no explanation anywhere.
 *
 * # Where they surface, and why not only in the Config UI
 *
 * The General section is the obvious home, and it is one of the two — but a
 * reason that appears only once someone opens a settings screen they had no
 * reason to open is nearly as silent as no reason at all. The user whose
 * keymap file is malformed does not know to go looking; what they notice is
 * that a chord does nothing.
 *
 * So these follow the precedent the shell already set for the *one* config
 * failure that was reachable — the queue error, which `main.tsx` reads at
 * mount and renders in the statusbar as `Queue: <reason>`. The same treatment
 * for the other startup facts (`Settings:`, `Session:`, `Connections:`,
 * `Keymap:`, `Hotlist:`, `Discovery:`) puts the reason in front of the user at
 * startup, and the General section then lists all seven
 * in one place for someone who *is* looking.
 *
 * `statusbarConfigProblems` exists for exactly one reason: `queue_error` is
 * the same string `QueueStatus` already carries (both read
 * `ShellState::queue_error`), and rendering it twice in the same statusbar
 * would be a duplicate line, not extra information. The queue stays reachable
 * through its existing line and through the Config UI's full list.
 *
 * Nothing here composes or interprets a reason: the text shown is the shell's
 * own message, verbatim, which is what makes it name the file and the
 * problem. A generic "config failed" would be strictly worse than the
 * silence it replaces.
 */
import { configDiagnostics, type ConfigDiagnostics } from "../api";

/** Shell-owned startup diagnostics, in the order they are reported. */
export const CONFIG_STORE_IDS = [
  "queue",
  "settings",
  "session",
  "connections",
  "keymap",
  "hotlist",
  "discovery",
] as const;

export type ConfigStoreId = (typeof CONFIG_STORE_IDS)[number];

/** One store that failed to load, with the shell's own reason. */
export interface ConfigProblem {
  id: ConfigStoreId;
  /** What to call this store in the UI. */
  label: string;
  /** The shell's reason, verbatim — never composed here. */
  reason: string;
}

/** Label per store. `Record<ConfigStoreId, …>` so a store added to
 *  `ConfigDiagnostics` cannot reach the UI unnamed. */
const LABELS: Record<ConfigStoreId, string> = {
  queue: "Queue",
  settings: "Settings",
  session: "Session",
  connections: "Connections",
  keymap: "Keymap",
  hotlist: "Hotlist",
  discovery: "Discovery",
};

/** Reader per store — the other half of the same exhaustive record, so the
 *  compiler pairs each label with the field it describes. */
const READERS: Record<ConfigStoreId, (d: ConfigDiagnostics) => string | null> = {
  queue: (d) => d.queueError,
  settings: (d) => d.settingsError,
  session: (d) => d.sessionError,
  connections: (d) => d.connectionsError,
  keymap: (d) => d.keymapError,
  hotlist: (d) => d.hotlistError,
  discovery: (d) => d.discoveryError,
};

/**
 * Every store that failed, in {@link CONFIG_STORE_IDS} order.
 *
 * Empty on a healthy start (and before the diagnostics have been read at
 * all), so a caller can render nothing rather than an empty "Errors:" box.
 */
export function configProblems(diagnostics: ConfigDiagnostics | null): ConfigProblem[] {
  if (diagnostics === null) return [];
  const problems: ConfigProblem[] = [];
  for (const id of CONFIG_STORE_IDS) {
    const reason = READERS[id](diagnostics);
    if (reason === null || reason === "") continue;
    problems.push({ id, label: LABELS[id], reason });
  }
  return problems;
}

/**
 * The subset the statusbar shows — everything but the queue, which already
 * has its own statusbar line fed by `QueueStatus` (see this file's header).
 */
export function statusbarConfigProblems(
  diagnostics: ConfigDiagnostics | null,
): ConfigProblem[] {
  return configProblems(diagnostics).filter((problem) => problem.id !== "queue");
}

/** Read the shell's diagnostics — `main.tsx` (statusbar) and
 *  `GeneralSection.tsx` (full list) are the runtime callers. */
export function loadConfigDiagnostics(): Promise<ConfigDiagnostics> {
  return configDiagnostics();
}

export type { ConfigDiagnostics };
