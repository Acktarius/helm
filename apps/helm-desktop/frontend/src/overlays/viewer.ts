/**
 * Pure viewer window controller — bounded Query::View paging, mode/goto
 * dispatch, loading/error state. No DOM; overlay chrome is ViewerOverlay.tsx.
 * Also owns the dismiss helpers (`dismissViewer` / `focusPaneRows`) so close
 * wiring stays unit-testable without rendering Solid.
 */
import type {
  Command,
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
import { paneRowsTestId } from "../panel/paneTestIds";

/**
 * Page size for every `Query::View` request.
 *
 * Matches the CLI `query view` default (length 50) so desktop and headless
 * stay on the same memory discipline — never whole-file.
 */
export const VIEW_WINDOW_LEN = 50;

export type ViewerQueryFn = (q: Query) => Promise<QueryResult>;
export type ViewerDispatchFn = (command: Command) => Promise<QueryResult | null>;
/** Shell `execute(id)` — used by the dismiss path (view.close). */
export type ViewerExecuteFn = (id: string) => Promise<unknown>;

/** Wire args for `view.set_mode` (command catalog, not a generated enum). */
export type ViewerModeArg = "text" | "hex" | "image" | "auto";

export interface ViewerSnapshot {
  path: string | null;
  mode: ResolvedViewerMode | null;
  encoding: DetectedEncoding | null;
  fileSize: number | null;
  textLines: ViewTextLine[] | null;
  hexRows: ViewHexRow[] | null;
  imageInfo: ViewImageInfo | null;
  exhausted: boolean | null;
  offset: number;
  loading: boolean;
  error: string | null;
}

export interface ViewerController {
  snapshot: () => ViewerSnapshot;
  loadWindow: (offset: number) => Promise<void>;
  loadNextPage: () => Promise<void>;
  setMode: (mode: ViewerModeArg) => Promise<void>;
  goto: (offset: number) => Promise<void>;
}

function emptySnapshot(offset = 0): ViewerSnapshot {
  return {
    path: null,
    mode: null,
    encoding: null,
    fileSize: null,
    textLines: null,
    hexRows: null,
    imageInfo: null,
    exhausted: null,
    offset,
    loading: false,
    error: null,
  };
}

function applyViewResult(view: ViewResult, offset: number): ViewerSnapshot {
  const base: ViewerSnapshot = {
    path: view.path,
    mode: view.mode,
    encoding: view.encoding ?? null,
    fileSize: view.file_size,
    textLines: null,
    hexRows: null,
    imageInfo: null,
    exhausted: null,
    offset,
    loading: false,
    error: null,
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

/**
 * Stateful viewer window machine over injected query/dispatch (no live Tauri).
 */
export function createViewerController(deps: {
  query: ViewerQueryFn;
  dispatch: ViewerDispatchFn;
}): ViewerController {
  let state = emptySnapshot();

  async function loadWindow(offset: number): Promise<void> {
    state = {
      ...state,
      loading: true,
      error: null,
      offset,
    };
    try {
      const result = await deps.query({
        View: { offset, len: VIEW_WINDOW_LEN },
      });
      if (!("View" in result)) {
        throw new Error(`expected a View result, got ${Object.keys(result)[0]}`);
      }
      state = applyViewResult(result.View, offset);
    } catch (err) {
      state = {
        ...emptySnapshot(offset),
        loading: false,
        error: errorMessage(err),
      };
    }
  }

  async function loadNextPage(): Promise<void> {
    await loadWindow(state.offset + VIEW_WINDOW_LEN);
  }

  async function setMode(mode: ViewerModeArg): Promise<void> {
    await deps.dispatch({
      Execute: { id: "view.set_mode", args: { mode } },
    });
    await loadWindow(state.offset);
  }

  async function goto(offset: number): Promise<void> {
    await deps.dispatch({
      Execute: { id: "view.goto", args: { offset } },
    });
    await loadWindow(offset);
  }

  return {
    snapshot: () => ({ ...state }),
    loadWindow,
    loadNextPage,
    setMode,
    goto,
  };
}

/**
 * Single UI dismiss path (Esc / Close / re-F3): drop the core viewer session,
 * clear the shell open signal, return focus to the active pane rows.
 */
export async function dismissViewer(deps: {
  execute: ViewerExecuteFn;
  clearOpen: () => void;
  focusPane: () => void;
}): Promise<void> {
  try {
    await deps.execute("view.close");
  } catch {
    // UI is still dismissed; core may already have no session.
  }
  deps.clearOpen();
  deps.focusPane();
}

/**
 * Focus the active pane's row scroller (`tabIndex={0}`) after the viewer
 * dialog closes — same restore target History/other overlays rely on via
 * native `<dialog>` focus restore, made explicit so a missing scroller is
 * a quiet no-op rather than a lost caret.
 */
export function focusPaneRows(side: PaneSide, root: ParentNode = document): void {
  const el = root.querySelector<HTMLElement>(
    `[data-testid="${paneRowsTestId(side)}"]`,
  );
  el?.focus();
}
