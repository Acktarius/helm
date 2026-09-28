/**
 * The windowing arithmetic behind the file panel.
 *
 * Pulled out as pure functions on purpose. The property that matters —
 * **what crosses the IPC boundary is a function of viewport size, never of
 * directory size** (ADR-0002) — is arithmetic, and arithmetic can be tested
 * without a DOM, a webview, or a real directory. Buried inside a component it
 * would only be testable by rendering, and a rendering test that happens to
 * pass on a 10-row fixture proves nothing about 100,000.
 */

/** Everything about the scroller that decides which rows are needed. */
export interface Viewport {
  /** Visible height of the scrolling element, in CSS pixels. */
  heightPx: number;
  /** Current scroll position, in CSS pixels. */
  scrollTopPx: number;
  /** Height of one row, in CSS pixels — the `--row-height` token. */
  rowHeightPx: number;
}

/** A bounded read, in the shape `Query::ListWindow` takes. */
export interface WindowRequest {
  offset: number;
  len: number;
}

/**
 * Rows fetched above and below the viewport.
 *
 * Enough that a flick does not outrun the fetch, small enough that the
 * request stays bounded. Fixed rather than proportional to the directory:
 * proportional would make a large directory cost more per query, which is
 * precisely the coupling ADR-0002 forbids.
 */
export const OVERSCAN_ROWS = 40;

/** Hard R2 budget: one desktop listing query never asks for more rows. */
export const MAX_PAGE_WINDOW_ROWS = 200;

/** Full rows kept between the core cursor and either viewport edge. */
export const CURSOR_SCROLL_MARGIN_ROWS = 1;

/**
 * How many rows a viewport of this height needs to be covered.
 *
 * `ceil` plus one: a viewport whose height is not an exact multiple of the
 * row height shows a partial row at each end, and both must be filled or the
 * user sees blank slivers while scrolling.
 */
export function visibleRowCount(viewport: Viewport): number {
  if (viewport.rowHeightPx <= 0) {
    return 0;
  }
  return Math.ceil(viewport.heightPx / viewport.rowHeightPx) + 1;
}

/**
 * The page size `cursor.page_up`/`cursor.page_down` move by.
 *
 * Core has no notion of viewport geometry — `PageArgs.rows` is
 * frontend-supplied (see its doc comment in `command/args.rs`), and a bare
 * chord dispatch defaults it to 1, which is "PgUp moves one row". The count
 * of *fully* visible rows is the honest page: `visibleRowCount` overshoots
 * on purpose (it must cover partial rows at both edges), but paging by it
 * would skip rows the user never saw.
 */
export function pageRowCount(viewport: Viewport): number {
  if (viewport.rowHeightPx <= 0) {
    return 1;
  }
  return Math.max(1, Math.floor(viewport.heightPx / viewport.rowHeightPx));
}

/**
 * The window to request for the current scroll position.
 *
 * `len` depends only on the viewport and the overscan. `offset` depends on
 * where we are and how many entries exist, and is clamped so the last screen
 * of a directory still asks for a full window rather than a truncated one.
 */
export function windowFor(viewport: Viewport, total: number): WindowRequest {
  const visible = visibleRowCount(viewport);
  const len = visible + OVERSCAN_ROWS * 2;

  if (viewport.rowHeightPx <= 0 || total <= 0) {
    return { offset: 0, len };
  }

  const firstVisible = Math.floor(viewport.scrollTopPx / viewport.rowHeightPx);
  const desired = firstVisible - OVERSCAN_ROWS;
  // Never past the point where a full window still fits, and never negative.
  const maxOffset = Math.max(0, total - len);
  const offset = Math.min(Math.max(0, desired), maxOffset);
  return { offset, len };
}

/**
 * A bounded, direction-biased window for rapid PageUp/PageDown travel.
 *
 * Paging consumes whole viewports, so symmetric overscan can be exhausted
 * before one query returns. Keep one viewport behind the current view and
 * use the remaining R2 row budget ahead.
 */
