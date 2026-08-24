/**
 * Quick-view shell helpers (first-class-file-preview).
 *
 * The preview itself renders through the shared FilePreview surface
 * (`filePreview.ts` / `FilePreview.tsx`), and enablement is CORE workspace
 * state read from the snapshot — what remains here is the pane-side
 * arithmetic the shell mounts by, plus the bounded window length the
 * quick-view autorun still asserts with.
 */
import type { PaneSide } from "../generated/api";

/**
 * Page size for a bounded `Query::QuickView` probe.
 *
 * Matches the CLI `query quick-view` window length (50) so desktop and
 * headless stay on the same memory discipline.
 */
export const QUICKVIEW_WINDOW_LEN = 50;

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

/** The one editable-target chord Quick View returns to the pane command route. */
export function isQuickViewPaneFilterShortcut(
  event: {
    key: string;
    ctrlKey?: boolean;
    shiftKey?: boolean;
    altKey?: boolean;
    metaKey?: boolean;
    target?: unknown;
  },
): boolean {
  if (
    !event.ctrlKey ||
    event.shiftKey ||
    event.altKey ||
    event.metaKey ||
    event.key.toLowerCase() !== "f"
  ) {
    return false;
  }
  const target = event.target as { getAttribute?: (name: string) => string | null } | null;
  return target?.getAttribute?.("data-testid") === "quick-view-search-input";
}

/** Ctrl+G is quick-view-local; search chords must still resolve through core. */
export function routeQuickViewLocalShortcut(
  event: Pick<KeyboardEvent, "key" | "ctrlKey" | "shiftKey" | "altKey" | "metaKey" | "preventDefault">,
  openGoto: () => void,
): boolean {
  if (
    event.ctrlKey &&
    !event.shiftKey &&
    !event.altKey &&
    !event.metaKey &&
    event.key.toLowerCase() === "g"
  ) {
    event.preventDefault();
    openGoto();
    return true;
  }
  return false;
}
