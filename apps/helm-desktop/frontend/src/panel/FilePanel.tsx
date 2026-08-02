/**
 * The virtualized file panel.
 *
 * Ported from `spikes/r9-webview-fps`, which proved this shape against a
 * synthetic 100k fixture; the fixture is replaced by real `Query::ListWindow`
 * calls. The arithmetic lives in {@link ./window} as pure functions so the
 * property that matters — bounded transfer — is tested without a DOM.
 *
 * Three things this component deliberately does not do:
 *
 * - **decide what a row means.** `is_dir`, `selected`, `is_hidden` all arrive
 *   decided; the panel picks a CSS class.
 * - **track a cursor.** `cursor_index` comes from core on every window. A
 *   locally-held index is correct until a sort reorders the view underneath
 *   it, after which it silently points at a different file — the aliasing
 *   hazard ADR-0011 records for `EntryId`s.
 * - **sort or filter.** Both are commands; the panel only renders the result.
 */
import { createEffect, createSignal, For, on, onMount, Show } from "solid-js";

import { query } from "../api";
import { recordRoundtrip, registerPanel } from "../instrument";
import type { QueryResult, Row, WindowResult } from "../generated/api";
import { needsRefetch, placeRows, scrollTopToRevealCursor, windowFor, type WindowRequest } from "./window";

/** Row height in CSS pixels — must match the `--row-height` token. */
const ROW_HEIGHT = 22;

/**
 * Format a byte count for the size column.
 *
 * Directories always render as "—", never as a number. See FINDING-1 in this
 * change's `findings.md`: `Row.size` documents a directory as `0` until
 * `select.toggle_size` computes a recursive size, but `LocalProvider` passes
 * the provider's raw metadata through, which on ext4 is the 4096-byte inode
 * size. The wire carries no flag distinguishing the two, so a frontend cannot
 * tell a *computed* directory size from an inode size — and "4.0 KB" beside
 * every folder reads as content size to a user deciding what to copy.
 *
 * Showing nothing is the only honest option until the contract can say which
 * it is. This is deliberately not worked around by guessing (e.g. treating
 * 4096 as "probably an inode"), because that would be the frontend inventing
 * a semantic the API declined to provide.
 */
