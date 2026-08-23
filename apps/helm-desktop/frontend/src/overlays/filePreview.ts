/**
 * Shared file-preview controller — one engine for the F3 viewer window and
 * the Ctrl+Q quick-view pane (first-class-file-preview).
 *
 * Pure state machine over injected query/dispatch: virtualized bounded
 * windows (the scroller's arithmetic is `panel/window.ts`, reused with the
 * preview's own row height), span-to-segment mapping for syntax rendering,
 * and the fetch discipline this codebase has learned the hard way:
 *
 * - `subscribe()` notifications on every commit — a background landing that
 *   does not repaint is how the find footer froze;
 * - single-flight fetching with ONE queued trailing rerun that re-reads the
 *   latest viewport when it runs — per-event fetches + latest-wins guards
 *   livelocked the pane under bursts;
 * - a generation guard keyed to (attach/mode/reload) so a stale window —
 *   an earlier file, a superseded mode — is never presented.
 */
import type {
  ApiErrorKind,
  DetectedEncoding,
  Query,
  QueryResult,
  ResolvedViewerMode,
  ViewHexRow,
  ViewImageInfo,
  ViewResult,
  ViewSyntaxSpan,
  ViewTextLine,
} from "../generated/api";
import { needsRefetch, windowFor, type Viewport, type WindowRequest } from "../panel/window";

export type PreviewQueryFn = (q: Query) => Promise<QueryResult>;

/** Which core session this preview renders. */
export type PreviewSourceKind = "view" | "quick-view";

/** Bytes per hex row on the wire (core hex window formatting). */
export const HEX_ROW_BYTES = 16;

/** First window fetched on attach, before any viewport geometry exists. */
const FIRST_WINDOW: WindowRequest = { offset: 0, len: 100 };

/** Trailing debounce for cursor-follow reloads (quick-view). */
export const PREVIEW_RELOAD_DEBOUNCE_MS = 120;

/** One styled run within a rendered text line. */
export interface PreviewSegment {
  text: string;
  kind: "plain" | "keyword" | "comment" | "string";
}

export interface PreviewTextRow {
  lineIndex: number;
  segments: PreviewSegment[];
}

export interface FilePreviewSnapshot {
  path: string | null;
  mode: ResolvedViewerMode | null;
  encoding: DetectedEncoding | null;
  fileSize: number | null;
  /** Rendered text rows for the held window (text mode). */
  textRows: PreviewTextRow[] | null;
  /** Rendered hex rows for the held window (hex mode). */
  hexRows: ViewHexRow[] | null;
  imageInfo: ViewImageInfo | null;
  /** The held window's request (offset/len in rows) — placement anchor. */
  held: WindowRequest | null;
  /**
   * Rows the scroll surface represents: the indexed prefix for text (grows
   * as reads extend the index), exact `ceil(file_size / 16)` for hex.
   */
  totalRows: number;
  /** Text indexing finished — `totalRows` is the exact line count. */
  exhausted: boolean;
  /** Window position over the file, 0..1, from byte offsets; null unknown. */
  position: number | null;
  wrap: boolean;
  loading: boolean;
  /** No session to render (fresh surface, directory cursor, …). */
  missing: boolean;
  error: string | null;
  errorKind: ApiErrorKind | null;
}

export interface FilePreviewController {
  snapshot: () => FilePreviewSnapshot;
  subscribe: (listener: () => void) => () => void;
  /** (Re)load from row zero under a fresh generation. */
  attach: () => Promise<void>;
  /** Debounced attach — cursor-follow bursts collapse to one reload. */
  attachDebounced: () => void;
  /** The scroller moved / resized: fetch the window it needs, coalesced. */
  ensureWindow: (viewport: Viewport) => void;
  setWrap: (wrap: boolean) => void;
  /** Drop timers; safe to call on unmount. */
  dispose: () => void;
}

function emptySnapshot(wrap: boolean): FilePreviewSnapshot {
  return {
    path: null,
    mode: null,
    encoding: null,
    fileSize: null,
    textRows: null,
    hexRows: null,
    imageInfo: null,
    held: null,
    totalRows: 0,
    exhausted: false,
    position: null,
    wrap,
    loading: false,
    missing: false,
    error: null,
    errorKind: null,
  };
}

/** Core's "nothing to preview" refusals, raw or CoreError-wrapped. */
function missingSessionKind(err: unknown): boolean {
  const kind =
    typeof err === "object" && err !== null
      ? ((err as { kind?: unknown }).kind ??
        (err as { api?: { kind?: unknown } | null }).api?.kind)
      : undefined;
  return (
    kind === "NoViewerSession" || kind === "NoFindSession" || kind === "QuickViewDisabled"
  );
}

