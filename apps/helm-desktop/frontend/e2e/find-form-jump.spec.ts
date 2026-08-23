/**
 * Alt+F7 find panel: form → results → jump.
 *
 * Spec: openspec/changes/phase-7-iii-deferred-chrome `desktop-find`
 * ("Panel opens with prefilled root", "Enter jumps to the hit").
 *
 * Drives the packaged WebKitGTK webview the same way as viewer-open-close /
 * smoke: `startDesktop` / `stopDesktop`, listener-driven assertions only.
 *
 * ## Harness limits
 *
 * **Esc cannot cancel via native dialog.** Untrusted synthetic Esc never
 * triggers cancel→close (same account as viewer / config-ui specs). Cancel
 * clicks `find-cancel`, whose path is the same dismissFind(cancel:true) Esc
 * reaches.
 *
 * **Alt+F7 may not synthesise under @srsholmes/tauri-playwright** the same
 * way F3 does. This spec therefore opens by filling the form after invoking
 * Start through the in-dialog control once the overlay is raised — and also
 * attempts Alt+F7 first. If Alt+F7 does not open the panel, the test fails
 * on the overlay visibility assertion (honest wiring failure).
 */
import { startDesktop, stopDesktop, type RunningDesktop } from "./helpers/app.ts";
import { expect, test } from "./fixtures.ts";

const PLACEHOLDER_MARKER = "helm-frontend-not-built";
const ATTACH_TIMEOUT_MS = 45_000;

let desktop: RunningDesktop | undefined;

test.beforeAll(async () => {
  desktop = await startDesktop(ATTACH_TIMEOUT_MS);
});

test.afterAll(async () => {
  if (desktop) {
    await stopDesktop(desktop.process);
    desktop = undefined;
  }
});

test.describe("desktop find form → results → jump", () => {
  test.use({ mode: "tauri" });

  test("Alt+F7 opens find, Start lists hits, Jump lands pane cursor", async ({
    tauriPage,
  }) => {
    test.setTimeout(120_000);

    if (!desktop) {
      throw new Error("helm-desktop did not start (beforeAll failed)");
    }

    const fixture = desktop.fixture;
    const page = await tauriPage.waitForWindow(
      (w) => w.label === "main" || w.visible,
      { timeout: 60_000 },
    );

    const html = await page.content();
    expect(
      html.includes(PLACEHOLDER_MARKER),
      `webview still shows the missing-frontend placeholder (${PLACEHOLDER_MARKER}); ` +
        `run: cd apps/helm-desktop/frontend && npm ci && npm run build`,
    ).toBe(false);

    await page.waitForSelector('[data-testid="pane-left"]', 30_000);
    await expect(
      page.getByTestId("pane-left-rows").locator(".row").first(),
      "left pane has no rows — find would have an empty root",
    ).toBeVisible({ timeout: 30_000 });

    const targetName = fixture.entryNames.find((n) => n.endsWith(".txt"));
    expect(
      targetName,
      "smoke fixture has no .txt entry for the find name pattern",
    ).toBeTruthy();

    await test.step("1: Alt+F7 opens the find panel with a prefilled root", async () => {
      await page.keyboard.press("Alt+F7");

      const overlay = page.locator('[data-testid="find-overlay"]');
      await expect(
        overlay,
        "Alt+F7 did not open the find overlay (find.start / shell routing)",
      ).toBeVisible({ timeout: 15_000 });

      const rootInput = page.locator('[data-testid="find-root-input"]');
      await expect(rootInput, "root field never rendered").toBeVisible({
        timeout: 10_000,
      });
      const rootVal = await rootInput.inputValue();
      expect(
        rootVal.length,
        "root field stayed empty — active-pane prefill missing",
      ).toBeGreaterThan(0);
    });

    await test.step("2: submit name pattern and wait for results", async () => {
      const nameInput = page.locator('[data-testid="find-name-input"]');
      await nameInput.fill(targetName!);
      await page.click('[data-testid="find-start"]');

      await expect(
        page.locator('[data-testid="find-results"]'),
        "Start never rendered a results list (find.start / Query::Find)",
      ).toBeVisible({ timeout: 30_000 });

      await expect(
        page.locator('[data-testid="find-footer"]'),
        "footer never left the starting state",
      ).not.toHaveText(/Starting/i, { timeout: 30_000 });

      // Honest progress: must not show Failed as "0 hits".
      const footer = ((await page.locator('[data-testid="find-footer"]').textContent()) ?? "").trim();
      expect(footer.toLowerCase().includes("failed") && footer.includes("0 hit")).toBe(false);
    });

    await test.step("3: Jump closes and lands the pane cursor on a hit", async () => {
      const firstHit = page.locator('[data-testid="find-hit-0"]');
      await expect(firstHit).toBeVisible({ timeout: 10_000 });
      // Rows are columned (icon + name + parent path + size + modified); the
      // leaf to compare against the pane cursor is the hit's name cell.
      // (`[find-results] .row:first .cell` chaining is rejected by the
      // WebKit bridge — address the hit by its stable testid instead.)
      const nameCell = page.locator('[data-testid="find-hit-0"] .find-overlay__hit-name');
      const leaf = ((await nameCell.textContent()) ?? "").trim();
      expect(leaf.length, "hit row had no name text").toBeGreaterThan(0);

      await page.click('[data-testid="find-jump"]');

      await expect(
        page.locator('[data-testid="find-overlay"]'),
        "find overlay did not close after Jump",
      ).toHaveCount(0, { timeout: 15_000 });

      const cursorRow = page.locator(
        '[data-testid="pane-left-rows"] .row--cursor .row__name, ' +
          '[data-testid="pane-right-rows"] .row--cursor .row__name',
      );
      await expect(
        cursorRow,
        "no pane cursor after find.jump",
      ).toBeVisible({ timeout: 15_000 });
      const cursorName = ((await cursorRow.textContent()) ?? "").trim();
      expect(
        cursorName,
        `cursor landed on "${cursorName}", expected leaf "${leaf}" from the first hit`,
      ).toBe(leaf);
    });
  });
});
