import { readFileSync } from "node:fs";

import { describe, expect, it } from "vitest";

const config = JSON.parse(
  readFileSync(new URL("../../tauri.conf.json", import.meta.url), "utf8"),
) as { app: { windows: Array<Record<string, unknown>> } };

const mainWindow = config.app.windows.find((w) => w.label === "main");

/**
 * The desktop window has a floor, and the floor has reasons.
 *
 * The window was `resizable: true` with no minimum at all, so it could be
 * dragged to any width. Task 3.4's width sweep measured what happens below
 * ~456px: the pane breadcrumbs stop fitting and the DOCUMENT overflows
 * horizontally — `scrollWidth 456 > clientWidth 420`, worsening as the window
 * narrows (438 > 384, 426 > 360). The toolbar itself is clean at every stage,
 * so this is the pane chrome's floor, not the shell's.
 *
 * Rather than redesign breadcrumb truncation inside a shell change, the window
 * gets a minimum above that floor. The numbers below are measured, not chosen:
 * each assertion carries the measurement it clears, so moving one without the
 * other fails here.
 */
describe("the desktop window cannot be resized below what the shell can render", () => {
  it("declares both a minimum width and a minimum height", () => {
    expect(mainWindow, "tauri.conf.json has no window labelled main").toBeDefined();
    expect(mainWindow!.minWidth, "the main window has no minWidth").toBeTypeOf("number");
    expect(mainWindow!.minHeight, "the main window has no minHeight").toBeTypeOf("number");
  });

  it("keeps the minimum width above the measured horizontal-overflow floor", () => {
    // 456px is the widest document `scrollWidth` recorded below the floor.
    // Anything at or under it ships a window a user can drag into horizontal
    // scrolling.
    //
    // Cited from `evidence/workspace-shell-redesign/narrow-width-floor.md`,
    // a STATIC record, not from `supplemental.json`. That distinction is the
    // point: this minimum makes the widths that produced the number
    // unreachable, so the sweep now records them as `measured: false` and the
    // JSON key is empty. An earlier version of this comment cited that key as
    // though it held the figure — a citation to an empty object, caught by the
    // round-2 final review. A measurement that cannot be retaken has to live
    // somewhere that does not get regenerated.
    const MEASURED_OVERFLOW_FLOOR_PX = 456;
    expect(mainWindow!.minWidth as number).toBeGreaterThan(MEASURED_OVERFLOW_FLOOR_PX);
  });

  it("keeps the minimum height above the shell's own chrome plus a usable listing", () => {
    // The shell's fixed vertical chrome, at the 720px minimum width:
    //
    //   toolbar 31 + tab strip 32 + path strip 31 + column header 24
    //   + pane footer 26 + activity 25 + shortcut bar 36 + status bar 24 = 229
    //
    // Read from the PRODUCT's own measurements, not from a mock — and not all
    // from one file. Six terms come from `regions.json` →
    // `daylight.geometry[*].liveHeight`. The TOOLBAR's 31 is not there:
    // `regions.json` records 32 (measured at 1280px), and 31 is its height at
    // the 720px minimum with labels hidden, from `supplemental.json` →
    // `toolbarWidthStages["720px"].height`. The status bar is derived from the
    // same file's band layout (`shortcuts` ends at y=776 in an 800px
    // viewport). At 1280px the sum is 230.
    //
    // This number was wrong twice, both times from measuring a standalone HTML
    // mock of the rows: first 211 with the activity band at 26, then 211 again
    // with the activity term fixed but path strip, column header and status
    // bar still carrying the mock's values. A window that only fits chrome is
    // not a file manager, so the floor also has to buy some rows.
    const CHROME_PX = 229;
    const ROW_PX = 27; // --row-height at the default density
    const USABLE_ROWS = 8;
    expect(mainWindow!.minHeight as number).toBeGreaterThanOrEqual(CHROME_PX + ROW_PX * USABLE_ROWS);
  });

  it("stays below the smallest viewport the acceptance matrix requires", () => {
    // VISUAL-CONTRACT.md's acceptance matrix names 1024x768 as a supported
    // client viewport. A minimum at or above it would make a required target
    // unreachable.
    expect(mainWindow!.minWidth as number).toBeLessThan(1024);
    expect(mainWindow!.minHeight as number).toBeLessThan(768);
  });

  it("keeps the window resizable — the floor is a floor, not a fixed size", () => {
    expect(mainWindow!.resizable).toBe(true);
    expect(mainWindow!.minWidth as number).toBeLessThan(mainWindow!.width as number);
    expect(mainWindow!.minHeight as number).toBeLessThan(mainWindow!.height as number);
  });
});
