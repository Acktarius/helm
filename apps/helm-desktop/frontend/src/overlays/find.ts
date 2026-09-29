/**
 * Pure find-panel controller — form state, bounded Query::Find polling
 * (~250 ms while open until complete), window paging, honest Failed-root
 * footer state. No DOM; overlay chrome is FindOverlay.tsx (task 4.2).
 * Jump / feed / dismiss helpers live here so close wiring stays
 * unit-testable without rendering Solid (same split as viewer.ts).
 *
 * The form covers the full power-search surface (`find.start` args): name
 * patterns, content, root, match-case / regex / whole-words flags, entry
 * target, size bounds with K/M/G suffixes, modified-within window, and a
 * max walk depth. {@link buildFindStartArgs} marshals only non-default
 * fields onto the wire and refuses malformed size/depth input before any
 * dispatch leaves the shell.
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

/** Entry kinds the walk may hit — the `find.start` `target` arg. */
export type FindTarget = "all" | "files" | "dirs";

/** `find.start` `modified_within_days` choices; `""` means "any time". */
export type FindModifiedChoice = "" | "1" | "7" | "30" | "365";

/**
 * Form fields. Size bounds and max depth stay raw strings until
 * {@link buildFindStartArgs} parses them, so what the user typed is what
 * stays on screen (and what an inline error can quote) — the same
 * draft-vs-stored split the settings text control documents.
 */
export interface FindFormState {
  name: string;
  content: string;
  root: string;
  matchCase: boolean;
  regex: boolean;
  wholeWords: boolean;
  target: FindTarget;
  /** Raw size lower bound — plain bytes or a `K`/`M`/`G` suffix ("500K"). */
  sizeMin: string;
  /** Raw size upper bound — same grammar as {@link FindFormState.sizeMin}. */
  sizeMax: string;
  modified: FindModifiedChoice;
  /** Raw max walk depth; empty means unlimited. */
  maxDepth: string;
}

export interface FindSnapshot {
  form: FindFormState;
  /** Whether the Advanced (size / modified / depth) section is expanded. */
  advancedOpen: boolean;
  rows: Row[];
  total: number;
  /** Entries the walk has visited so far — progress, not hits. */
  scanned: number;
  /** Directory the walk is currently listing; null once the walk settles. */
  currentDir: string | null;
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
  /**
   * Be told after every state change — including each background poll
   * application. The overlay renders from `snapshot()` behind a manual
   * tick; without this the 250 ms poll loop updated state invisibly, so a
   * long search froze at its first window (no scanned progress, and the
   * Start/Stop button kept saying Stop after completion until any click
   * happened to repaint). Returns the unsubscribe.
   */
  subscribe: (listener: () => void) => () => void;
  setForm: (partial: Partial<FindFormState>) => void;
  prefillRoot: (root: string) => void;
  setAdvancedOpen: (open: boolean) => void;
  setOpen: (open: boolean) => void;
  /** Dispatch `find.start` from the form, fetch the first window, then poll. */
  start: () => Promise<void>;
  /** Dispatch `find.stop` — halt the walk, keep results queryable. */
  stop: () => Promise<void>;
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
  return {
    name: "",
    content: "",
    root,
    matchCase: false,
    regex: false,
    wholeWords: false,
    target: "all",
    sizeMin: "",
    sizeMax: "",
    modified: "",
    maxDepth: "",
  };
}

/**
 * Parse one size-bound input into bytes.
 *
 * Returns `null` for an empty/blank field (no bound), the byte count for a
 * valid bound, and `undefined` for malformed input — three outcomes, so
 * "absent" and "invalid" never collapse into each other. Grammar: an
 * integer, optional whitespace, and an optional case-insensitive `K`/`M`/`G`
 * suffix (a trailing `B` — "10MB" — is tolerated); binary multiples, so
 * `500K` is 512000 bytes.
 */