function errorText(err: unknown): { message: string; kind: ApiErrorKind | null } {
  if (typeof err === "object" && err !== null) {
    const api = (err as { api?: { kind?: ApiErrorKind; reason?: unknown } | null }).api;
    if (api?.reason != null) {
      return { message: String(api.reason), kind: api.kind ?? null };
    }
    if ("reason" in err) {
      const raw = err as { reason: unknown; kind?: ApiErrorKind };
      return { message: String(raw.reason), kind: raw.kind ?? null };
    }
  }
  if (err instanceof Error) return { message: err.message, kind: null };
  return { message: String(err), kind: null };
}

/**
 * Split one window's lines into styled segments from its concatenated-text
 * spans. Span offsets index the window text joined with `\n`; anything not
 * covered by a span renders plain. Exported for direct unit testing.
 */
export function segmentWindowLines(
  lines: ViewTextLine[],
  spans: ViewSyntaxSpan[],
): PreviewTextRow[] {
  // Line start offsets within the concatenated text.
  const starts: number[] = [];
  let cursor = 0;
  for (const line of lines) {
    starts.push(cursor);
    cursor += line.text.length + 1; // '\n'
  }
  const ordered = [...spans].sort((a, b) => a.start - b.start);

  return lines.map((line, i) => {
    const lineStart = starts[i]!;
    const lineEnd = lineStart + line.text.length;
    const segments: PreviewSegment[] = [];
    let pos = lineStart;
    for (const span of ordered) {
      const start = Math.max(span.start, lineStart);
      const end = Math.min(span.end, lineEnd);
      if (end <= pos || start >= lineEnd) continue;
      if (start > pos) {
        segments.push({ text: line.text.slice(pos - lineStart, start - lineStart), kind: "plain" });
      }
      segments.push({
        text: line.text.slice(start - lineStart, end - lineStart),
        kind: span.kind,
      });
      pos = end;
    }
    if (pos < lineEnd) {
      segments.push({ text: line.text.slice(pos - lineStart), kind: "plain" });
    }
    if (segments.length === 0) {
      segments.push({ text: "", kind: "plain" });
    }
    return { lineIndex: Number(line.line_index), segments };
  });
}

function applyView(
  view: ViewResult,
  request: WindowRequest,
  previous: FilePreviewSnapshot,
): FilePreviewSnapshot {
  const base: FilePreviewSnapshot = {
    ...emptySnapshot(previous.wrap),
    path: view.path,
    mode: view.mode,
    encoding: view.encoding ?? null,
    fileSize: view.file_size,
    held: request,
  };
  if ("Text" in view.payload) {
    const window = view.payload.Text;
    const firstByte = window.lines[0]?.byte_offset;
    return {
      ...base,
      textRows: segmentWindowLines(window.lines, window.spans),
      totalRows: Number(window.indexed_lines),
      exhausted: window.exhausted,
      position:
        firstByte != null && view.file_size > 0 ? Number(firstByte) / view.file_size : null,
    };
  }
  if ("Hex" in view.payload) {
    const window = view.payload.Hex;
    const firstByte = window.rows[0]?.offset;
    return {
      ...base,
      hexRows: window.rows,
      totalRows: Math.ceil(view.file_size / HEX_ROW_BYTES),
      exhausted: true,
      position:
        firstByte != null && view.file_size > 0 ? Number(firstByte) / view.file_size : null,
    };
  }
  return { ...base, imageInfo: view.payload.Image, totalRows: 0, exhausted: true };
}

