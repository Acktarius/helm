import { expect, it } from "vitest";
import { filenameSearchInput } from "./quickSearchInput";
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
