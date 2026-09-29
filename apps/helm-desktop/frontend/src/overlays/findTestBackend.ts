/**
 * Test support for the Find dialog's jsdom and controller tests: one fake
 * core find session that answers every find query the frontend can make —
 * the legacy `Query::Find` window, `Query::FindStatus`, the refined
 * `Query::FindResults` page and `Query::FindExtensionGroups` — from the same
 * fixture hits, and records every dispatched command.
 *
 * Before `find.start` is dispatched (and unless `live` is set) every session
 * query is refused with core's typed `NoFindSession`, exactly as a fresh
 * workspace answers the dialog's mount probe.
 *
 * Not imported by any production module.
 */
import type {
  ApiError,
  Command,
  EnumerationPhase,
  FindCoverage,
  FindExtensionGroup,
  FindOutcome,
  FindQueryInfo,
  FindQueryRoot,
  FindResultHit,
  FindSkippedEntry,
  FindStatus,
  Query,
  QueryResult,
  Row,
} from "../generated/api";

export interface FakeHit {
  path: string;
  size?: number;
  mtime?: number | null;
  is_dir?: boolean;
}

export interface FindBackendOptions {
  hits: FakeHit[];
  /** Folders the session searched (what core resolved at `find.start`). */
  roots?: string[];
  complete?: boolean;
  /** Session id core reports (`FindStatus.session`, `FindResultsPage.session`). */
  session?: number;
  groups?: FindExtensionGroup[];
  /** A session already exists before the dialog dispatches `find.start`. */
  live?: boolean;
  /** Initial result cursor (hit id), as core would report it. */
  cursor?: number | null;
  /**
   * The submitted roots exactly as core reports them (`FindQueryInfo.roots`)
   * — use for remote identities; overrides `roots`.
   */
  rootInfo?: FindQueryRoot[];
  /** `SelectionSummary.selected_count` of the active tab. */
  selectedCount?: number;
  /**
   * Refuse a `find.start` (throw the returned error, e.g. core's typed
   * `InvalidFindCriteria`) instead of starting; null lets it through.
   */
  refuse?: (args: Record<string, unknown>) => unknown;
  /** How the walk ends (default: `exhausted`, or `running` when not complete). */
  outcome?: FindOutcome;
  /** Coverage core reports (default: complete for an exhausted walk). */
  coverage?: FindCoverage;
  /** The search's failure (with `outcome: "failed"`). */
  failure?: ApiError | null;
  /** Entries `Query::FindSkipped` pages through. */
  skipped?: FindSkippedEntry[];
}

function leaf(path: string): string {
  const cut = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return cut < 0 ? path : path.slice(cut + 1);
}

