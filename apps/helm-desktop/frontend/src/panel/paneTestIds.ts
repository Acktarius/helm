/**
 * Stable `data-testid` strings for dual-pane shell hooks.
 *
 * Playwright smoke locates panes and row lists by these ids rather than CSS
 * class names. Kept as pure helpers so the contract is unit-tested without a
 * DOM (vitest runs in `node` on purpose — see vite.config.ts).
 */
import type { PaneSide } from "../generated/api";

/** Pane shell: `pane-left` / `pane-right`. */
export function paneTestId(side: PaneSide): string {
  return `pane-${side}`;
}

/** Row list / scroller inside a pane: `pane-left-rows` / `pane-right-rows`. */
export function paneRowsTestId(side: PaneSide): string {
  return `pane-${side}-rows`;
}

/** Sort control: `pane-left-sort-name`, etc. */
export function paneSortTestId(side: PaneSide, key: string): string {
  return `pane-${side}-sort-${key.toLowerCase()}`;
}

/** Breadcrumb target button, indexed in core order. */
export function paneBreadcrumbTestId(side: PaneSide, index: number): string {
  return `pane-${side}-breadcrumb-${index}`;
}

/** Drive-menu button opening the pane's locations dropdown. */
export function paneDriveMenuTestId(side: PaneSide): string {
  return `pane-${side}-drive-menu`;
}

/** Refresh button for one pane's active tab. */
export function paneRefreshTestId(side: PaneSide): string {
  return `pane-${side}-refresh`;
}
