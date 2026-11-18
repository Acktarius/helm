import type { FileSource, PaneSide, WindowResult } from "../generated/api";
const readers = new Map<PaneSide, () => FileSource | null>();
const initialReads = new Map<PaneSide, () => boolean>();
/** Scalar identity only; names/paths always come from core's coherent export. */
export function registerFileSource(side: PaneSide, read: () => FileSource | null, initialReading: () => boolean = () => false): () => void {
  readers.set(side, read);
  initialReads.set(side, initialReading);
  return () => { if (readers.get(side) === read) { readers.delete(side); initialReads.delete(side); } };
}
export function renderedFileSource(side: PaneSide): FileSource | null {
  if (paneInitialReading(side)) return null;
  return readers.get(side)?.() ?? null;
}
export function paneInitialReading(side: PaneSide): boolean {
  return initialReads.get(side)?.() ?? false;
}
/**
 * The source a pane reports for the listing it renders now: a fed pane's
 * find window (its hits' full paths), or — once Close results published the
 * folder again — that folder's own listing. Core refuses a source that no
 * longer matches what the tab shows.
 */
export function fileSourceOf(pane: PaneSide, tab: number, window: WindowResult | null): FileSource | null {
  return window == null ? null : { pane, tab, source_id: window.source_id ?? 0, generation: window.generation, fallback_index: null };
}
