import type { PaneSide } from "../generated/api";

export interface HelpFocusTarget {
  isConnected: boolean;
  focus: () => void;
}

/** One owner for Help's open signal and its paired focus capture/restore. */
export function createHelpOverlayLifecycle(deps: {
  getOpen: () => boolean;
  setOpen: (open: boolean) => void;
  capture: () => void;
  restore: () => void;
}) {
  return {
    open() {
      if (!deps.getOpen()) deps.capture();
      deps.setOpen(true);
    },
    close() {
      deps.setOpen(false);
      deps.restore();
    },
  };
}

/** Keep the exact pane list that owned the workspace when Help opened. */
export function createHelpFocusRestorer(deps: {
  findPaneRows: (side: PaneSide) => HelpFocusTarget | null;
  fallback: (side: PaneSide) => void;
}) {
  let origin: HelpFocusTarget | null = null;

  return {
    capture(side: PaneSide) {
      origin = deps.findPaneRows(side);
    },
    restore(activeSide: PaneSide) {
      const captured = origin;
      origin = null;
      if (captured?.isConnected) captured.focus();
      else deps.fallback(activeSide);
    },
  };
}
