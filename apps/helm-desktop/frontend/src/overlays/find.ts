/**
 * Pure find-panel controller — form state, bounded Query::Find polling
 * (~250 ms while open until complete), window paging, honest Failed-root
 * footer state. No DOM; overlay chrome is FindOverlay.tsx (task 4.2).
 * Jump / feed / dismiss helpers live here so close wiring stays
 * unit-testable without rendering Solid (same split as viewer.ts).
 */
import type {
  Command,
  EnumerationPhase,
  FindResult,
  Query,
  QueryResult,
  Row,
} from "../generated/api";

/**
 * Page size for every `Query::Find` request.
 *
 * Matches the CLI `query find` / `ls` default (length 50) so desktop and
 * headless stay on the same memory discipline — never the whole hit list.
 */
export const FIND_WINDOW_LEN = 50;

/** Poll interval while the panel is open and the find session is incomplete. */
export const FIND_POLL_MS = 250;

export type FindQueryFn = (q: Query) => Promise<QueryResult>;
export type FindDispatchFn = (command: Command) => Promise<QueryResult | null>;
/** Shell `execute(id)` — used by the dismiss-with-cancel path (`find.cancel`). */
export type FindExecuteFn = (id: string) => Promise<unknown>;

export interface FindFormState {
  name: string;
  content: string;
  root: string;
}

export interface FindSnapshot {
  form: FindFormState;
  rows: Row[];
  total: number;
  phase: EnumerationPhase | null;
  complete: boolean;
  findCursor: number | null;
  offset: number;
  loading: boolean;
  error: string | null;
  /** True when enumeration_phase is Failed (honest failure, not "0 hits"). */
  failed: boolean;
  open: boolean;
  polling: boolean;
}

export interface FindController {
  snapshot: () => FindSnapshot;
  setForm: (partial: Partial<FindFormState>) => void;
  prefillRoot: (root: string) => void;
  setOpen: (open: boolean) => void;
  /** Dispatch `find.start` from the form, fetch the first window, then poll. */
  start: () => Promise<void>;
  /** Re-query / resume polling for a live session without re-dispatching start. */
  resume: () => Promise<void>;
  page: (offset: number) => Promise<void>;
  stopPolling: () => void;
  /** Dispatch `find.cancel` and stop polling. */
  cancel: () => Promise<void>;
  /** Dispatch `find.jump` for an absolute hit index (window offset + row). */
  jump: (absoluteIndex: number) => Promise<void>;
  /** Dispatch `find.feed_to_listbox`. */
  feedToListbox: () => Promise<void>;
}

/** Empty form with an optional root prefill (Alt+F7 active-pane path). */
export function defaultFindForm(root = ""): FindFormState {
  return { name: "", content: "", root };
}

/**
 * Honest progress footer copy — Failed never collapses to "0 hits".
 * Pure so vitest can pin the wording without a DOM.
 */
export function findFooterLabel(
  snap: Pick<
    FindSnapshot,
    "failed" | "error" | "complete" | "phase" | "total" | "loading" | "polling"
  >,
): string {
  if (snap.failed) {
    return snap.error != null && snap.error !== ""
      ? `Failed: ${snap.error}`
      : "Failed";
  }
  if (snap.error != null && snap.error !== "") {
    return snap.error;
  }
  if (snap.loading && snap.phase == null) {
    return "Starting…";
  }
  const hits = `${snap.total} hit${snap.total === 1 ? "" : "s"}`;
  if (snap.complete) {
    return `Complete · ${hits}`;
  }
  if (snap.phase === "Slow") {
    return `Slow · ${hits}`;
  }
  if (snap.phase === "Streaming" || snap.polling) {
    return `Searching… · ${hits}`;
  }
  if (snap.phase != null) {
    return `${snap.phase} · ${hits}`;
  }
  return hits;
}

function emptySnapshot(form: FindFormState = defaultFindForm()): FindSnapshot {
  return {
    form: { ...form },
    rows: [],
    total: 0,
    phase: null,
    complete: false,
    findCursor: null,
    offset: 0,
    loading: false,
    error: null,
    failed: false,
    open: false,
    polling: false,
  };
}

function errorMessage(err: unknown): string {
  if (err instanceof Error) return err.message;
  return String(err);
}

function applyFindResult(
  find: FindResult,
  offset: number,
  form: FindFormState,
  open: boolean,
): FindSnapshot {
  const { window } = find;
  const failed = window.enumeration_phase === "Failed";
  const error =
    failed && window.listing_error != null ? window.listing_error.reason : null;
  return {
    form: { ...form },
    rows: window.rows,
    total: window.total,
    phase: window.enumeration_phase,
    complete: window.complete,
    findCursor: find.find_cursor,
    offset,
    loading: false,
    error,
    failed,
    open,
    polling: false,
  };
}

