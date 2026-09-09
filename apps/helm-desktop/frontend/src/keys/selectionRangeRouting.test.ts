import { describe, expect, it } from "vitest";

import { claimsNativeDefault } from "./keyboardRoute";
import { isPageCommand } from "../panel/viewports";

describe("keyboard range routing", () => {
  it("treats Shift and Ctrl+Shift range page commands as page-sized", () => {
    expect(isPageCommand("select.range_page_up")).toBe(true);
    expect(isPageCommand("select.range_page_down")).toBe(true);
    expect(isPageCommand("cursor.page_up")).toBe(true);
    expect(isPageCommand("cursor.page_down")).toBe(true);
    expect(isPageCommand("select.range_down")).toBe(false);
    expect(isPageCommand("cursor.down")).toBe(false);
  });

  it("claims native defaults for pane Shift and Ctrl+Shift nav keys", () => {
    for (const key of ["ArrowUp", "ArrowDown", "PageUp", "PageDown", "Home", "End"]) {
      expect(
        claimsNativeDefault({
          key,
          ctrlKey: false,
          shiftKey: true,
          altKey: false,
        }),
      ).toBe(true);
      expect(
        claimsNativeDefault({
          key,
          ctrlKey: true,
          shiftKey: true,
          altKey: false,
        }),
      ).toBe(true);
    }
  });

  it("still claims unmodified nav keys and Ctrl+C/X/V", () => {
    expect(
      claimsNativeDefault({
        key: "ArrowDown",
        ctrlKey: false,
        shiftKey: false,
        altKey: false,
      }),
    ).toBe(true);
    for (const key of ["c", "x", "v"]) {
      expect(
        claimsNativeDefault({
          key,
          ctrlKey: true,
          shiftKey: false,
          altKey: false,
        }),
      ).toBe(true);
    }
  });

  it("does not claim Shift+letter or Alt+nav, so editors keep those keys", () => {
    expect(
      claimsNativeDefault({
        key: "Home",
        ctrlKey: false,
        shiftKey: true,
        altKey: false,
      }),
    ).toBe(true);
    expect(
      claimsNativeDefault({
        key: "a",
        ctrlKey: false,
        shiftKey: true,
        altKey: false,
      }),
    ).toBe(false);
    expect(
      claimsNativeDefault({
        key: "ArrowDown",
        ctrlKey: false,
        shiftKey: false,
        altKey: true,
      }),
    ).toBe(false);
  });
});
