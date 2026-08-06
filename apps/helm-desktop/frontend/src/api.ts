/**
 * The frontend's whole view of the core: two calls.
 *
 * Everything the UI can ask of Helm goes through `dispatch` or `query`, typed
 * against {@link ../generated/api}, which is generated from `helm-api`'s own
 * schema snapshot. There is deliberately no third function — a convenience
 * wrapper that "just" sorts or filters locally would be product behaviour
 * living above the API, and the first thing lost when the shell is swapped.
 */
import { invoke } from "@tauri-apps/api/core";
import type { ApiError, Command, Query, QueryResult } from "./generated/api";

/**
 * A core refusal, as it arrives from the bridge.
 *
 * Carries `target`, `reason` and `action` — the last being what the user can
 * do next. A UI that shows only `reason` is throwing away the half of the
 * error that helps.
 */
export class CoreError extends Error {
  readonly api: ApiError;

  constructor(api: ApiError) {
    super(api.action ? `${api.reason} — ${api.action}` : api.reason);
    this.name = "CoreError";
    this.api = api;
  }
}

/** Tauri rejects with the serialised `ApiError`; give it a real type. */
function asCoreError(err: unknown): CoreError {
  if (typeof err === "object" && err !== null && "reason" in err) {
    return new CoreError(err as ApiError);
  }
  // A failure that is not an ApiError is a bridge or transport fault, not a
  // core refusal — surfaced as such rather than dressed up as one.
  return new CoreError({
    kind: "Vfs",
    reason: `unexpected failure from the shell bridge: ${String(err)}`,
    target: null,
    action: null,
  } as ApiError);
}

/**
 * Send one command to core.
 *
 * Answers `null` for every command but `SubmitJob`, which names the job it
 * queued (`QueryResult::JobQueued`) — a command that produces a value is
 * deliberate there: a caller that could not learn the id would have to guess
 * which of the queue's jobs was its own.
 */
export async function dispatch(command: Command): Promise<QueryResult | null> {
  try {
    return await invoke<QueryResult | null>("dispatch_command", { command });
  } catch (err) {
    throw asCoreError(err);
  }
}

/** Ask core one question. */
export async function query(q: Query): Promise<QueryResult> {
  try {
    return await invoke<QueryResult>("run_query", { query: q });
  } catch (err) {
    throw asCoreError(err);
  }
}

/**
 * Shell queue attach status — not a helm-api query.
 *
 * Queue-location policy lives in the desktop shell. When prepare/attach fails,
 * `queueError` is the actionable message the statusbar must show.
 */
export interface QueueStatus {
  queueDir: string | null;
  queueError: string | null;
  writesAvailable: boolean;
}

export async function queueStatus(): Promise<QueueStatus> {
  return invoke<QueueStatus>("queue_status");
}

/**
 * Shell config-load diagnostics — not a helm-api query either.
 *
 * The reason (if any) each of the shell's four configuration stores failed to
 * load. These are shell facts — which file *this process* resolved and why it
 * failed — so they ride the shell's own bridge surface rather than the core
 * API (`bridge.rs`'s `ConfigDiagnostics`, a sibling of {@link QueueStatus}).
 * Without a reader here a malformed `settings.toml` is completely silent: the
 * window opens on working defaults and never says why.
 */
export interface ConfigDiagnostics {
  queueError: string | null;
  settingsError: string | null;
  sessionError: string | null;
  keymapError: string | null;
}

export async function configDiagnostics(): Promise<ConfigDiagnostics> {
  return invoke<ConfigDiagnostics>("config_diagnostics");
}

/**
 * Run a registered command by id — the shape the 33 §7.1 bindings use.
 *
 * `Command::Execute` is how core exposes its registry; the frontend never
 * needs to know what a command *does*, only its id, which is what keeps the
 * keymap a data file rather than a switch statement.
 */
export function execute(id: string, args?: Record<string, unknown>): Promise<QueryResult | null> {
  return dispatch({ Execute: { id, ...(args ? { args } : {}) } });
}