function startArgs(form: FindFormState): Record<string, string> {
  const args: Record<string, string> = { name: form.name };
  if (form.content !== "") {
    args.content = form.content;
  }
  if (form.root !== "") {
    args.root = form.root;
  }
  return args;
}

/**
 * Stateful find panel machine over injected query/dispatch (no live Tauri).
 * Interval APIs are injectable so vitest can drive the poll loop with fakes.
 */
export function createFindController(deps: {
  query: FindQueryFn;
  dispatch: FindDispatchFn;
  pollMs?: number;
  setInterval?: typeof setInterval;
  clearInterval?: typeof clearInterval;
}): FindController {
  const pollMs = deps.pollMs ?? FIND_POLL_MS;
  const schedule = deps.setInterval ?? setInterval;
  const unschedule = deps.clearInterval ?? clearInterval;

  let state = emptySnapshot();
  let timer: ReturnType<typeof setInterval> | null = null;
  let fetchGeneration = 0;

  function stopPolling(): void {
    if (timer != null) {
      unschedule(timer);
      timer = null;
    }
    if (state.polling) {
      state = { ...state, polling: false };
    }
  }

  function beginPolling(): void {
    stopPolling();
    if (!state.open || state.complete) {
      return;
    }
    state = { ...state, polling: true };
    timer = schedule(() => {
      void fetchWindow(state.offset, { fromPoll: true });
    }, pollMs);
  }

  async function fetchWindow(
    offset: number,
    opts: { fromPoll?: boolean } = {},
  ): Promise<void> {
    const gen = ++fetchGeneration;
    if (!opts.fromPoll) {
      state = {
        ...state,
        loading: true,
        error: null,
        failed: false,
        offset,
      };
    } else {
      state = { ...state, offset };
    }

    try {
      const result = await deps.query({
        Find: { offset, len: FIND_WINDOW_LEN },
      });
      if (gen !== fetchGeneration) return;
      if (!("Find" in result)) {
        throw new Error(`expected a Find result, got ${Object.keys(result)[0]}`);
      }
      const next = applyFindResult(result.Find, offset, state.form, state.open);
      state = next;
      if (state.complete || !state.open) {
        stopPolling();
      } else if (timer == null) {
        beginPolling();
      } else {
        state = { ...state, polling: true };
      }
    } catch (err) {
      if (gen !== fetchGeneration) return;
      stopPolling();
      state = {
        ...emptySnapshot(state.form),
        open: state.open,
        offset,
        loading: false,
        error: errorMessage(err),
        failed: false,
        polling: false,
      };
    }
  }

  async function start(): Promise<void> {
    stopPolling();
    state = {
      ...state,
      open: true,
      loading: true,
      error: null,
      failed: false,
      complete: false,
      phase: null,
      rows: [],
      total: 0,
      findCursor: null,
      offset: 0,
    };
    await deps.dispatch({
      Execute: { id: "find.start", args: startArgs(state.form) },
    });
    await fetchWindow(0);
  }

  async function resume(): Promise<void> {
    state = { ...state, open: true };
    await fetchWindow(state.offset);
  }

  async function page(offset: number): Promise<void> {
    await fetchWindow(offset);
  }

  async function cancel(): Promise<void> {
    stopPolling();
    await deps.dispatch({
      Execute: { id: "find.cancel", args: {} },
    });
  }

  async function jump(absoluteIndex: number): Promise<void> {
    stopPolling();
    await deps.dispatch({
      Execute: { id: "find.jump", args: { index: absoluteIndex } },
    });
  }

  async function feedToListbox(): Promise<void> {
    stopPolling();
    await deps.dispatch({
      Execute: { id: "find.feed_to_listbox", args: {} },
    });
  }

  function setOpen(open: boolean): void {
    state = { ...state, open };
    if (!open) {
      stopPolling();
    }
  }

  return {
    snapshot: () => ({
      ...state,
      form: { ...state.form },
      rows: [...state.rows],
    }),
    setForm: (partial) => {
      state = { ...state, form: { ...state.form, ...partial } };
    },
    prefillRoot: (root) => {
      state = { ...state, form: { ...state.form, root } };
    },
    setOpen,
    start,
    resume,
    page,
    stopPolling,
    cancel,
    jump,
    feedToListbox,
  };
}

/**
 * Esc path: cancel a running find (best-effort), clear the shell open signal,
 * return focus to the active pane rows. Close-without-cancel (reopen/resume)
 * skips this and only clears the open signal + stops polling.
 */
export async function dismissFind(deps: {
  execute: FindExecuteFn;
  clearOpen: () => void;
  focusPane: () => void;
  /** When true (Esc), dispatch `find.cancel`. Close button may pass false. */
  cancel: boolean;
}): Promise<void> {
  if (deps.cancel) {
    try {
      await deps.execute("find.cancel");
    } catch {
      // UI is still dismissed; core may already have no session.
    }
  }
  deps.clearOpen();
  deps.focusPane();
}
