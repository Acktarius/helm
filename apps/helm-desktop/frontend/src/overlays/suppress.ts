/**
 * Chord isolation while any modal chrome owns focus.
 *
 * Same precedent as `shouldSuppressChordsForIntro` / the name-prompt early
 * return in `main.tsx`: feeding `ChordResolver` while a dialog is open mutates
 * its pending-chord state even when the outcome is discarded. Named and
 * unit-tested so a missing early return is visible without a DOM.
 */

export interface OverlayChordState {
  introOpen: boolean;
  namePromptOpen: boolean;
  paletteOpen: boolean;
  hotlistOpen: boolean;
  historyOpen: boolean;
  locationsOpen: boolean;
}

/** True when workspace chords must not reach the resolver. */
export function shouldSuppressChords(state: OverlayChordState): boolean {
  return (
    state.introOpen ||
    state.namePromptOpen ||
    state.paletteOpen ||
    state.hotlistOpen ||
    state.historyOpen ||
    state.locationsOpen
  );
}
