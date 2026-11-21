/**
 * Pure multi-rename dialog controller — rule state → preview dispatch →
 * `Query::MultiRenamePreview` re-query, global undo gating, Jobs progress.
 * No DOM; overlay chrome is MultiRenameOverlay.tsx (task 5.2).
 */
import type {
  Command,
  JobInfo,
  MultiRenamePreviewResult,
  MultiRenamePreviewRow,
  MultiRenamePreviewStatus,
  Query,
  QueryResult,
  UndoInfo,
} from "../generated/api";

export type MultiRenameCase = "none" | "upper" | "lower" | "title";

export interface MultiRenameRulesState {
  /** Rename mask (`[N]` name, `[E]` extension, `[C]` counter); empty keeps the name. */
  mask: string;
  search: string;
  replace: string;
  /** Search is a regular expression; Replace may use `$1`. */
  regex: boolean;
  counter_start: number;
  counter_step: number;
  counter_width: number;
  case: MultiRenameCase;
}

export interface MultiRenameSnapshot {
  rules: MultiRenameRulesState;
  rows: MultiRenamePreviewRow[];
  applyJobId: number | null;
  applyJobCompleted: boolean;
  jobs: JobInfo[];
  loading: boolean;
  error: string | null;
  open: boolean;
}

export type MultiRenameQueryFn = (q: Query) => Promise<QueryResult>;
export type MultiRenameDispatchFn = (command: Command) => Promise<QueryResult | null>;

export interface MultiRenameController {
  snapshot: () => MultiRenameSnapshot;
  setRules: (partial: Partial<MultiRenameRulesState>) => void;
  setOpen: (open: boolean) => void;
  /** Dispatch preview with current rules, then re-query MultiRenamePreview. */
  preview: () => Promise<void>;
  /** Re-query MultiRenamePreview (+ Jobs) without re-dispatching preview. */
  refresh: () => Promise<void>;
  apply: () => Promise<void>;
  undo: () => Promise<void>;
  /** Current workspace-global undo status from the shared queue store. */
  undoInfo: () => UndoInfo | undefined;
  /** Re-query Jobs only (progress strip / footer). */
  refreshJobs: () => Promise<void>;
}

/** Defaults match core `MultiRenameArgs::default`. */
export function defaultMultiRenameRules(): MultiRenameRulesState {
  return {
    mask: "",
    search: "",
    replace: "",
    regex: false,
    counter_start: 1,
    counter_step: 1,
    counter_width: 1,
    case: "none",
  };
}

/** Rename-mask tokens the dialog offers as insert pills (core expands them). */
export const MULTI_RENAME_MASK_TOKENS = [
  { token: "[N]", label: "Name" },
  { token: "[E]", label: "Extension" },
  { token: "[C]", label: "Counter" },
] as const;

/**
 * Insert `token` into `value` over the selection `[start, end)` (the caret
 * when equal); answers the new value and the caret after the token.
 */
export function insertMaskToken(
  value: string,
  token: string,
  start: number | null,
  end: number | null,
): { value: string; caret: number } {
  const from = Math.min(Math.max(start ?? value.length, 0), value.length);
  const to = Math.min(Math.max(end ?? from, from), value.length);
  return { value: value.slice(0, from) + token + value.slice(to), caret: from + token.length };
}

/** True when Apply is a courtesy-allowed action (core still enforces). */
export function canApply(rows: readonly MultiRenamePreviewRow[]): boolean {
  if (rows.length === 0) return false;
  return !rows.some(
    (r) => r.status === "collision" || r.status === "invalid",
  );
}

/** Honest disabled copy for Apply; null when enabled. */
export function applyDisabledReason(
  rows: readonly MultiRenamePreviewRow[],
): string | null {
  if (rows.length === 0) {
    return "No preview rows — adjust the rules or selection";
  }
  if (rows.some((r) => r.status === "collision")) {
    return "Apply unavailable — preview has collisions";
  }
  if (rows.some((r) => r.status === "invalid")) {
    return "Apply unavailable — preview has invalid destinations";
  }
  return null;
}