export function pageWindowFor(
  viewport: Viewport,
  total: number,
  direction: 1 | -1,
): WindowRequest {
  const ordinary = windowFor(viewport, total);
  const visible = visibleRowCount(viewport);
  const len = Math.min(
    MAX_PAGE_WINDOW_ROWS,
    Math.max(ordinary.len, visible * 5),
  );
  if (viewport.rowHeightPx <= 0 || total <= 0) {
    return { offset: 0, len };
  }

  const firstVisible = Math.floor(viewport.scrollTopPx / viewport.rowHeightPx);
  const context = Math.min(visible, Math.max(0, len - visible));
  const desired = direction === 1
    ? firstVisible - context
    : firstVisible + visible + context - len;
  const maxOffset = Math.max(0, total - len);
  return { offset: Math.min(Math.max(0, desired), maxOffset), len };
}

/**
 * Is a re-fetch needed to render `viewport`, given what we already hold?
 *
 * Scrolling within the overscan needs no round trip — that is what the
 * overscan is for. Without this the panel would issue a query per scroll
 * event, which on a trackpad is dozens per second and would put the R2
 * roundtrip budget on the critical path of every frame.
 */
export function needsRefetch(
  viewport: Viewport,
  total: number,
  held: WindowRequest | null,
): boolean {
  if (held === null) {
    return true;
  }
  const wanted = windowFor(viewport, total);
  if (wanted.len > held.len) {
    return true;
  }
  const firstVisible =
    viewport.rowHeightPx > 0 ? Math.floor(viewport.scrollTopPx / viewport.rowHeightPx) : 0;
  const lastVisible = firstVisible + visibleRowCount(viewport);
  // Everything the user can see must already be inside the held window; the
  // moment either edge escapes it, the held rows cannot cover the screen.
  return firstVisible < held.offset || lastVisible > held.offset + held.len;
}

/** Start the next directional page window while two viewports remain. */
export function needsPagePrefetch(
  viewport: Viewport,
  total: number,
  held: WindowRequest | null,
  direction: 1 | -1,
): boolean {
  if (held === null) return true;
  const wanted = pageWindowFor(viewport, total, direction);
  if (wanted.len > held.len) return true;

  const firstVisible = viewport.rowHeightPx > 0
    ? Math.floor(viewport.scrollTopPx / viewport.rowHeightPx)
    : 0;
  const visible = visibleRowCount(viewport);
  const lastVisible = firstVisible + visible;
  const heldEnd = held.offset + held.len;
  const lead = visible * 2;
  if (direction === 1) {
    return heldEnd < total && heldEnd - lastVisible < lead;
  }
  return held.offset > 0 && firstVisible - held.offset < lead;
}

/**
 * Clamp a scroll target so the viewport stays on rows the panel has drawn.
 *
 * Keyboard movement scrolls on the keypress, but the rows for the new place
 * arrive a round trip and a frame or two later. Under held PgUp/PgDn that
 * scroll outran the rendered window and the pane flashed blank. Clamped, a
 * late window shows as a brief pause on real rows; the glide continues when
 * the next window lands. With nothing held yet there is nothing to protect.
 */
export function scrollTopWithinRows(
  targetPx: number,
  viewport: Viewport,
  held: WindowRequest | null,
  renderedRows: number,
): number {
  if (held === null || renderedRows <= 0 || viewport.rowHeightPx <= 0) {
    return targetPx;
  }
  const top = held.offset * viewport.rowHeightPx;
  const bottom = (held.offset + renderedRows) * viewport.rowHeightPx;
  return Math.min(Math.max(targetPx, top), Math.max(top, bottom - viewport.heightPx));
}

/** One row, positioned in the full listing rather than within the window. */
export interface PlacedRow<T> {
  row: T;
  /** Index in the current view — what `cursor_index` is measured against. */
  index: number;
  isCursor: boolean;
}

