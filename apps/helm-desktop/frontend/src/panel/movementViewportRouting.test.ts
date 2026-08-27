import { describe, expect, it, vi } from "vitest";

import {
  executedPaneTab,
  registerPageRows,
  registerPageScroller,
  scrollExecutedPageViewport,
} from "./viewports";

describe("executed page-command viewport routing", () => {
  it("selects the resolved pane tab for the post-execute refresh", () => {
    const workspace = {
      active_side: "left" as const,
      left: { active_tab: 11 },
      right: { active_tab: 29 },
    };

    expect(executedPaneTab(workspace, "right")).toBe(29);
    expect(executedPaneTab(workspace, undefined)).toBe(11);
  });

  it("scrolls the resolved pane by the rows core actually executed", () => {
    const left = vi.fn();
    const right = vi.fn();
    const unregisterLeft = registerPageScroller("left", left);
    const unregisterRight = registerPageScroller("right", right);
    try {
      expect(scrollExecutedPageViewport("cursor.page_down", "right", "left", 7)).toBe(
        true,
      );
      expect(left).not.toHaveBeenCalled();
      expect(right).toHaveBeenCalledWith(7, 1);
    } finally {
      unregisterLeft();
      unregisterRight();
    }
  });

  it("measures the resolved pane when the executed outcome has no row count", () => {
    const left = vi.fn();
    const right = vi.fn();
    const unregisterLeftRows = registerPageRows("left", () => 3);
    const unregisterRightRows = registerPageRows("right", () => 11);
    const unregisterLeft = registerPageScroller("left", left);
    const unregisterRight = registerPageScroller("right", right);
    try {
      expect(scrollExecutedPageViewport("cursor.page_up", "right", "left")).toBe(true);
      expect(left).not.toHaveBeenCalled();
      expect(right).toHaveBeenCalledWith(11, -1);
    } finally {
      unregisterLeftRows();
      unregisterRightRows();
      unregisterLeft();
      unregisterRight();
    }
  });

  it("falls back to the active pane and ignores non-page commands", () => {
    const left = vi.fn();
    const unregisterRows = registerPageRows("left", () => 5);
    const unregister = registerPageScroller("left", left);
    try {
      expect(scrollExecutedPageViewport("cursor.down", "right", "left", 1)).toBe(false);
      expect(scrollExecutedPageViewport("cursor.page_down", undefined, "left")).toBe(true);
      expect(left).toHaveBeenCalledOnce();
      expect(left).toHaveBeenCalledWith(5, 1);
    } finally {
      unregisterRows();
      unregister();
    }
  });
});