export function parseSizeInput(raw: string): number | null | undefined {
  const text = raw.trim();
  if (text === "") return null;
  const match = /^(\d+)\s*([KMGT]?)B?$/i.exec(text);
  if (!match) return undefined;
  const suffix = (match[2] ?? "").toUpperCase();
  const multiplier =
    suffix === "K"
      ? 1024
      : suffix === "M"
        ? 1024 ** 2
        : suffix === "G"
          ? 1024 ** 3
          : suffix === "T"
            ? 1024 ** 4
            : 1;
  return Number(match[1]) * multiplier;
}

/**
 * Marshal the form into `find.start` args, omitting every default so the
 * wire only carries what the user actually narrowed (no `match_case:false`).
 *
 * Malformed size/depth input short-circuits to an error string the caller
 * surfaces inline — no dispatch leaves the shell with half-parsed criteria.
 */
export function buildFindStartArgs(
  form: FindFormState,
): { args: Record<string, unknown> } | { error: string } {
  const args: Record<string, unknown> = { name: form.name };
  if (form.content !== "") {
    args.content = form.content;
  }
  if (form.root !== "") {
    args.root = form.root;
  }
  if (form.matchCase) {
    args.match_case = true;
  }
  if (form.regex) {
    args.regex = true;
  }
  if (form.wholeWords) {
    args.whole_words = true;
  }
  if (form.target !== "all") {
    args.target = form.target;
  }
  const sizeMin = parseSizeInput(form.sizeMin);
  if (sizeMin === undefined) {
    return { error: `Invalid minimum size: ${form.sizeMin}` };
  }
  if (sizeMin !== null) {
    args.size_min = sizeMin;
  }
  const sizeMax = parseSizeInput(form.sizeMax);
  if (sizeMax === undefined) {
    return { error: `Invalid maximum size: ${form.sizeMax}` };
  }
  if (sizeMax !== null) {
    args.size_max = sizeMax;
  }
  if (form.modified !== "") {
    args.modified_within_days = Number(form.modified);
  }
  const depthText = form.maxDepth.trim();
  if (depthText !== "") {
    const depth = Number(depthText);
    if (!Number.isInteger(depth) || depth < 0) {
      return { error: `Invalid max depth: ${form.maxDepth}` };
    }
    args.max_depth = depth;
  }
  return { args };
}

/**
 * Honest progress footer copy — Failed never collapses to "0 hits", and a
 * session that has reported progress always names the scanned count
 * alongside the hit count. While the walk is still running it also names the
 * directory currently being listed (`current_dir` from `Query::Find`; null
 * once settled). Pure so vitest can pin the wording without a DOM.
 */
export function findFooterLabel(
  snap: Pick<
    FindSnapshot,
    | "failed"
    | "error"
    | "complete"
    | "phase"
    | "total"
    | "scanned"
    | "currentDir"
    | "loading"
    | "polling"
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
  // Nothing has run yet (fresh panel, no session): an honest idle label,
  // not a "0 hits" that reads like a finished search's result.
  if (
    snap.phase == null
    && !snap.complete
    && !snap.polling
    && !snap.loading
    && snap.total === 0
    && snap.scanned === 0
  ) {
    return "Ready";
  }
  const hits = `${snap.total} hit${snap.total === 1 ? "" : "s"}`;
  const scanned = ` · ${snap.scanned} scanned`;
  const dir =
    !snap.complete && snap.currentDir != null && snap.currentDir !== ""
      ? ` · ${snap.currentDir}`
      : "";
  if (snap.complete) {
    return `Complete · ${hits}${scanned}`;
  }
  if (snap.phase === "Slow") {
    return `Slow · ${hits}${scanned}${dir}`;
  }
  if (snap.phase === "Streaming" || snap.polling) {
    return `Searching… ${hits}${scanned}${dir}`;
  }
  if (snap.phase != null) {
    return `${snap.phase} · ${hits}${scanned}${dir}`;
  }
  return hits;
}

/** Split a hit's full path into leaf name and parent path. */
function splitHitPath(path: string): { name: string; parent: string } {
  const cut = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  if (cut < 0) return { name: path, parent: "" };
  return { name: path.slice(cut + 1), parent: path.slice(0, cut) };
}

/**
 * A hit's parent path shown relative to the search root — `/tmp/root/sub`
 * under root `/tmp/root` renders as `sub`, a hit directly under the root as
 * `.` (the root itself). Falls back to the absolute parent when the hit is
 * not under the root (e.g. the root field was edited after the search) or no
 * root was given. Root match tolerates a trailing separator either way.
 */
