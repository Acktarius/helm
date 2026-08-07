/**
 * Find panel failure state on a bad root — Failed ≠ "0 hits".
 *
 * Spec: openspec/changes/phase-7-iii-deferred-chrome `desktop-find`
 * ("Failure is not an empty result").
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

test.describe("desktop find failed-root honesty", () => {
  test.use({ mode: "tauri" });

  test("bad root shows Failed, not zero hits", async ({ tauriPage }) => {
    test.setTimeout(120_000);

    if (!desktop) {
      throw new Error("helm-desktop did not start (beforeAll failed)");
    }

    const page = await tauriPage.waitForWindow(
      (w) => w.label === "main" || w.visible,
      { timeout: 60_000 },
    );

    const html = await page.content();
    expect(html.includes(PLACEHOLDER_MARKER)).toBe(false);

    await page.waitForSelector('[data-testid="pane-left"]', 30_000);

    await page.keyboard.press("Alt+F7");
    await expect(page.locator('[data-testid="find-overlay"]')).toBeVisible({
      timeout: 15_000,
    });

    const badRoot = "/helm-find-no-such-root-xyzzy";
    await page.locator('[data-testid="find-root-input"]').fill(badRoot);
    await page.locator('[data-testid="find-name-input"]').fill("*.txt");
    await page.click('[data-testid="find-start"]');

    const footer = page.locator('[data-testid="find-footer"]');
    await expect(footer, "footer never showed Failed for a bad root").toContainText(
      /Failed/i,
      { timeout: 30_000 },
    );

    const footerText = ((await footer.textContent()) ?? "").trim();
    expect(
      footerText,
      `Failed footer collapsed to a zero-hits message: "${footerText}"`,
    ).not.toMatch(/^Complete · 0 hits$/i);
    expect(footerText.toLowerCase()).toContain("failed");

    // Error alert (when present) must also not read as empty success.
    const err = page.locator('[data-testid="find-error"]');
    if ((await err.count()) > 0) {
      const errText = ((await err.textContent()) ?? "").trim();
      expect(errText.toLowerCase()).toContain("failed");
      expect(errText).not.toBe("0 hits");
    }
  });
});
