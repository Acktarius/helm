import { describe, expect, it, vi } from "vitest";

import {
  activateContextMenuCommand,
  deriveKeyboardContextMenuIntent,
  openContextMenuAfterCursorPlacement,
  type ContextMenuIntent,
} from "./contextMenuOrchestration";

const intent: ContextMenuIntent = {
  side: "right",
  tab: 42,
  index: 8,
  anchor: { x: 120, y: 80 },
  origin: {} as HTMLElement,
};

describe("context menu orchestration", () => {
  it("publishes only after pointer routing lands and identity is still current", async () => {
    const order: string[] = [];
    const placeCursor = vi.fn(async () => {
      order.push("place");
      return true;
    });
    const publishOpen = vi.fn(() => order.push("publish"));

    await openContextMenuAfterCursorPlacement(intent, {
      placeCursor,
      isCurrent: ({ side, tab }) => side === "right" && tab === 42,
      publishOpen,
    });

    expect(order).toEqual(["place", "publish"]);
    expect(placeCursor).toHaveBeenCalledWith("right", 8);
    expect(publishOpen).toHaveBeenCalledWith(intent);
  });

  it.each([
    { placed: false, current: true },
    { placed: true, current: false },
  ])("refuses a failed or stale open: %o", async ({ placed, current }) => {
    const publishOpen = vi.fn();
    await openContextMenuAfterCursorPlacement(intent, {
      placeCursor: async () => placed,
      isCurrent: () => current,
      publishOpen,
    });
    expect(publishOpen).not.toHaveBeenCalled();
  });

  it("uses the core cursor and the rendered active row for Shift+F10", () => {
    const row = { getBoundingClientRect: () => ({ left: 14, bottom: 61 }) } as HTMLElement;
    const result = deriveKeyboardContextMenuIntent({
      side: "left",
      tab: 7,
      windowOffset: 20,
      renderedRowCount: 5,
      cursorIndex: 23,
      origin: {} as HTMLElement,
      rowForIndex: (index) => (index === 23 ? row : null),
    });

    expect(result).toMatchObject({
      side: "left",
      tab: 7,
      index: 23,
      anchor: { x: 14, y: 61 },
    });
  });

  it.each([null, 19, 25])("refuses an unavailable cursor target: %s", (cursorIndex) => {
    expect(
      deriveKeyboardContextMenuIntent({
        side: "left",
        tab: 7,
        windowOffset: 20,
        renderedRowCount: 5,
        cursorIndex,
        origin: {} as HTMLElement,
        rowForIndex: () => null,
      }),
    ).toBeNull();
  });

  it("closes before dispatch and refuses a stale pane or tab", async () => {
    const order: string[] = [];
    const route = vi.fn(async () => {
      order.push("route");
    });

    await expect(
      activateContextMenuCommand(intent, "view.open", {
        close: () => order.push("close"),
        isCurrent: () => true,
        route,
      }),
    ).resolves.toBe(true);
    expect(order).toEqual(["close", "route"]);
    expect(route).toHaveBeenCalledWith("view.open");

    order.length = 0;
    route.mockClear();
    await expect(
      activateContextMenuCommand(intent, "view.open", {
        close: () => order.push("close"),
        isCurrent: ({ side, tab }) => side === "right" && tab === 99,
        route,
      }),
    ).resolves.toBe(false);
    expect(order).toEqual(["close"]);
    expect(route).not.toHaveBeenCalled();
  });
});