export function createFilePreviewController(deps: {
  query: PreviewQueryFn;
  source: PreviewSourceKind;
  debounceMs?: number;
  setTimeout?: typeof setTimeout;
  clearTimeout?: typeof clearTimeout;
}): FilePreviewController {
  const schedule = deps.setTimeout ?? setTimeout;
  const unschedule = deps.clearTimeout ?? clearTimeout;
  const debounceMs = deps.debounceMs ?? PREVIEW_RELOAD_DEBOUNCE_MS;

  let state = emptySnapshot(false);
  const listeners = new Set<() => void>();
  let generation = 0;
  // All fetch work is serialized through one promise chain — `fetchActive`
  // is a hint for the coalescing check, but the CHAIN is what guarantees
  // "at most one fetch outstanding" (review F5: a shared boolean had no
  // owner, so an attach finishing while a pump was mid-flight let a second
  // pump start and a stale window repaint over a newer one).
  let chain: Promise<void> = Promise.resolve();
  let fetchActive = false;
  let queuedViewport: Viewport | null = null;
  // The exact request that last errored. Retrying it automatically is the
  // re-review blocker: an error commit notifies listeners synchronously, the
  // component's effect re-enters ensureWindow, and with the window state
  // reset the SAME request looked needed again — an unbounded fetch loop
  // whenever the failure persisted (e.g. a mount dropping mid-scroll). A
  // retry now requires either a genuinely different window (the viewport
  // moved) or a fresh attach (cursor move / mode switch), so a persistent
  // failure costs one query per real user action.
  let erroredRequest: WindowRequest | null = null;
  let debounceTimer: ReturnType<typeof setTimeout> | null = null;

  function isErroredRequest(request: WindowRequest): boolean {
    return (
      erroredRequest != null &&
      erroredRequest.offset === request.offset &&
      erroredRequest.len === request.len
    );
  }

  function commit(next: FilePreviewSnapshot): void {
    state = next;
    for (const listener of listeners) listener();
  }

  function windowQuery(request: WindowRequest): Query {
    const args = { offset: request.offset, len: request.len };
    return deps.source === "view" ? { View: args } : { QuickView: args };
  }

  async function fetchOnce(request: WindowRequest, gen: number): Promise<void> {
    try {
      const result = await deps.query(windowQuery(request));
      if (gen !== generation) return;
      if (!("View" in result)) {
        throw new Error(`expected a View result, got ${Object.keys(result)[0]}`);
      }
      erroredRequest = null;
      commit(applyView(result.View, request, state));
    } catch (err) {
      if (gen !== generation) return;
      if (missingSessionKind(err)) {
        erroredRequest = null;
        commit({ ...emptySnapshot(state.wrap), missing: true });
        return;
      }
      // Keep the held window and rows: the banner overlays what was on
      // screen, and — critically — the preserved geometry is what lets the
      // synchronous repaint→ensureWindow re-entry conclude "already covered"
      // instead of refetching the reset state forever.
      erroredRequest = request;
      const { message, kind } = errorText(err);
      commit({ ...state, error: message, errorKind: kind });
    }
  }

  /**
   * Serialized worker: every job runs on the chain, so no two fetches can
   * ever be outstanding together. Within a job, one queued trailing rerun
   * serves the latest viewport; a superseded generation exits immediately
   * (its landings already drop on the gen guard in fetchOnce).
   */
  function enqueue(first: WindowRequest, gen: number): Promise<void> {
    const run = chain.then(async () => {
      if (gen !== generation) return;
      fetchActive = true;
      try {
        let request: WindowRequest | null = first;
        while (request != null && gen === generation) {
          await fetchOnce(request, gen);
          if (gen !== generation) return;
          const viewport = queuedViewport;
          queuedViewport = null;
          const next =
            viewport != null && needsRefetch(viewport, state.totalRows, state.held)
              ? windowFor(viewport, state.totalRows)
              : null;
          request = next != null && isErroredRequest(next) ? null : next;
        }
      } finally {
        fetchActive = false;
      }
    });
    chain = run.then(
      () => undefined,
      () => undefined,
    );
    return run;
  }

  async function attach(): Promise<void> {
    const gen = ++generation;
    queuedViewport = null;
    erroredRequest = null;
    commit({ ...state, loading: true, error: null, errorKind: null, missing: false });
    await enqueue(FIRST_WINDOW, gen);
    if (gen === generation && state.loading) {
      commit({ ...state, loading: false });
    }
  }

  function attachDebounced(): void {
    if (debounceTimer != null) unschedule(debounceTimer);
    debounceTimer = schedule(() => {
      debounceTimer = null;
      void attach();
    }, debounceMs);
  }

  function ensureWindow(viewport: Viewport): void {
    // `missing` waits for a session (the pane retries via attach); images
    // have no windows. An ERROR deliberately does not bar scrolling —
    // review F8: a transient failure must be recoverable by the next
    // scroll — but only a DIFFERENT window than the one that errored may
    // retry, or a persistent failure loops through repaint→ensureWindow.
    if (state.missing || state.imageInfo != null) return;
    if (fetchActive) {
      queuedViewport = viewport;
      return;
    }
    if (!needsRefetch(viewport, state.totalRows, state.held)) return;
    const request = windowFor(viewport, state.totalRows);
    if (isErroredRequest(request)) return;
    void enqueue(request, generation);
  }

  return {
    snapshot: () => ({ ...state }),
    subscribe: (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    attach,
    attachDebounced,
    ensureWindow,
    setWrap: (wrap) => {
      if (wrap !== state.wrap) commit({ ...state, wrap });
    },
    dispose: () => {
      if (debounceTimer != null) {
        unschedule(debounceTimer);
        debounceTimer = null;
      }
      generation += 1;
    },
  };
}
