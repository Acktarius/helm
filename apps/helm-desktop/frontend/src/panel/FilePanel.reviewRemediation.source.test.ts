import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const source = readFileSync(new URL("./FilePanel.tsx", import.meta.url), "utf8");

describe("FilePanel reviewed exact-window and virtual-list wiring", () => {
  it("replaces the bootstrap total with current WindowResult total everywhere geometry is decided", () => {
    expect(source).toContain("const listingTotal = () => window_()?.total ?? props.total;");
    expect(source).toContain("needsRefetch(viewport, listingTotal(), held())");
    expect(source).toContain("windowFor(viewport, listingTotal())");
    expect(source).toContain(
      "scrollTopToRevealCursor(cursorIndex, viewport, listingTotal(), decision.direction)",
    );
    expect(source).toContain("height: `${listingTotal() * rowHeight()}px`");
  });

  it("ties filtered empty copy to the committed chrome filter", () => {
    expect(source).toContain("panelEmptyCopy(chrome()?.filter ?? null)");
    expect(source).toContain("{emptyCopy().title}");
    expect(source).toContain("{emptyCopy().hint}");
  });

  it("wires the container-focused listbox to only mounted virtual cursor options", () => {
    expect(source).toContain('aria-multiselectable="true"');
    expect(source).toContain("aria-activedescendant={activeRowOptionId(props.side, placed())}");
    expect(source).toContain("id={virtualOptionMetadata(props.side, entry(), listingTotal()).id}");
    expect(source).toContain("aria-posinset={virtualOptionMetadata(props.side, entry(), listingTotal()).posInSet}");
    expect(source).toContain("aria-setsize={virtualOptionMetadata(props.side, entry(), listingTotal()).setSize}");
  });
});
