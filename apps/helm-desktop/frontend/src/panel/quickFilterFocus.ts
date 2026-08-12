import type { PaneSide } from "../generated/api";

type FocusTarget = { focus: () => void };
type Getter = () => FocusTarget | undefined;
const inputs: Partial<Record<PaneSide, Getter>> = {};

export function registerQuickFilter(side: PaneSide, get: Getter): () => void {
  inputs[side] = get;
  return () => { if (inputs[side] === get) delete inputs[side]; };
}

export function focusQuickFilter(side: PaneSide): boolean {
  const target = inputs[side]?.();
  if (target == null) return false;
  target.focus();
  return true;
}