export function canUndo(
  undo: UndoInfo | undefined,
  applyJobId: number | null,
  applyJobCompleted: boolean,
): boolean {
  return (
    applyJobCompleted &&
    applyJobId != null &&
    undo?.state === "Ready" &&
    undo.source_job_id === applyJobId
  );
}

/** Honest disabled copy for Undo; null when enabled. */
export function undoDisabledReason(
  undo: UndoInfo | undefined,
  applyJobId: number | null,
  applyJobCompleted: boolean,
): string | null {
  if (applyJobId == null) {
    return "Apply a rename first";
  }
  if (!applyJobCompleted) {
    return "Undo available when the apply job completes";
  }
  if (undo == null) {
    return "Checking global undo availability…";
  }
  if (undo.source_job_id != null && undo.source_job_id !== applyJobId) {
    return "A newer file action replaced this multi-rename undo";
  }
  if (undo.state === "Ready" && undo.source_job_id === applyJobId) {
    return null;
  }
  if (undo.disabled_reason) {
    return undo.disabled_reason;
  }
  if (undo.state === "Busy") {
    return "Undo available when current file work finishes";
  }
  if (undo.state === "Unavailable") {
    return "This multi-rename cannot be undone safely";
  }
  return "This multi-rename undo has already been used";
}

/** Token-backed status class for a preview row (distinct per status). */
export function rowStatusClass(status: MultiRenamePreviewStatus): string {
  return `multi-rename-row multi-rename-row--${status}`;
}

/**
 * Footer label for the latest multi-rename job among `jobs`, or null when
 * none. Copy/other verbs must not masquerade as multi-rename progress.
 */
export function multiRenameJobLabel(jobs: readonly JobInfo[]): string | null {
  const mine = [...jobs].reverse().find((j) => j.verb === "multi-rename");
  if (mine == null) return null;
  const { items_done, items_total } = mine.progress;
  const progress =
    items_total > 0 ? ` · ${items_done}/${items_total} items` : "";
  return `multi-rename · ${mine.state}${progress}`;
}

function rulesArgs(rules: MultiRenameRulesState): Record<string, unknown> {
  return {
    mask: rules.mask,
    search: rules.search,
    replace: rules.replace,
    regex: rules.regex,
    counter_start: rules.counter_start,
    counter_step: rules.counter_step,
    counter_width: rules.counter_width,
    case: rules.case,
  };
}

function emptySnapshot(
  rules: MultiRenameRulesState = defaultMultiRenameRules(),
): MultiRenameSnapshot {
  return {
    rules: { ...rules },
    rows: [],
    applyJobId: null,
    applyJobCompleted: false,
    jobs: [],
    loading: false,
    error: null,
    open: false,
  };
}

function errorMessage(err: unknown): string {
  if (err instanceof Error) return err.message;
  return String(err);
}

function applyPreviewResult(
  preview: MultiRenamePreviewResult,
  rules: MultiRenameRulesState,
  open: boolean,
  jobs: JobInfo[],
): MultiRenameSnapshot {
  return {
    rules: { ...rules },
    rows: [...preview.rows],
    applyJobId: preview.apply_job_id ?? null,
    applyJobCompleted: preview.apply_job_completed,
    jobs: [...jobs],
    loading: false,
    error: null,
    open,
  };
}

/**
 * Stateful multi-rename machine over injected query/dispatch (no live Tauri).
 */
