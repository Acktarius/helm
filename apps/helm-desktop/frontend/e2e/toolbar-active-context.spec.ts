import { stat } from "node:fs/promises";
import { join, resolve } from "node:path";

import { startDesktopWithFixture, stopDesktop, type RunningDesktop } from "./helpers/app.ts";
import { createLivePaneChromeFixture, type LivePaneChromeFixture } from "./helpers/fixture.ts";
import { expect, test } from "./fixtures.ts";

/**
 * The product assertion behind desktop-shell's "Toolbar action follows active
 * context" scenario, and the thing deferral `02-2-toolbar-routing` was opened
 * to owe.
 *
 * The toolbar is one global strip above two panes. Nothing in its markup says
 * which pane it acts on — that is resolved at click time from core's active
 * side (`toolbar/toolbarActivation.ts`, `toolbarPaneDispatch.ts`). The unit
 * tests around that resolution mock the dispatch, so they prove the model
 * picks a side; they cannot prove the command lands in that side's directory.
 *
 * This does. The two panes are pointed at DIFFERENT directories first — right
 * inside `nested-place`, left still at the root — so "created in the active
 * pane" and "created in the other pane" are distinguishable on disk. A toolbar
 * that resolved the wrong pane, or that captured a pane at render time instead
 * of at click time, creates the directory one level up and fails here.
 *
 * The assertion is the created directory's real path, read off the filesystem
 * after the round trip through the name prompt and the core command. It is not
 * a DOM assertion and it cannot pass against a stub.
 */

const PLACEHOLDER_MARKER = "helm-frontend-not-built";
const ASSERT_TIMEOUT_MS = 20_000;
const WINDOW_TIMEOUT_MS = 60_000;

let desktop: RunningDesktop | undefined;
let fixture: LivePaneChromeFixture | undefined;

test.beforeAll(async () => {
  const selectedBinary = process.env.HELM_DESKTOP_BIN;
  if (!selectedBinary) throw new Error("HELM_DESKTOP_BIN must select the exact release binary");
  fixture = await createLivePaneChromeFixture();
  desktop = await startDesktopWithFixture(fixture);
  expect(resolve(desktop.binary)).toBe(resolve(selectedBinary));
});

test.afterAll(async () => {
  if (desktop) await stopDesktop(desktop.process);
  desktop = undefined;
});

async function isDirectory(path: string): Promise<boolean> {
  try {
    return (await stat(path)).isDirectory();
  } catch {
    return false;
  }
}

