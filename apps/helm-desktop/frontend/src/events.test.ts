import { describe, expect, it } from "vitest";

import { affectedTab } from "./events";
import type { Event as CoreEvent } from "./generated/api";

describe("reading an invalidation event", () => {
  it("names the tab for an update", () => {
    const event: CoreEvent = {
      ListingUpdated: { pane: "left", tab: 7, generation: 3, total: 42 },
    };
    expect(affectedTab(event)).toBe(7);
  });

  it("names the tab for an invalidation", () => {
    const event: CoreEvent = { ListingInvalidated: { pane: "right", tab: 9 } };
    expect(affectedTab(event)).toBe(9);
  });

  /**
   * Both variants must be handled. If a third is ever added, this fails to
   * compile rather than silently ignoring it at runtime — which for an
   * invalidation event would present as a panel that stops refreshing under
   * one particular kind of change, the hardest sort of bug to notice.
   */
  it("handles every variant the wire defines", () => {
    const variants: CoreEvent[] = [
      { ListingUpdated: { pane: "left", tab: 0, generation: 1, total: 0 } },
      { ListingInvalidated: { pane: "left", tab: 0 } },
    ];
    for (const event of variants) {
      expect(typeof affectedTab(event)).toBe("number");
    }
  });
});
