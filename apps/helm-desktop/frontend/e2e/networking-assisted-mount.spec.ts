/**
 * Assisted SMB mount through the packaged Tauri webview. Discovery is the
 * deterministic networking fixture; no LAN service is contacted.
 */
import { createSmokeFixture } from "./helpers/fixture.ts";
import {
  startDesktopWithFixture,
  stopDesktop,
  type RunningDesktop,
} from "./helpers/app.ts";
import { expect, test } from "./fixtures.ts";

const ASSISTED_HOST = "assist-nas.local";
const SHARE = "Team Files";
const EXPECTED_URL = "smb://assist-nas.local/Team%20Files";

let desktop: RunningDesktop | undefined;

test.beforeAll(async () => {
  const fixture = await createSmokeFixture();
  desktop = await startDesktopWithFixture(fixture, 45_000, {
    HELM_UI_AUTORUN: "networking",
    HELM_NETWORKING_PLAYWRIGHT: "1",
  });
});

test.afterAll(async () => {
  if (desktop) {
    await stopDesktop(desktop.process);
    desktop = undefined;
  }
});

test.describe("networking assisted SMB mount", () => {
  test.use({ mode: "tauri" });

  test("discovered row previews, copies, and opens through the real dialog", async ({
    tauriPage,
  }) => {
    test.setTimeout(120_000);
    if (!desktop) throw new Error("helm-desktop did not start");

    const page = await tauriPage.waitForWindow(
      (window) => window.label === "main" || window.visible,
      { timeout: 60_000 },
    );
    await page.waitForSelector('[data-testid="pane-left"]', 30_000);

    await page.keyboard.press("Alt+F1");
    const locations = page.locator('[data-testid="locations-overlay"]');
    await expect(locations).toBeVisible();
    await expect(locations).toContainText("No discovered services found.");

    await page.evaluate(
      'window.__TAURI_INTERNALS__.invoke("release_networking_discovery")',
    );

    const assistedRow = locations
      .locator('[role="option"]')
      .filter({ hasText: ASSISTED_HOST });
    await expect(assistedRow).toBeVisible({ timeout: 20_000 });
    await assistedRow.click();

    const dialog = page.locator('[data-testid="smb-mount-overlay"]');
    await expect(dialog).toBeVisible();
    const inputs = dialog.locator("input");
    await expect(inputs).toHaveCount(2);
    const host = page.locator('[data-testid="smb-mount-host"]');
    await expect(host).toHaveValue(ASSISTED_HOST);
    await expect(host).toHaveAttribute("readonly", "");
    const share = page.locator('[data-testid="smb-mount-share"]');
    await expect(share).toBeFocused();
    await expect(share).toHaveAttribute("required", "");

    await share.fill(SHARE);
    await expect(share).toHaveValue(SHARE);
    await page.locator('[data-testid="smb-mount-preview"]').click();
    await expect(page.locator('[data-testid="smb-mount-plan"]')).toBeVisible();
    await expect(page.locator('[data-testid="smb-mount-url"]')).toHaveText(
      EXPECTED_URL,
    );
    const command = await page.locator('[data-testid="smb-mount-command"]').innerText();
    expect(command.trim()).not.toBe("");

    await page.locator('[data-testid="smb-mount-copy"]').click();
    await expect(dialog).toContainText("Command copied.");
    await page.locator('[data-testid="smb-mount-open"]').click();
    await expect(dialog).toContainText("System file manager opened.");
    await expect(dialog).toBeVisible();
    await expect(page.locator('[data-testid="smb-mount-url"]')).toHaveText(
      EXPECTED_URL,
    );
  });
});
