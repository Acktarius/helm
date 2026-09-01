/** Unified manual SFTP and discovered SMB flow in the packaged Tauri webview. */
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
const MANUAL_ADDRESS = "sftp://e2e-user@manual-e2e.local:2202/incoming";
const MANUAL_NICKNAME = "E2E Manual SFTP";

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

test.describe("add network location", () => {
  test.use({ mode: "tauri" });

  test("manual SFTP saves and discovered SMB previews and opens", async ({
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

    await page.locator('[data-testid="add-network-location-action"]').click();
    const manualDialog = page.locator('[data-testid="add-network-location-overlay"]');
    await expect(manualDialog).toBeVisible();
    await expect(page.locator('[data-testid="network-location-type"]')).toHaveValue("sftp");
    await expect(manualDialog.locator('input[type="password"]')).toHaveCount(0);
    await page.locator('[data-testid="network-location-address"]').fill(MANUAL_ADDRESS);
    await page.locator('[data-testid="network-location-fill-fields"]').click();
    await expect(page.locator('[data-testid="network-location-host"]')).toHaveValue(
      "manual-e2e.local",
    );
    await expect(page.locator('[data-testid="network-location-port"]')).toHaveValue("2202");
    await expect(page.locator('[data-testid="network-location-username"]')).toHaveValue(
      "e2e-user",
    );
    await expect(page.locator('[data-testid="network-location-remote-root"]')).toHaveValue(
      "/incoming",
    );
    await page.locator('[data-testid="network-location-nickname"]').fill(MANUAL_NICKNAME);
    await page.locator('[data-testid="network-location-auto-reconnect"]').check();
    await page.locator('[data-testid="network-location-sftp-save"]').click();
    let queried: { Connections: Array<Record<string, unknown>> } = { Connections: [] };
    await expect.poll(async () => {
      queried = await page.evaluate(
        'window.__TAURI_INTERNALS__.invoke("run_query", { query: "Connections" })',
      ) as { Connections: Array<Record<string, unknown>> };
      return queried.Connections.length;
    }, { timeout: 15_000 }).toBe(1);
    await expect(manualDialog).toHaveCount(0);

    expect(queried.Connections).toHaveLength(1);
    expect(queried.Connections[0]).toMatchObject({
      nickname: MANUAL_NICKNAME,
      kind: "sftp",
      host: "manual-e2e.local",
      port: 2202,
      username: "e2e-user",
      remote_root: "/incoming",
      auto_reconnect: true,
      connected: false,
      credential_present: false,
    });

    await page.keyboard.press("Alt+F1");
    await expect(locations).toBeVisible();

    await page.evaluate(
      'window.__TAURI_INTERNALS__.invoke("release_networking_discovery")',
    );

    const assistedRow = locations
      .locator('[role="option"]')
      .filter({ hasText: ASSISTED_HOST });
    await expect(assistedRow).toBeVisible({ timeout: 20_000 });
    await assistedRow.click();

    const dialog = page.locator('[data-testid="add-network-location-overlay"]');
    await expect(dialog).toBeVisible();
    await expect(page.locator('[data-testid="network-location-type"]')).toHaveValue("smb");
    const inputs = dialog.locator("input");
    await expect(inputs).toHaveCount(3);
    await expect(dialog.locator('input[type="password"]')).toHaveCount(0);
    const host = page.locator('[data-testid="network-location-host"]');
    await expect(host).toHaveValue(ASSISTED_HOST);
    await expect(host).not.toHaveAttribute("readonly", "");
    const share = page.locator('[data-testid="network-location-share"]');
    await expect(share).toBeFocused();
    await expect(share).toHaveAttribute("required", "");

    await share.fill(SHARE);
    await expect(share).toHaveValue(SHARE);
    await page.locator('[data-testid="network-location-smb-preview"]').click();
    await expect(page.locator('[data-testid="network-location-smb-plan"]')).toBeVisible();
    await expect(page.locator('[data-testid="network-location-smb-url"]')).toHaveText(
      EXPECTED_URL,
    );
    const command = await page
      .locator('[data-testid="network-location-smb-command"]')
      .innerText();
    expect(command.trim()).not.toBe("");

    await page.locator('[data-testid="network-location-smb-copy"]').click();
    await expect(dialog).toContainText("Command copied.");
    await page.locator('[data-testid="network-location-smb-open"]').click();
    await expect(dialog).toContainText("System file manager opened.");
    await expect(dialog).toBeVisible();
    await expect(page.locator('[data-testid="network-location-smb-url"]')).toHaveText(
      EXPECTED_URL,
    );
  });
});