test.describe("toolbar actions follow the active pane in the real product", () => {
  test.describe.configure({ mode: "serial" });
  test.use({ mode: "tauri" });

  test("New folder creates the directory in the focused pane, not the other one", async ({
    tauriPage,
  }) => {
    test.setTimeout(180_000);
    if (!desktop || !fixture) throw new Error("helm-desktop fixture did not start");

    const page = await tauriPage.waitForWindow(
      (window) => window.label === "main" || window.visible,
      { timeout: WINDOW_TIMEOUT_MS },
    );
    expect((await page.content()).includes(PLACEHOLDER_MARKER)).toBe(false);
    await page.waitForSelector('[data-testid="pane-left"]', 30_000);

    const rightRow = (name: string) =>
      page
        .getByTestId("pane-right-rows")
        .locator(`.row[aria-label=${JSON.stringify(name)}]`)
        .first();

    // Focus the RIGHT pane and take it somewhere the left pane is not.
    // One dblclick, not a click then a dblclick — the pair lands as a triple
    // click and the navigation never fires.
    await expect(rightRow("nested-place")).toBeVisible({ timeout: ASSERT_TIMEOUT_MS });
    await rightRow("nested-place").dblclick();
    await expect(
      page.locator('.pane[data-side="right"] [data-testid="pane-right-breadcrumbs"]'),
      "the right pane must be inside nested-place before the toolbar acts",
    ).toContainText("nested-place", { timeout: ASSERT_TIMEOUT_MS });
    await expect(
      page.locator('.pane[data-side="left"] [data-testid="pane-left-breadcrumbs"]'),
      "the left pane must NOT have followed — the two paths are what makes this test meaningful",
    ).not.toContainText("nested-place", { timeout: ASSERT_TIMEOUT_MS });
    await expect(
      page.locator('.pane[data-side="right"]'),
      "the right pane must be the active one when the toolbar is clicked",
    ).toHaveAttribute("data-active", "true", { timeout: ASSERT_TIMEOUT_MS });

    // A name this fixture cannot already contain, so a pass cannot come from
    // something that was already on disk.
    const created = `toolbar-made-${Date.now().toString(36)}`;

    await page.getByTestId("toolbar-file-mkdir").click();
    const prompt = page.locator('.name-prompt[role="dialog"]');
    await expect(prompt, "the toolbar must open the shared name prompt").toBeVisible({
      timeout: ASSERT_TIMEOUT_MS,
    });
    await prompt.locator(".name-prompt__input").fill(created);
    await prompt.locator(".name-prompt__btn--primary").click();
    await expect(prompt).toHaveCount(0, { timeout: ASSERT_TIMEOUT_MS });

    // The assertion that matters: the real path on disk.
    const inActivePane = join(fixture.nestedDir, created);
    const inOtherPane = join(fixture.root, created);

    await expect
      .poll(() => isDirectory(inActivePane), {
        message: `New folder must create ${created} in the focused right pane (${fixture.nestedDir})`,
        timeout: ASSERT_TIMEOUT_MS,
      })
      .toBe(true);
    expect(
      await isDirectory(inOtherPane),
      `New folder must NOT create ${created} in the unfocused left pane (${fixture.root})`,
    ).toBe(false);

    // And the focused pane shows it, so the side effect is visible where it
    // happened rather than only true on disk.
    await expect(rightRow(created)).toBeVisible({ timeout: ASSERT_TIMEOUT_MS });
  });

  /**
   * The mirror, and the reason this file discriminates at all.
   *
   * `file.mkdir` does NOT travel with a pane: `dispatchToolbarCommand`
   * (`toolbar/toolbarPaneDispatch.ts`) special-cases only `panel.drive_menu`
   * and sends everything else through `routeShellActivation(id)`, which
   * carries no argument — core resolves the active side itself. So breaking
   * the frontend's `resolveActiveSide` does not move this command, and a
   * single-direction test would pass no matter which pane core picked, as long
   * as the two panes' paths happened to line up with the assertion.
   *
   * Running the same click from the OTHER pane fixes that: the two cases
   * assert opposite destinations from identical UI, so any implementation that
   * ignores the active side — hardcoded, captured at render, or reading a
   * stale snapshot — fails one of them.
   */
  test("the same button follows the left pane when the left pane is focused", async ({
    tauriPage,
  }) => {
    test.setTimeout(180_000);
    if (!desktop || !fixture) throw new Error("helm-desktop fixture did not start");

    const page = await tauriPage.waitForWindow(
      (window) => window.label === "main" || window.visible,
      { timeout: WINDOW_TIMEOUT_MS },
    );
    await page.waitForSelector('[data-testid="pane-left"]', 30_000);

    const leftRow = (name: string) =>
      page
        .getByTestId("pane-left-rows")
        .locator(`.row[aria-label=${JSON.stringify(name)}]`)
        .first();

    // The right pane is still inside `nested-place` from the previous test
    // (serial mode). Focus the LEFT pane, which is still at the root.
    await leftRow("amber-small.txt").click();
    await expect(
      page.locator('.pane[data-side="left"]'),
      "the left pane must be the active one for this direction",
    ).toHaveAttribute("data-active", "true", { timeout: ASSERT_TIMEOUT_MS });

    const created = `toolbar-made-left-${Date.now().toString(36)}`;

    await page.getByTestId("toolbar-file-mkdir").click();
    const prompt = page.locator('.name-prompt[role="dialog"]');
    await expect(prompt).toBeVisible({ timeout: ASSERT_TIMEOUT_MS });
    await prompt.locator(".name-prompt__input").fill(created);
    await prompt.locator(".name-prompt__btn--primary").click();
    await expect(prompt).toHaveCount(0, { timeout: ASSERT_TIMEOUT_MS });

    await expect
      .poll(() => isDirectory(join(fixture!.root, created)), {
        message: `New folder must create ${created} in the focused left pane (${fixture.root})`,
        timeout: ASSERT_TIMEOUT_MS,
      })
      .toBe(true);
    expect(
      await isDirectory(join(fixture.nestedDir, created)),
      `New folder must NOT create ${created} in the unfocused right pane (${fixture.nestedDir})`,
    ).toBe(false);
  });
});