export function createMultiRenameController(deps: {
  query: MultiRenameQueryFn;
  dispatch: MultiRenameDispatchFn;
  undo: () => UndoInfo | undefined;
  refreshUndo: () => Promise<UndoInfo>;
}): MultiRenameController {
  let state = emptySnapshot();
  let fetchGeneration = 0;

  async function fetchPreview(opts: { loading: boolean }): Promise<void> {
    const gen = ++fetchGeneration;
    if (opts.loading) {
      state = { ...state, loading: true, error: null };
    }
    try {
      const result = await deps.query("MultiRenamePreview");
      if (gen !== fetchGeneration) return;
      if (!("MultiRenamePreview" in result)) {
        throw new Error(
          `expected a MultiRenamePreview result, got ${Object.keys(result)[0]}`,
        );
      }
      state = applyPreviewResult(
        result.MultiRenamePreview,
        state.rules,
        state.open,
        state.jobs,
      );
    } catch (err) {
      if (gen !== fetchGeneration) return;
      state = {
        ...emptySnapshot(state.rules),
        open: state.open,
        jobs: state.jobs,
        loading: false,
        error: errorMessage(err),
      };
    }
  }

  async function refreshJobs(): Promise<void> {
    try {
      const result = await deps.query("Jobs");
      if (!("Jobs" in result)) {
        throw new Error(`expected a Jobs result, got ${Object.keys(result)[0]}`);
      }
      state = { ...state, jobs: [...result.Jobs] };
    } catch (err) {
      state = { ...state, error: errorMessage(err) };
    }
  }

  async function preview(): Promise<void> {
    state = { ...state, open: true, loading: true, error: null };
    const gen = ++fetchGeneration;
    try {
      await deps.dispatch({
        Execute: {
          id: "file.multi_rename.preview",
          args: rulesArgs(state.rules),
        },
      });
    } catch (err) {
      // Core refuses rules it cannot preview (an invalid regex): say why
      // inline and drop the stale rows so Apply cannot run on old rules.
      if (gen !== fetchGeneration) return;
      state = {
        ...emptySnapshot(state.rules),
        open: state.open,
        jobs: state.jobs,
        error: errorMessage(err),
      };
      return;
    }
    await fetchPreview({ loading: false });
  }

  async function refresh(): Promise<void> {
    state = { ...state, open: true, loading: true, error: null };
    await fetchPreview({ loading: false });
    await Promise.all([refreshJobs(), deps.refreshUndo()]);
  }

  async function apply(): Promise<void> {
    if (!canApply(state.rows)) {
      throw new Error(
        applyDisabledReason(state.rows) ?? "Apply unavailable",
      );
    }
    state = { ...state, loading: true, error: null };
    await deps.dispatch({
      Execute: {
        id: "file.multi_rename.apply",
        args: rulesArgs(state.rules),
      },
    });
    await fetchPreview({ loading: false });
    await Promise.all([refreshJobs(), deps.refreshUndo()]);
  }

  async function undo(): Promise<void> {
    const undo = deps.undo();
    if (!canUndo(undo, state.applyJobId, state.applyJobCompleted)) {
      throw new Error(
        undoDisabledReason(undo, state.applyJobId, state.applyJobCompleted) ??
          "Undo unavailable",
      );
    }
    state = { ...state, loading: true, error: null };
    // No `args` key: the command takes NoArgs (a unit struct), and serde
    // refuses `{}` ("invalid type: map, expected unit struct NoArgs") — with
    // args present the Undo button dispatched an error on every click.
    await deps.dispatch({
      Execute: { id: "file.undo" },
    });
    await fetchPreview({ loading: false });
    await Promise.all([refreshJobs(), deps.refreshUndo()]);
  }

  return {
    snapshot: () => ({
      ...state,
      rules: { ...state.rules },
      rows: [...state.rows],
      jobs: [...state.jobs],
    }),
    setRules: (partial) => {
      state = { ...state, rules: { ...state.rules, ...partial } };
    },
    setOpen: (open) => {
      state = { ...state, open };
    },
    preview,
    refresh,
    apply,
    undo,
    undoInfo: deps.undo,
    refreshJobs,
  };
}

/** Esc / Close — clear the open signal and restore pane focus. */
export async function dismissMultiRename(deps: {
  clearOpen: () => void;
  focusPane: () => void;
}): Promise<void> {
  deps.clearOpen();
  deps.focusPane();
}