export function relativeHitParent(path: string, root: string): string {
  const { parent } = splitHitPath(path);
  if (root === "") return parent;
  const rootNorm = root.replace(/[/\\]+$/, "") || root;
  if (parent === rootNorm) return ".";
  // A root of "/" (or "\\") is its own separator prefix.
  const prefixes =
    rootNorm === "/" || rootNorm === "\\"
      ? [rootNorm]
      : [`${rootNorm}/`, `${rootNorm}\\`];
  for (const prefix of prefixes) {
    if (parent.startsWith(prefix)) return parent.slice(prefix.length);
  }
  return parent;
}

/**
 * Locate the literal run a plain substring name pattern matches in a hit's
 * leaf name, for `<mark>` highlighting. Returns null when there is nothing
 * honest to highlight: glob (`*`/`?`) or regex patterns have no single
 * literal run, and a pattern that does not occur in the name must not light
 * up an arbitrary span. Multi-patterns (`a; b`) highlight the first part
 * that occurs. Case-insensitive unless Match case is on.
 */
export function splitNameMatch(
  name: string,
  form: Pick<FindFormState, "name" | "matchCase" | "regex">,
): { pre: string; match: string; post: string } | null {
  if (form.regex) return null;
  const parts = form.name
    .split(";")
    .map((part) => part.trim())
    .filter((part) => part !== "");
  if (parts.some((part) => part.includes("*") || part.includes("?"))) {
    return null;
  }
  const haystack = form.matchCase ? name : name.toLowerCase();
  for (const part of parts) {
    const needle = form.matchCase ? part : part.toLowerCase();
    const index = haystack.indexOf(needle);
    if (index >= 0) {
      return {
        pre: name.slice(0, index),
        match: name.slice(index, index + part.length),
        post: name.slice(index + part.length),
      };
    }
  }
  return null;
}

