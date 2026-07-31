import { describe, expect, it } from "vitest";

import { isCursorOrSelectionOnly } from "./refreshClass";

describe("workspace refresh class", () => {
  it("treats cursor and selection chords as light refreshes", () => {
    expect(isCursorOrSelectionOnly("cursor.down")).toBe(true);
    expect(isCursorOrSelectionOnly("cursor.page_up")).toBe(true);
    expect(isCursorOrSelectionOnly("select.toggle")).toBe(true);
    expect(isCursorOrSelectionOnly("select.all")).toBe(true);
  });

  it("still requires a full workspace reload for path and file ops", () => {
    expect(isCursorOrSelectionOnly("nav.parent")).toBe(false);
    expect(isCursorOrSelectionOnly("nav.enter")).toBe(false);
    expect(isCursorOrSelectionOnly("panel.switch")).toBe(false);
    expect(isCursorOrSelectionOnly("file.mkdir")).toBe(false);
  });
});
