/**
 * Ctrl+M multi-rename dialog: live preview, collision gate, apply+undo.
 *
 * Spec: openspec/changes/phase-7-iii-deferred-chrome `desktop-multi-rename`.
 *
 * Drives the packaged WebKitGTK webview the same way as find / viewer specs:
 * `startDesktop` / `stopDesktop`, listener-driven assertions only.
 *
 * ## Harness limits
 *
 * **Ctrl+M may not synthesise under @srsholmes/tauri-playwright.** This spec
 * attempts Ctrl+M first; if the overlay does not open, the visibility
 * assertion fails honestly (wiring failure). Collision and apply/undo steps
 * drive the in-dialog controls once the overlay is up.
 *
 * Live GUI may BLOCK on this host — specs are authored regardless.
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

test.describe("desktop multi-rename preview / apply / undo", () => {
  test.use({ mode: "tauri" });

  test("Ctrl+M opens dialog; rule edit refreshes preview; collision blocks apply", async ({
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
      "left pane has no rows — multi-rename needs a selection",
    ).toBeVisible({ timeout: 30_000 });

    // Select every .txt entry so preview has ≥2 rows (discriminating pair).
    const txtNames = fixture.entryNames.filter((n) => n.endsWith(".txt"));
    expect(
      txtNames.length,
      "smoke fixture needs ≥2 .txt entries for multi-rename",
    ).toBeGreaterThanOrEqual(2);

    await test.step("1: select .txt files then Ctrl+M opens multi-rename", async () => {
      // Plus on each .txt row — keyboard select.pattern may be flaky under
      // synthetic chords; clicking the selection affordance is more honest.
      for (const name of txtNames) {
        const row = page
          .locator('[data-testid="pane-left-rows"] .row')
          .filter({ hasText: name })
          .first();
        await row.click();
        await page.keyboard.press("Insert");
      }

      await page.keyboard.press("Control+m");

      const overlay = page.locator('[data-testid="multi-rename-overlay"]');
      await expect(
        overlay,
        "Ctrl+M did not open the multi-rename overlay (preview / shell routing)",
      ).toBeVisible({ timeout: 15_000 });
    });

    await test.step("2: editing replace refreshes before→after preview rows", async () => {
      const search = page.locator('[data-testid="multi-rename-search"]');
      const replace = page.locator('[data-testid="multi-rename-replace"]');
      await search.fill(".txt");
      await replace.fill(".bak");

      const rows = page.locator('[data-testid="multi-rename-rows"] .shell-overlay__row');
      await expect(
        rows.first(),
        "preview never rendered rows after rule edit",
      ).toBeVisible({ timeout: 15_000 });

      const after0 = page.locator('[data-testid="multi-rename-after-0"]');
      await expect(after0).toBeVisible({ timeout: 10_000 });
      const afterText = ((await after0.textContent()) ?? "").trim();
      expect(
        afterText.endsWith(".bak"),
        `expected destination to end with .bak after replace edit, got ${afterText}`,
      ).toBe(true);
    });

    await test.step("3: collision (two sources → same dest) disables Apply", async () => {
      // alpha.txt + beta.txt with search "alpha" → "beta" both land on beta.txt.
      await page.locator('[data-testid="multi-rename-search"]').fill("alpha");
      await page.locator('[data-testid="multi-rename-replace"]').fill("beta");
      await page.locator('[data-testid="multi-rename-counter-step"]').fill("1");

      const apply = page.locator('[data-testid="multi-rename-apply"]');
      await expect(
        apply,
        "Apply should stay disabled while preview has collisions",
      ).toBeDisabled({ timeout: 15_000 });

      const reason = page.locator('[data-testid="multi-rename-apply-reason"]');
      await expect(reason).toBeVisible({ timeout: 10_000 });
      const reasonText = ((await reason.textContent()) ?? "").toLowerCase();
      expect(reasonText.includes("collision")).toBe(true);

      const statuses = page.locator(
        '[data-testid="multi-rename-rows"] [data-status="collision"]',
      );
      await expect(
        statuses.first(),
        "at least one preview row should show collision status",
      ).toBeVisible({ timeout: 10_000 });
    });
  });

  test("clean preview apply + undo round-trip restores names", async ({
    tauriPage,
  }) => {
    test.setTimeout(180_000);

    if (!desktop) {
      throw new Error("helm-desktop did not start (beforeAll failed)");
    }

    const fixture = desktop.fixture;
    const page = await tauriPage.waitForWindow(
      (w) => w.label === "main" || w.visible,
      { timeout: 60_000 },
    );

    await page.waitForSelector('[data-testid="pane-left"]', 30_000);

    const txtNames = fixture.entryNames.filter((n) => n.endsWith(".txt"));
    expect(txtNames.length).toBeGreaterThanOrEqual(2);
    const expectedRenamed = txtNames.map((n) => n.replace(/\.txt$/, ".bak"));
    // Discriminating: renamed destinations differ from originals and each other.
    expect(expectedRenamed[0]).not.toBe(txtNames[0]);
    expect(new Set(expectedRenamed).size).toBe(expectedRenamed.length);

    await test.step("1: open multi-rename over selected .txt files", async () => {
      for (const name of txtNames) {
        const row = page
          .locator('[data-testid="pane-left-rows"] .row')
          .filter({ hasText: name })
          .first();
        await row.click();
        await page.keyboard.press("Insert");
      }
      await page.keyboard.press("Control+m");
      await expect(
        page.locator('[data-testid="multi-rename-overlay"]'),
      ).toBeVisible({ timeout: 15_000 });
    });

    await test.step("2: apply clean .txt → .bak rename", async () => {
      await page.locator('[data-testid="multi-rename-search"]').fill(".txt");
      await page.locator('[data-testid="multi-rename-replace"]').fill(".bak");
      await page.locator('[data-testid="multi-rename-counter-step"]').fill("1");

      const apply = page.locator('[data-testid="multi-rename-apply"]');
      await expect(apply).toBeEnabled({ timeout: 15_000 });
      await apply.click();

      // Wait until Undo becomes available (apply job completed).
      const undo = page.locator('[data-testid="multi-rename-undo"]');
      await expect(
        undo,
        "Undo never enabled — apply job may not have completed",
      ).toBeEnabled({ timeout: 60_000 });
    });

    await test.step("3: listing shows renamed basenames", async () => {
      // Close dialog so the pane listing is visible / refreshed.
      await page.locator('[data-testid="multi-rename-close"]').click();
      await expect(
        page.locator('[data-testid="multi-rename-overlay"]'),
      ).toBeHidden({ timeout: 10_000 });

      for (const name of expectedRenamed) {
        await expect(
          page
            .locator('[data-testid="pane-left-rows"] .row__name')
            .filter({ hasText: name })
            .first(),
          `renamed entry ${name} missing from listing after apply`,
        ).toBeVisible({ timeout: 30_000 });
      }
      for (const name of txtNames) {
        await expect(
          page
            .locator('[data-testid="pane-left-rows"] .row__name')
            .filter({ hasText: name })
            .first(),
          `original ${name} still listed after apply`,
        ).toHaveCount(0);
      }
    });

    await test.step("4: reopen, undo, listing restores originals", async () => {
      await page.keyboard.press("Control+m");
      await expect(
        page.locator('[data-testid="multi-rename-overlay"]'),
      ).toBeVisible({ timeout: 15_000 });

      const undo = page.locator('[data-testid="multi-rename-undo"]');
      // Slot may still be armed from the prior apply if we closed without undoing.
      if (await undo.isEnabled()) {
        await undo.click();
        await expect(undo).toBeDisabled({ timeout: 60_000 });
      }

      await page.locator('[data-testid="multi-rename-close"]').click();
      await expect(
        page.locator('[data-testid="multi-rename-overlay"]'),
      ).toBeHidden({ timeout: 10_000 });

      for (const name of txtNames) {
        await expect(
          page
            .locator('[data-testid="pane-left-rows"] .row__name')
            .filter({ hasText: name })
            .first(),
          `original ${name} missing after undo`,
        ).toBeVisible({ timeout: 30_000 });
      }
    });
  });
});