function formatSize(row: Row): string {
  if (row.is_dir) {
    return "—";
  }
  return formatBytes(row.size);
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let value = bytes / 1024;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value < 10 ? value.toFixed(1) : Math.round(value)} ${units[unit]}`;
}

function roleClass(row: Row): string {
  if (row.is_symlink) return "row--symlink";
  if (row.is_dir) return "row--dir";
  return "row--file";
}

/**
 * The row's leading glyph: folder, link arrow, or file, matching the order
 * `roleClass` decides (a symlinked directory gets the arrow, not the
 * folder). Colour comes from the same role tokens as the name, via
 * `currentColor`, so a selected row recolours its icon with its text.
 */
function EntryIcon(props: { row: Row }) {
  return (
    <svg
      class="row__icon"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      stroke-width="1.3"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      {props.row.is_symlink ? (
        <>
          <path d="M9.5 3.5 12.5 6.5 9.5 9.5" />
          <path d="M12.5 6.5H8a4 4 0 0 0-4 4v2" />
        </>
      ) : props.row.is_dir ? (
        <path d="M2 5.2v6.2a1.1 1.1 0 0 0 1.1 1.1h9.8a1.1 1.1 0 0 0 1.1-1.1V6a1.1 1.1 0 0 0-1.1-1.1H8L6.6 3.5H3.1A1.1 1.1 0 0 0 2 4.6Z" />
      ) : (
        <>
          <path d="M4.2 1.8h4.4l3.2 3.2v8.2a1 1 0 0 1-1 1H5.2a1 1 0 0 1-1-1V2.8a1 1 0 0 1 1-1Z" />
          <path d="M8.6 1.8V5h3.2" />
        </>
      )}
    </svg>
  );
}

export interface FilePanelProps {
  /** Which tab's rows to show — opaque, per ADR-0010. */
  tab: number;
  /** Entry count for this tab, so the scroller can be sized before any fetch. */
  total: number;
  /** Bumped by the owner to force a re-read after an invalidation event. */
  revision?: number;
}

export function FilePanel(props: FilePanelProps) {
  const [window_, setWindow] = createSignal<WindowResult | null>(null);
  const [held, setHeld] = createSignal<WindowRequest | null>(null);
  const [failure, setFailure] = createSignal<string | null>(null);

  let scroller: HTMLDivElement | undefined;

  // The acceptance run needs a scroller to drive and a row count to check.
  // Registration is a no-op unless the run turned instrumentation on.
  const publish = () => registerPanel(() => scroller, () => rows().length);

  function currentViewport() {
    return {
      heightPx: scroller?.clientHeight ?? 0,
      scrollTopPx: scroller?.scrollTop ?? 0,
      rowHeightPx: ROW_HEIGHT,
    };
  }

  async function fetchWindow(force = false) {
    const viewport = currentViewport();
    if (!force && !needsRefetch(viewport, props.total, held())) {
      return;
    }
    const request = windowFor(viewport, props.total);
    try {
      const started = performance.now();
      const result: QueryResult = await query({
        ListWindow: { tab: props.tab, offset: request.offset, len: request.len },
      });
      recordRoundtrip(performance.now() - started);
      if (!("Window" in result)) {
        throw new Error(`expected a Window result, got ${Object.keys(result)[0]}`);
      }
      setHeld(request);
      setWindow(result.Window);
      setFailure(null);
    } catch (err) {
      // Surfaced in the panel rather than swallowed: a listing that silently
      // stops updating is indistinguishable from an empty directory.
      setFailure(err instanceof Error ? err.message : String(err));
    }
  }

  // Re-read when the tab changes, when the owner signals an invalidation, or
  // when the entry count moves under us (a still-streaming enumeration).
  createEffect(
    on(
      () => [props.tab, props.revision, props.total],
      () => void fetchWindow(true),
    ),
  );

  // Keep the core-reported cursor on screen. Adjust scrollTop only when the
  // cursor leaves the viewport; then fetch if the held window no longer covers.
  createEffect(
    on(
      () => window_()?.cursor_index,
      (cursorIndex) => {
        if (cursorIndex == null || scroller == null) {
          return;
        }
        const viewport = currentViewport();
        const next = scrollTopToRevealCursor(cursorIndex, viewport, props.total);
        if (next !== viewport.scrollTopPx) {
          scroller.scrollTop = next;
          void fetchWindow();
        }
      },
    ),
  );

  const rows = () => window_()?.rows ?? [];
  onMount(publish);
  const placed = () => placeRows(rows(), held()?.offset ?? 0, window_()?.cursor_index);

  return (
    <div class="panel">
      <Show when={failure()}>
        {(message) => <p class="panel__error">{message()}</p>}
      </Show>
      <div
        class="panel__scroller"
        ref={scroller}
        onScroll={() => void fetchWindow()}
        tabindex="0"
      >
        {/* Full-height spacer: the scrollbar reflects the whole directory
            while only a window of rows exists in the DOM. */}
        <div class="panel__spacer" style={{ height: `${props.total * ROW_HEIGHT}px` }}>
          <div
            class="panel__rows"
            style={{ transform: `translateY(${(held()?.offset ?? 0) * ROW_HEIGHT}px)` }}
          >
            <For each={placed()}>
              {(entry) => (
                <div
                  class={`row ${roleClass(entry.row)}`}
                  classList={{
                    "row--selected": entry.row.selected,
                    "row--cursor": entry.isCursor,
                    "row--hidden": entry.row.is_hidden,
                  }}
                  style={{ height: `${ROW_HEIGHT}px` }}
                >
                  <EntryIcon row={entry.row} />
                  <span class="row__name">{entry.row.name}</span>
                  <span class="row__size">{formatSize(entry.row)}</span>
                </div>
              )}
            </For>
          </div>
        </div>
      </div>
      <Show when={window_() && !window_()!.complete}>
        {/* Still enumerating: said out loud, because a partial listing that
            looks final is how a user concludes a file is missing. */}
        <p class="panel__streaming">still reading…</p>
      </Show>
    </div>
  );
}
