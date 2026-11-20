/** @vitest-environment jsdom */
/**
 * UX-01 (2026-11-20 desktop audit): starting a search disables the form, and
 * WebView2 drops the focused name field to the page body. Plain keys then
 * reached nothing. Focus must stay inside Find — on the results once shown.
 */
import { afterEach, expect, it } from "vitest";

import { byTestId, clickTestId, mountFind, settle, typeInto, unmountAll } from "./findOverlayHarness";

afterEach(() => unmountAll());

it("keeps focus inside Find after a search starts with focus dropped to the body", async () => {
  mountFind({ hits: [{ path: "/search/a.txt" }], activePanePath: "/search" });
  await settle();
  await typeInto("find-name-input", "txt");
  // What a disabled focused field does in the real webview.
  (document.activeElement as HTMLElement | null)?.blur();
  expect(document.activeElement).toBe(document.body);
  await clickTestId("find-start");
  await settle();
  const overlay = byTestId("find-overlay");
  expect(document.activeElement).not.toBe(document.body);
  expect(overlay.contains(document.activeElement)).toBe(true);
  expect(document.activeElement).toBe(byTestId("find-results"));
});
