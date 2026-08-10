/**
 * Pure quick-view controller — first-window Query::QuickView load, display
 * model mapping, loading/error/disabled state. No DOM; inactive-pane chrome
 * is QuickViewPane.tsx. Workspace chords stay live (no suppress registration).
 *
 * Task 3.2 also exports shell helpers (`inactiveSide`, `paneShowsQuickView`,
 * `applyQuickViewShellCommand`) so `main.tsx` can flip enablement and bump
 * revision without embedding that logic in JSX.
 */
import type {
  ApiErrorKind,
  DetectedEncoding,
  PaneSide,
  Query,
  QueryResult,
  ResolvedViewerMode,
  ViewHexRow,
  ViewImageInfo,
  ViewResult,
  ViewTextLine,
} from "../generated/api";
import { CoreError } from "../api";

/**
 * Page size for every `Query::QuickView` request.
 *
 * Matches the CLI `query quick-view` window length (50) — first window only;
 * quick-view never pages in this slice.
 */
export const QUICKVIEW_WINDOW_LEN = 50;

/** Local shell state for Ctrl+Q — not core; flipped after `view.quick_toggle`. */
export interface QuickViewShellState {
  enabled: boolean;
  /** Bumped after cursor/selection/path commands so `<QuickView>` re-queries. */
  revision: number;
}

/** Opposite pane — quick-view renders here while enabled. */
export function inactiveSide(active: PaneSide): PaneSide {
  return active === "left" ? "right" : "left";
}

/** True when this pane should show `<QuickView>` instead of the listing. */
export function paneShowsQuickView(
  enabled: boolean,
  paneSide: PaneSide,
  activeSide: PaneSide,
): boolean {
  return enabled && paneSide === inactiveSide(activeSide);
}

/**
 * Apply a successfully executed command to local quick-view shell state.
 *
 * - `view.quick_toggle` flips enablement and resets revision to 0 (mount loads).
 * - While enabled, any other executed command bumps revision so the inactive
 *   pane reloads after cursor / selection / path changes.
 * - While disabled, non-toggle commands are a no-op.
 */
export function applyQuickViewShellCommand(
  state: QuickViewShellState,
  commandId: string,
): QuickViewShellState {
  if (commandId === "view.quick_toggle") {
    return { enabled: !state.enabled, revision: 0 };
  }
  if (!state.enabled) {
    return state;
  }
  return { enabled: true, revision: state.revision + 1 };
}

export type QuickViewQueryFn = (q: Query) => Promise<QueryResult>;

export interface QuickViewSnapshot {
  path: string | null;
  mode: ResolvedViewerMode | null;
  encoding: DetectedEncoding | null;
  fileSize: number | null;
  textLines: ViewTextLine[] | null;
  hexRows: ViewHexRow[] | null;
  imageInfo: ViewImageInfo | null;
  exhausted: boolean | null;
  loading: boolean;
  error: string | null;
  /** Typed wire kind when the refusal carries one (e.g. QuickViewDisabled). */
  errorKind: ApiErrorKind | null;
  /** True when core refused with `QuickViewDisabled`. */
  disabled: boolean;
}

export interface QuickViewController {
  snapshot: () => QuickViewSnapshot;
  /** Re-query the first window (call again after cursor moves / executed cmds). */
  load: () => Promise<void>;
}

function emptySnapshot(): QuickViewSnapshot {
  return {
    path: null,
    mode: null,
    encoding: null,
    fileSize: null,
    textLines: null,
    hexRows: null,
    imageInfo: null,
    exhausted: null,
    loading: false,
    error: null,
    errorKind: null,
    disabled: false,
  };
}

function applyViewResult(view: ViewResult): QuickViewSnapshot {
  const base: QuickViewSnapshot = {
    path: view.path,
    mode: view.mode,
    encoding: view.encoding ?? null,
    fileSize: view.file_size,
    textLines: null,
    hexRows: null,
    imageInfo: null,
    exhausted: null,
    loading: false,
    error: null,
    errorKind: null,
    disabled: false,
  };
  const { payload } = view;
  if ("Text" in payload) {
    return {
      ...base,
      textLines: payload.Text.lines,
      exhausted: payload.Text.exhausted,
    };
  }
  if ("Hex" in payload) {
    return {
      ...base,
      hexRows: payload.Hex.rows,
    };
  }
  return {
    ...base,
    imageInfo: payload.Image,
  };
}

function errorMessage(err: unknown): string {
  if (err instanceof Error) return err.message;
  return String(err);
}

function errorKindOf(err: unknown): ApiErrorKind | null {
  if (err instanceof CoreError) return err.api.kind;
  if (
    typeof err === "object" &&
    err !== null &&
    "api" in err &&
    typeof (err as { api: unknown }).api === "object" &&
    (err as { api: { kind?: unknown } }).api !== null &&
    "kind" in (err as { api: object }).api
  ) {
    return (err as { api: { kind: ApiErrorKind } }).api.kind;
  }
  return null;
}

/**
 * Stateful quick-view machine over an injected query (no live Tauri).
 * Always requests offset 0 / first window — no paging API.
 */
export function createQuickViewController(deps: {
  query: QuickViewQueryFn;
}): QuickViewController {
  let state = emptySnapshot();

  async function load(): Promise<void> {
    state = {
      ...state,
      loading: true,
      error: null,
      errorKind: null,
      disabled: false,
    };
    try {
      const result = await deps.query({
        QuickView: { offset: 0, len: QUICKVIEW_WINDOW_LEN },
      });
      if (!("View" in result)) {
        throw new Error(`expected a View result, got ${Object.keys(result)[0]}`);
      }
      state = applyViewResult(result.View);
    } catch (err) {
      const kind = errorKindOf(err);
      state = {
        ...emptySnapshot(),
        loading: false,
        error: errorMessage(err),
        errorKind: kind,
        disabled: kind === "QuickViewDisabled",
      };
    }
  }

  return {
    snapshot: () => ({ ...state }),
    load,
  };
}
