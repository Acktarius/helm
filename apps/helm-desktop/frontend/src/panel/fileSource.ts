import type { FileSource, PaneSide } from "../generated/api";
const readers = new Map<PaneSide, () => FileSource | null>();
/** Scalar identity only; names/paths always come from core's coherent export. */
export function registerFileSource(side: PaneSide, read: () => FileSource | null): () => void {
  readers.set(side, read);
  return () => { if (readers.get(side) === read) readers.delete(side); };
}
export function renderedFileSource(side: PaneSide): FileSource | null {
  return readers.get(side)?.() ?? null;
}