/**
 * Pair each fetched row with its absolute index and whether the cursor is on
 * it.
 *
 * The cursor comes from `WindowResult.cursor_index`, which core measures
 * against the **current view** (post sort and filter). The panel never tracks
 * a cursor of its own: a locally-held index is right until a sort reorders
 * the view underneath it, and then it silently points at a different file —
 * the same aliasing hazard ADR-0011 records for `EntryId`s.
 */
export function placeRows<T>(
  rows: readonly T[],
  offset: number,
  cursorIndex: number | null | undefined,
): PlacedRow<T>[] {
  return rows.map((row, i) => {
    const index = offset + i;
    return { row, index, isCursor: cursorIndex != null && cursorIndex === index };
  });
}

/**
 * The row at an absolute listing index, or `null` when this window omits it.
 *
 * A `Query::ListWindow` answer is a bounded slice that begins at the request's
 * `offset`, so `rows[i]` is the entry at listing index `offset + i` — not at
 * `i`. Reading a window by an absolute index (`rows.at(index)`) is therefore
 * correct only while the offset happens to be zero: past the first screen it
 * returns a *different* row, and past the slice it returns nothing. The cursor's
 * index and a rename draft's captured index are both absolute, so both are
 * resolved through here.
 */
export function rowAtListingIndex<T>(
  rows: readonly T[],
  offset: number,
  index: number,
): T | null {
  const relative = index - offset;
  if (relative < 0 || relative >= rows.length) {
    return null;
  }
  return rows[relative] ?? null;
}

/**
 * Where a rename draft's captured row is, from one rendered window's point of
 * view.
 *
 * - `row` — the window holds the captured index, so there is evidence to act
 *   on.
 * - `reveal` — the listing still reaches that index but this window does not
 *   hold it: the row was scrolled out of the rendered slice, which is what
 *   scrolling an open editor away looks like. The pane must move the listing
 *   back before anything can be said about the row — it is *not* evidence the
 *   row is gone, and suspending on it is what stranded Resume.
 * - `missing` — the index is past the listing's own end, the one answer that
 *   really means the captured row is no longer there.
 */
export type ListingRowAddress<T> =
  | { kind: "row"; row: T }
  | { kind: "reveal" }
  | { kind: "missing" };

/** Address `index` against one window — see {@link ListingRowAddress}. */
export function addressListingRow<T>(
  rows: readonly T[],
  offset: number,
  index: number,
  total: number,
): ListingRowAddress<T> {
  const row = rowAtListingIndex(rows, offset, index);
  if (row != null) {
    return { kind: "row", row };
  }
  return index < total ? { kind: "reveal" } : { kind: "missing" };
}

/**
 * Scroll offset that reveals `cursorIndex` with minimum viewport movement.
 *
 * The viewport stays fixed while the cursor is inside the symmetric safe
 * region. Crossing either edge moves only far enough to restore a one-row
 * margin. A short viewport reduces both margins equally, and `total` clamps
 * the result at listing boundaries.
 */
export function scrollTopToRevealCursor(
  cursorIndex: number,
  viewport: Viewport,
  total: number,
): number {
  if (viewport.rowHeightPx <= 0 || cursorIndex < 0 || total <= 0) {
    return viewport.scrollTopPx;
  }
  const rowTop = cursorIndex * viewport.rowHeightPx;
  const rowBottom = rowTop + viewport.rowHeightPx;
  const viewTop = viewport.scrollTopPx;
  const viewBottom = viewTop + viewport.heightPx;
  const marginPx = Math.max(
    0,
    Math.min(
      CURSOR_SCROLL_MARGIN_ROWS * viewport.rowHeightPx,
      (viewport.heightPx - viewport.rowHeightPx) / 2,
    ),
  );

  let next: number;
  if (rowTop < viewTop + marginPx) {
    next = rowTop - marginPx;
  } else if (rowBottom > viewBottom - marginPx) {
    next = rowBottom + marginPx - viewport.heightPx;
  } else {
    next = viewTop;
  }

  const maxScroll = Math.max(0, total * viewport.rowHeightPx - viewport.heightPx);
  return Math.min(Math.max(0, next), maxScroll);
}