export function findBackend(options: FindBackendOptions) {
  const commands: Command[] = [];
  const queries: Query[] = [];
  let started = options.live === true;
  let cursor: number | null = options.cursor ?? null;
  let lastArgs: Record<string, unknown> = {};
  const session = options.session ?? 7;
  const rootInfo: FindQueryRoot[] =
    options.rootInfo ??
    (options.roots ?? ["/search"]).map((path) => ({ path: { text: path, truncated: false } }));
  const roots = rootInfo.map((root) => root.path.text);
  let outcome: FindOutcome =
    options.outcome ?? ((options.complete ?? true) ? "exhausted" : "running");
  /** A refresh failure every session query answers with, while set. */
  let failing: unknown = null;

  const resultHits: FindResultHit[] = options.hits.map((hit, index) => ({
    hit: index,
    name: leaf(hit.path),
    path: hit.path,
    size: hit.size ?? 1,
    mtime: hit.mtime ?? null,
    is_dir: hit.is_dir ?? false,
    is_hidden: false,
    is_symlink: false,
  }));
  const rows: Row[] = resultHits.map((hit) => ({
    name: hit.path,
    size: hit.size,
    mtime: hit.mtime ?? null,
    is_dir: hit.is_dir,
    is_hidden: false,
    is_symlink: false,
    selected: false,
  }));

  const text = (value: unknown) => ({ text: typeof value === "string" ? value : "", truncated: false });
  const strings = (value: unknown): string[] => (Array.isArray(value) ? (value as string[]) : []);
  const bool = (value: unknown, fallback: boolean) => (typeof value === "boolean" ? value : fallback);
  const num = (value: unknown) => (typeof value === "number" ? value : null);

  /** The criteria as core records them from the last `find.start`. */
  function queryInfo(): FindQueryInfo {
    const a = lastArgs;
    const matchCase = a.match_case === true;
    const regex = a.regex === true || a.name_mode === "regex";
    const content = typeof a.content === "string" && a.content !== "" ? a.content : null;
    return {
      name: text(a.name),
      root: { text: roots[0] ?? "", truncated: false },
      roots: rootInfo,
      scope: (a.scope as FindQueryInfo["scope"]) ?? (a.root != null ? "custom" : "current_pane"),
      match_case: bool(a.name_match_case, matchCase),
      name_match_case: bool(a.name_match_case, matchCase),
      regex,
      name_mode: regex ? "regex" : ((a.name_mode as FindQueryInfo["name_mode"]) ?? "text"),
      name_target: (a.name_target as FindQueryInfo["name_target"]) ?? "name",
      content: content == null ? null : text(content),
      content_mode: (a.content_mode as FindQueryInfo["content_mode"]) ?? "contains",
      content_match_case: bool(a.content_match_case, matchCase),
      content_whole_word: bool(a.content_whole_word, a.whole_words === true),
      whole_words: bool(a.content_whole_word, a.whole_words === true),
      target: (a.target as FindQueryInfo["target"]) ?? "all",
      size_min: num(a.size_min),
      size_max: num(a.size_max),
      max_depth: num(a.max_depth),
      modified_within_days: num(a.modified_within_days),
      modified:
        (a.modified as FindQueryInfo["modified"]) ??
        (typeof a.modified_within_days === "number"
          ? { kind: "within", amount: a.modified_within_days, unit: "days" }
          : null),
      hidden: (a.hidden as FindQueryInfo["hidden"]) ?? "include",
      exclude_files: strings(a.exclude_files),
      exclude_folders: strings(a.exclude_folders),
      extension_groups: strings(a.extension_groups),
    };
  }

  function coverage(): FindCoverage {
    if (options.coverage != null) return options.coverage;
    return {
      complete: outcome === "exhausted",
      roots: rootInfo.map(() => ({ state: outcome === "exhausted" ? "complete" : "searching" })),
    };
  }

  const noSession = { kind: "NoFindSession" };

  async function query(q: Query): Promise<QueryResult> {
    queries.push(q);
    if (q === "FindExtensionGroups") {
      return { FindExtensionGroups: { schema_version: 1, groups: options.groups ?? [] } };
    }
    if (typeof q !== "object") throw new Error(`unexpected query ${JSON.stringify(q)}`);
    if ("SelectionSummary" in q) {
      return {
        SelectionSummary: {
          selected_count: options.selectedCount ?? 0,
          hidden_selected_count: 0,
          known_bytes: 0,
          revision: 1,
          unknown_size_count: 0,
        },
      };
    }
    if (!started) throw noSession;
    if (failing != null) throw failing;
    const complete = outcome !== "running";
    const phase: EnumerationPhase =
      outcome === "failed" ? "Failed" : complete ? "Complete" : "Streaming";
    const failure = outcome === "failed" ? (options.failure ?? null) : null;
    if ("Find" in q) {
      const { offset, len } = q.Find;
      return {
        Find: {
          find_cursor: cursor ?? 0,
          scanned: rows.length * 3,
          current_dir: complete ? null : roots[0] ?? null,
          outcome,
          query: queryInfo(),
          window: {
            rows: rows.slice(offset, offset + len),
            total: rows.length,
            complete,
            enumeration_phase: phase,
            generation: 1,
            listing_error: failure,
            cursor_index: null,
            source_id: session,
          },
        },
      };
    }
    if ("FindStatus" in q) {
      return {
        FindStatus: {
          session,
          complete,
          enumeration_phase: phase,
          generation: 1,
          outcome,
          query: queryInfo(),
          coverage: coverage(),
          scanned: rows.length * 3,
          current_dir: complete ? null : roots[0] ?? null,
          failure,
          total: rows.length,
        },
      };
    }
    if ("FindSkipped" in q) {
      const all = options.skipped ?? [];
      const offset = q.FindSkipped.offset ?? 0;
      return {
        FindSkipped: {
          session,
          offset,
          entries: all.slice(offset, offset + q.FindSkipped.len),
          retained: all.length,
          total: all.length,
          more_not_retained: false,
        },
      };
    }
    if ("FindResults" in q) {
      const offset = q.FindResults.offset ?? 0;
      const len = q.FindResults.len ?? 50;
      if (q.FindResults.session != null && q.FindResults.session !== session) {
        throw { kind: { StaleFindSession: { expected: q.FindResults.session, actual: session } } };
      }
      const position = cursor == null ? null : cursor;
      return {
        FindResults: {
          session,
          view_generation: 1,
          collected: resultHits.length,
          filtered: resultHits.length,
          complete,
          outcome,
          filter: "",
          sort: "discovery",
          descending: false,
          offset,
          hits: resultHits.slice(offset, offset + len),
          cursor: position == null ? null : { hit: position, position },
        },
      };
    }
    throw new Error(`unexpected query ${JSON.stringify(q)}`);
  }

  async function dispatch(command: Command): Promise<QueryResult | null> {
    commands.push(command);
    const call = (command as { Execute?: { id: string; args?: Record<string, unknown> } }).Execute;
    if (call?.id === "find.start") {
      const refusal = options.refuse?.(call.args ?? {});
      if (refusal != null) throw refusal;
      started = true;
      lastArgs = call.args ?? {};
      cursor = null;
    }
    if (call?.id === "find.stop" && outcome === "running") {
      outcome = "stopped";
    }
    if (call?.id === "find.set_cursor" && typeof call.args?.hit === "number") {
      cursor = call.args.hit;
    }
    return null;
  }

  /** Ids of every `Execute` command dispatched so far, in order. */
  function executed(): string[] {
    return commands.flatMap((command) => {
      const call = (command as { Execute?: { id: string } }).Execute;
      return call == null ? [] : [call.id];
    });
  }

  /** Every `find.start` args object dispatched so far, in order. */
  function starts(): Record<string, unknown>[] {
    return commands.flatMap((command) => {
      const call = (command as { Execute?: { id: string; args?: Record<string, unknown> } }).Execute;
      return call?.id === "find.start" ? [call.args ?? {}] : [];
    });
  }

  return {
    query,
    dispatch,
    commands,
    queries,
    executed,
    starts,
    session,
    hits: resultHits,
    /** Make every session query fail with `error` (null restores answers). */
    setFailing: (error: unknown) => {
      failing = error;
    },
    /** Settle a running walk the way it would on its own. */
    settleAs: (next: FindOutcome) => {
      outcome = next;
    },
  };
}