function emptySnapshot(
  form: FindFormState = defaultFindForm(),
  advancedOpen = false,
): FindSnapshot {
  return {
    form: { ...form },
    advancedOpen,
    rows: [],
    total: 0,
    scanned: 0,
    currentDir: null,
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
  if (typeof err === "object" && err !== null && "reason" in err) {
    return String((err as { reason: unknown }).reason);
  }
  return String(err);
}

/**
 * Core's typed "no find session is active" refusal (fresh panel, no walk).
 * The bridge wraps rejections into CoreError with the ApiError under `.api`,
 * so both the raw and the wrapped shapes are recognized.
 */
function isNoFindSession(err: unknown): boolean {
  if (typeof err !== "object" || err === null) return false;
  if ((err as { kind?: unknown }).kind === "NoFindSession") return true;
  const api = (err as { api?: { kind?: unknown } | null }).api;
  return api != null && api.kind === "NoFindSession";
}

function applyFindResult(
  find: FindResult,
  offset: number,
  form: FindFormState,
  advancedOpen: boolean,
  open: boolean,
): FindSnapshot {
  const { window } = find;
  const failed = window.enumeration_phase === "Failed";
  const error =
    failed && window.listing_error != null ? window.listing_error.reason : null;
  return {
    form: { ...form },
    advancedOpen,
    rows: window.rows,
    total: window.total,
    scanned: find.scanned,
    currentDir: find.current_dir ?? null,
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
  const listeners = new Set<() => void>();

  /** Every state replacement goes through here so subscribers see it. */
  function commit(next: FindSnapshot): void {
    state = next;
    for (const listener of listeners) listener();
  }

  function stopPolling(): void {
    if (timer != null) {
      unschedule(timer);
      timer = null;
    }
    if (state.polling) {
      commit({ ...state, polling: false });
    }
  }

  function beginPolling(): void {
    // Tear down only the timer here — routing through stopPolling() would
    // commit a transient polling:false. Subscribers now repaint on every
    // commit, and that one-frame dip unmounted the overlay's progress bar,
    // restarting its animation from the left edge on every poll landing
    // (the bar crept a fifth of the way and snapped back, 4x a second).
    if (timer != null) {
      unschedule(timer);
      timer = null;
    }
    if (!state.open || state.complete) {
      if (state.polling) {
        commit({ ...state, polling: false });
      }
      return;
    }
    if (!state.polling) {
      commit({ ...state, polling: true });
    }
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
      commit({
        ...state,
        loading: true,
        error: null,
        failed: false,
        offset,
      });
    } else {
      commit({ ...state, offset });
    }

    try {
      const result = await deps.query({
        Find: { offset, len: FIND_WINDOW_LEN },
      });
      if (gen !== fetchGeneration) return;
      if (!("Find" in result)) {
        throw new Error(`expected a Find result, got ${Object.keys(result)[0]}`);
      }
      const next = applyFindResult(
        result.Find,
        offset,
        state.form,
        state.advancedOpen,
        state.open,
      );
      // Decide continuation BEFORE committing: applyFindResult's snapshot
      // carries polling:false, and landing it as-is then correcting in a
      // second commit made every poll flash a not-searching frame.
      const willPoll = !next.complete && next.open;
      commit({ ...next, polling: willPoll });
      if (!willPoll) {
        stopPolling();
      } else if (timer == null) {
        beginPolling();
      }
    } catch (err) {
      if (gen !== fetchGeneration) return;
      stopPolling();
      // A fresh panel has no session yet — the chord opens the form without
      // dispatching find.start, so the resume probe's NoFindSession refusal
      // is the expected blank slate, not an error to show.
      if (isNoFindSession(err)) {
        commit({
          ...emptySnapshot(state.form, state.advancedOpen),
          open: state.open,
        });
        return;
      }
      commit({
        ...emptySnapshot(state.form, state.advancedOpen),
        open: state.open,
        offset,
        loading: false,
        error: errorMessage(err),
        failed: false,
        polling: false,
      });
    }
  }

  async function start(): Promise<void> {
    stopPolling();
    const built = buildFindStartArgs(state.form);
    if ("error" in built) {
      // Malformed size/depth input: refuse before anything is dispatched.
      commit({ ...state, loading: false, error: built.error, failed: false });
      return;
    }
    commit({
      ...state,
      open: true,
      loading: true,
      error: null,
      failed: false,
      complete: false,
      phase: null,
      rows: [],
      total: 0,
      scanned: 0,
      currentDir: null,
      findCursor: null,
      offset: 0,
    });
    try {
      await deps.dispatch({
        Execute: { id: "find.start", args: built.args },
      });
    } catch (err) {
      // Core rejects bad criteria here (e.g. an invalid regex comes back as
      // InvalidFindCriteria naming the `name` field) — surface it through the
      // same error path as a failed query instead of letting the rejection
      // escape.
      commit({
        ...state,
        loading: false,
        error: errorMessage(err),
        failed: false,
      });
      return;
    }
    await fetchWindow(0);
  }

  async function stop(): Promise<void> {
    // Polling continues: the walk halts but results stay queryable, and the
    // next poll picks up the final scanned/hit counts and complete flag.
    // NoArgs commands must omit `args` — `{}` is a map and fails the
    // command-registry's unit-struct validation (same as find.cancel/feed).
    await deps.dispatch({
      Execute: { id: "find.stop" },
    });
  }

  async function resume(): Promise<void> {
    commit({ ...state, open: true });
    await fetchWindow(state.offset);
  }

  async function page(offset: number): Promise<void> {
    await fetchWindow(offset);
  }

  async function cancel(): Promise<void> {
    stopPolling();
    await deps.dispatch({
      Execute: { id: "find.cancel" },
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
      Execute: { id: "find.feed_to_listbox" },
    });
  }

  function setOpen(open: boolean): void {
    commit({ ...state, open });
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
    subscribe: (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    setForm: (partial) => {
      commit({ ...state, form: { ...state.form, ...partial } });
    },
    prefillRoot: (root) => {
      commit({ ...state, form: { ...state.form, root } });
    },
    setAdvancedOpen: (open) => {
      commit({ ...state, advancedOpen: open });
    },
    setOpen,
    start,
    stop,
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
