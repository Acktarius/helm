import { expect, it } from "vitest";
import { filenameSearchInput, quickFilterSeedInput } from "./quickSearchInput";
const key = (value: string, extra = {}) => ({ key: value, ctrlKey: false, altKey: false, ...extra });

it("uses plain typing by default and restricts alternative modes", () => {
  expect(filenameSearchInput(key("č"), "typing", false)).toEqual({ action: "text", text: "č" });
  expect(filenameSearchInput(key("b", { ctrlKey: true }), "typing", false)).toBeNull();
  expect(filenameSearchInput(key("b"), "ctrl_alt", false)).toBeNull();
  expect(filenameSearchInput(key("b", { ctrlKey: true, altKey: true }), "ctrl_alt", false)).toEqual({ action: "text", text: "b" });
  expect(filenameSearchInput(key("b"), "off", false)).toBeNull();
});
it("leaves editable controls and text composition in charge", () => {
  for (const extra of [{ isComposing: true }, { keyCode: 229 }, { target: { tagName: "INPUT" } }, { target: { isContentEditable: true } }]) {
    expect(filenameSearchInput(key("b", extra), "typing", false)).toBeNull();
  }
  expect(filenameSearchInput(key("Dead"), "typing", false)).toBeNull();
});
it("edits or cycles only an existing search", () => {
  expect(filenameSearchInput(key("Backspace"), "typing", false)).toBeNull();
  expect(filenameSearchInput(key("Backspace"), "typing", true)).toEqual({ action: "backspace" });
  expect(filenameSearchInput(key("Escape"), "typing", true)).toEqual({ action: "clear" });
  expect(filenameSearchInput(key("ArrowDown", { ctrlKey: true }), "typing", true)).toEqual({ action: "next" });
});
it("seeds Quick Filter on Right Alt or Ctrl+Alt typing including AltGr-mapped European letters", () => {
  // Windows AltGr (Ctrl+Alt) plain letter and QWERTZ y/z preservation
  expect(quickFilterSeedInput(key("h", { ctrlKey: true, altKey: true, code: "KeyH" }), true)).toBe("h");
  expect(quickFilterSeedInput(key("z", { ctrlKey: true, altKey: true, code: "KeyY" }), true)).toBe("z");
  // Slovenian AltGr-mapped letters fall back to the physical letter key
  expect(quickFilterSeedInput(key("[", { ctrlKey: true, altKey: true, code: "KeyF" }), true)).toBe("f");
  expect(quickFilterSeedInput(key("Đ", { ctrlKey: true, altKey: true, code: "KeyD" }), true)).toBe("d");
  expect(quickFilterSeedInput(key("€", { ctrlKey: true, altKey: true, code: "KeyE" }), true)).toBe("e");
  expect(quickFilterSeedInput(key("|", { ctrlKey: true, altKey: true, code: "KeyW" }), true)).toBe("w");
  // US keyboard Right Alt without Ctrl
  expect(quickFilterSeedInput(key("h", { altKey: true, code: "KeyH" }), true)).toBe("h");
  // Windows Chromium AltGraph quirk: ctrlKey and altKey are cleared while AltGraph modifier state is true
  const altGraph = { getModifierState: (name: string) => name === "AltGraph" };
  expect(quickFilterSeedInput(key("t", { code: "KeyT", ...altGraph }), true)).toBe("t");
  expect(quickFilterSeedInput(key("[", { code: "KeyF", ...altGraph }), true)).toBe("f");
  expect(quickFilterSeedInput(key("t", { code: "KeyT", ...altGraph }), false)).toBe("t");
  // AltGraph must never fall through into plain-typing Jump-to
  expect(filenameSearchInput(key("t", { code: "KeyT", ...altGraph }), "typing", false)).toBeNull();
  // Left Alt alone, plain typing, modifier keys, and editable targets do not seed Quick Filter
  expect(quickFilterSeedInput(key("h", { altKey: true, code: "KeyH" }), false)).toBeNull();
  expect(quickFilterSeedInput(key("h", { code: "KeyH" }), false)).toBeNull();
  expect(quickFilterSeedInput(key("AltGraph", { ctrlKey: true, altKey: true, code: "AltRight" }), true)).toBeNull();
  expect(quickFilterSeedInput(key("h", { ctrlKey: true, altKey: true, target: { tagName: "INPUT" } }), true)).toBeNull();
});