// ------------------------------------------------ stepped session states ---

/**
 * One observed state of a find session, as core would answer it at one poll:
 * the `FindStatus` and the hits its `FindResults` pages are cut from. Hit ids
 * are `firstHit + index` (discovery order), so a fixture can hold a later
 * page on its own (`firstHit: 50`).
 */
export interface SessionState {
  status: FindStatus;
  hits: FindResultHit[];
  /** Core's result cursor (hit id), if one is set. */
  cursor: number | null;
}

export function sessionState(
  options: {
    paths?: string[];
    firstHit?: number;
    total?: number;
    complete?: boolean;
    phase?: EnumerationPhase;
    failure?: ApiError | null;
    cursor?: number | null;
    scanned?: number;
    current_dir?: string | null;
    session?: number;
    /** Overrides the outcome derived from phase/complete. */
    outcome?: FindOutcome;
    coverage?: FindCoverage;
  } = {},
): SessionState {
  const paths = options.paths ?? [];
  const first = options.firstHit ?? 0;
  const phase = options.phase ?? "Streaming";
  const complete = options.complete ?? false;
  const failed = phase === "Failed";
  return {
    status: {
      session: options.session ?? 1,
      complete,
      enumeration_phase: phase,
      generation: 1,
      outcome: options.outcome ?? (failed ? "failed" : complete ? "exhausted" : "running"),
      ...(options.coverage != null ? { coverage: options.coverage } : {}),
      scanned: options.scanned ?? 0,
      current_dir: options.current_dir ?? null,
      failure: options.failure ?? null,
      total: options.total ?? first + paths.length,
    },
    hits: paths.map((path, index) => ({
      hit: first + index,
      name: leaf(path),
      path,
      size: 1,
      mtime: null,
      is_dir: false,
      is_hidden: false,
      is_symlink: false,
    })),
    cursor: options.cursor ?? null,
  };
}

/** Answer one `FindStatus` / `FindResults` query from a session state. */
export function answerFrom(state: SessionState, q: Query): QueryResult {
  if (typeof q === "object" && "FindStatus" in q) return { FindStatus: state.status };
  if (typeof q === "object" && "FindResults" in q) {
    const offset = q.FindResults.offset ?? 0;
    const len = q.FindResults.len ?? 50;
    const hits = state.hits.filter((hit) => hit.hit >= offset && hit.hit < offset + len);
    const cursor = state.cursor;
    return {
      FindResults: {
        session: state.status.session,
        view_generation: 1,
        collected: state.status.total,
        filtered: state.status.total,
        complete: state.status.complete,
        outcome: state.status.outcome,
        filter: "",
        sort: "discovery",
        descending: false,
        offset,
        hits,
        cursor: cursor == null ? null : { hit: cursor, position: cursor },
      },
    };
  }
  throw new Error(`unexpected query ${JSON.stringify(q)}`);
}

/**
 * A query function stepping through `states`: each fetch (one `FindStatus`
 * and then its `FindResults` page) sees the next state; the last one repeats.
 * `queries` records everything asked, `fetches()` counts status reads.
 */
export function steppedSession(states: SessionState[]) {
  const queries: Query[] = [];
  let fetch = -1;
  const query = async (q: Query): Promise<QueryResult> => {
    queries.push(q);
    if (typeof q === "object" && "FindStatus" in q) fetch += 1;
    const state = states[Math.max(0, Math.min(fetch, states.length - 1))]!;
    return answerFrom(state, q);
  };
  const fetches = () =>
    queries.filter((q) => typeof q === "object" && "FindStatus" in q).length;
  return { query, queries, fetches };
}
