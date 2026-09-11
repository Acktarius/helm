import type {FileSource, FileDestination, ProviderKind} from "../generated/api";
import {HELM_DRAG_MIME, type DragSource, type DropRequest} from "./dragDrop";
interface Dependencies {
  native: (source: FileSource, kind: ProviderKind, x: number, y: number) => boolean;
  start: (source: DragSource) => void;
  /** A press became a drag (once per gesture, before it starts): the pointer has left the row it was on. */
  began?: () => void;
  over: (request: DropRequest) => unknown;
  /** The pointer is no longer over the captured destination (another folder, no target, or the source pane). */
  leave?: (pane: FileDestination["pane"]) => void;
  drop: (request: DropRequest) => void;
  cancel: () => void;
}
/** Pointer down stores scalars only. Export begins at the drag threshold. */
export class PointerDrag {
  #gesture: {source: FileSource; kind: ProviderKind; x: number; y: number; active: boolean; native: boolean; target: FileDestination | null} | null = null;
  constructor(private readonly deps: Dependencies) {}
  get tracking(): boolean { return this.#gesture != null; }
  down(source: FileSource, kind: ProviderKind, x: number, y: number): void {
    this.#gesture = {source, kind, x, y, active: false, native: false, target: null};
  }
  move(x: number, y: number, pressed: boolean, shift: boolean, ctrl: boolean, target: FileDestination | null): boolean {
    const gesture = this.#gesture;
    if (gesture == null) return false;
    if (!pressed) { this.cancel(); return false; }
    if (!gesture.active) {
      if (Math.hypot(x - gesture.x, y - gesture.y) < 6) return false;
      gesture.active = true;
      this.deps.began?.();
      gesture.native = this.deps.native(gesture.source, gesture.kind, x, y);
      if (!gesture.native) this.deps.start({pane: gesture.source.pane, tab: gesture.source.tab,
        index: gesture.source.fallback_index ?? 0, generation: gesture.source.generation});
    }
    if (!gesture.native) {
      const valid = target != null && target.pane !== gesture.source.pane;
      if (valid) gesture.target ??= {...target};
      if (valid && sameTarget(gesture.target, target)) this.deps.over(request(target, shift, ctrl));
      // Feedback must not outlive the target it named: the synthetic parent, the
      // source pane and a navigated pane all resolve to no drop here.
      else if (gesture.target != null) this.deps.leave?.(gesture.target.pane);
    }
    return true;
  }
  /** Escape cancels an in-flight internal gesture. A native gesture's own
   * cancellation is the native adapter's business, not this one's. */
  key(name: string): boolean {
    const gesture = this.#gesture;
    if (name !== "Escape" || gesture == null || !gesture.active || gesture.native) return false;
    this.cancel();
    return true;
  }
  up(shift: boolean, ctrl: boolean, target: FileDestination | null): boolean {
    const gesture = this.#gesture;
    this.#gesture = null;
    if (gesture == null || !gesture.active) return false;
    if (!gesture.native) {
      if (sameTarget(gesture.target, target)) this.deps.drop(request(target!, shift, ctrl));
      else this.deps.cancel();
    }
    return true;
  }
  cancel(): void { if (this.#gesture?.active && !this.#gesture.native) this.deps.cancel(); this.#gesture = null; }
}
function sameTarget(a: FileDestination | null, b: FileDestination | null): boolean {
  return a != null && b != null && a.pane === b.pane && a.tab === b.tab && a.path === b.path;
}
function request(target: FileDestination, shiftKey: boolean, ctrlKey: boolean): DropRequest {
  return {pane: target.pane, tab: target.tab, types: [HELM_DRAG_MIME], shiftKey, ctrlKey, destination: target};
}
