import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const source = readFileSync(new URL("./FilePanel.tsx", import.meta.url), "utf8");

describe("FilePanel native drag source wiring", () => {
  it("starts a row drag with its coherent rendered identity and no file data", () => {
    expect(source).toContain('import { HELM_DRAG_MIME, type DragSource } from "./dragDrop"');
    expect(source).toContain("onDragStart: (source: DragSource) => void");
    expect(source).toContain("onDragEnd: () => void");
    expect(source).toContain("draggable=\"true\"");
    expect(source).toContain("const generation = window_()?.generation");
    expect(source).toContain("if (generation == null || event.dataTransfer == null)");
    expect(source).toContain("event.dataTransfer.effectAllowed = \"copyMove\"");
    expect(source).toContain('event.dataTransfer.setData(HELM_DRAG_MIME, "1")');
    expect(source).toContain("props.onDragStart({");
    expect(source).toContain("pane: props.side");
    expect(source).toContain("tab: props.tab");
    expect(source).toContain("index: entry().index");
    expect(source).toContain("generation");
    expect(source).toContain("onDragEnd={() => props.onDragEnd()}");

    expect(source).not.toMatch(/setData\([^,]+,\s*entry\(\)\.row\.(?:name|path)/);
  });
});
