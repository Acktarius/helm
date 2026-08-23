import { describe, expect, it } from "vitest";

import {
  previewDisplayIndex,
  reconcilePreview,
  stepPreview,
  type CursorPreview,
} from "./cursorPreview";

const display = (preview: CursorPreview | null) => previewDisplayIndex(preview);

describe("the optimistic cursor preview", () => {
  it("steps from the authoritative index when no preview is showing", () => {
    expect(display(stepPreview(null, 40, 1_000, 1))).toBe(41);
    expect(display(stepPreview(null, 40, 1_000, -1))).toBe(39);
  });

  it("chains steps from the previewed index, not the stale authoritative one", () => {
    // Three presses landed while core answered none: each step continues
    // from where the display is, which is what makes held keys glide.
    let preview: CursorPreview | null = null;
    preview = stepPreview(preview, 40, 1_000, 1);
    expect(display(preview)).toBe(41);
    preview = stepPreview(preview, 40, 1_000, 1);
    expect(display(preview)).toBe(42);
    preview = stepPreview(preview, 40, 1_000, -1);
    expect(display(preview)).toBe(41);
  });

  it("clamps at both listing ends", () => {
    expect(stepPreview(null, 0, 100, -1)).toBeNull();
    expect(display(stepPreview(stepPreview(null, 1, 100, -1), 1, 100, -1))).toBe(0);
    expect(display(stepPreview(null, 98, 100, 1))).toBe(99);
    const parked = stepPreview(null, 98, 100, 1);
    // Stepping past the edge changes nothing — same object, no re-render.
    expect(stepPreview(parked, 98, 100, 1)).toBe(parked);
  });

  it("stays inert without an authoritative anchor", () => {
    expect(stepPreview(null, null, 1_000, 1)).toBeNull();
    expect(stepPreview(null, undefined, 1_000, -1)).toBeNull();
  });

  it("stays inert in an empty listing", () => {
    expect(stepPreview(null, 0, 0, 1)).toBeNull();
  });

  it("keeps gliding while stale in-flight windows land behind the preview", () => {
    // The burst bug: hold Down from 43. Presses outrun round trips, so
    // every landed window still carries the PREVIOUS press's cursor. The
    // display must never move backward while those confirmations drain.
    let preview: CursorPreview | null = null;
    preview = stepPreview(preview, 43, 240, 1); // press → display 44
    preview = stepPreview(preview, 43, 240, 1); // press → display 45
    expect(display(preview)).toBe(45);

    // Window for press #1 lands: cursor 44. That confirms progress — it
    // must NOT clear the preview and snap the display back to 44.
    preview = reconcilePreview(preview!, 44);
    expect(display(preview)).toBe(45);

    preview = stepPreview(preview, 44, 240, 1); // press → display 46
    preview = reconcilePreview(preview!, 45); // window for press #2
    expect(display(preview)).toBe(46);

    // Final window catches up: preview fully confirmed, truth takes over.
    preview = reconcilePreview(preview!, 46);
    expect(preview).toBeNull();
  });

  it("ignores a window that predates the whole chain", () => {
    // A refetch issued before the first press can land mid-burst still
    // carrying the anchor index. It confirms nothing and refutes nothing.
    const preview = stepPreview(null, 43, 240, 1)!;
    expect(reconcilePreview(preview, 43)).toBe(preview);
  });

  it("re-reconciling an already-consumed confirmation changes nothing", () => {
    // The reconcile effect re-runs after consuming a landing; the same
    // authoritative index must then read as the chain's new anchor.
    let preview: CursorPreview | null = stepPreview(null, 43, 240, 1);
    preview = stepPreview(preview, 43, 240, 1); // expecting 44 then 45
    preview = reconcilePreview(preview!, 44);
    expect(reconcilePreview(preview!, 44)).toBe(preview);
    expect(display(preview)).toBe(45);
  });

  it("yields to any cursor move the chain did not predict", () => {
    // A click, a sort, a filter — another mover landed the cursor
    // somewhere the chain never promised. Authoritative truth wins.
    const preview = stepPreview(null, 43, 240, 1)!;
    expect(reconcilePreview(preview, 7)).toBeNull();
  });

  it("drains a reversed chain in dispatch order", () => {
    // Down, Down, Up queued before any answer: landings 44, 45, 44 must
    // each consume exactly one prediction, ending fully confirmed.
    let preview: CursorPreview | null = null;
    preview = stepPreview(preview, 43, 240, 1);
    preview = stepPreview(preview, 43, 240, 1);
    preview = stepPreview(preview, 43, 240, -1);
    expect(display(preview)).toBe(44);
    preview = reconcilePreview(preview!, 44);
    expect(display(preview)).toBe(44);
    preview = reconcilePreview(preview!, 45);
    expect(display(preview)).toBe(44);
    expect(reconcilePreview(preview!, 44)).toBeNull();
  });
});
