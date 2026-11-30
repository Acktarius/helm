/** Run the native Windows fixture against the exact freshly built Helm binary. */
import { spawn } from "node:child_process";
import { copyFile, realpath, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { setTimeout as wait } from "node:timers/promises";
import { chromium, expect } from "@playwright/test";
import { createSmokeFixture } from "./helpers/fixture.ts";

if (process.platform !== "win32" || !process.env.HELM_DESKTOP_BIN) {
  throw new Error("Set HELM_DESKTOP_BIN to the native Windows desktop executable");
}
const binary = await realpath(process.env.HELM_DESKTOP_BIN);
const fixture = await createSmokeFixture();
const { root, isolation } = fixture;
await writeFile(join(root, "rich.md"),
  "# Rendered fixture\n\n**NEEDLE 42**\n\nNEEDLE 81\n\n"
  + "<script>alert(1)</script>\n\n"
  + "![Image alt text](https://preview.invalid/image.png)\n");
const header = Array.from({ length: 12 }, (_, i) => `Field${i + 1}`).join(",");
const record = ["row", ...Array.from({ length: 11 }, (_, i) => `cell${i + 2}-1234567890`)];
await writeFile(join(root, "rich.csv"), `${header}\n${(record.join(",") + "\n").repeat(19999)}final,${record.slice(1).join(",")}\n`);
await copyFile(
  new URL("../../../../crates/helm-core/tests/fixtures/pdf/pages.pdf", import.meta.url),
  join(root, "rich.pdf"),
);
await writeFile(join(root, "retarget.txt"), "New quick view target\n");
const listener = createServer();
await new Promise((done, reject) => listener.once("error", reject).listen(0, "127.0.0.1", done));
const { port } = listener.address();
await new Promise((done) => listener.close(done));

const processUnderTest = spawn(binary, [root], {
  windowsHide: true,
  stdio: "ignore",
  env: {
    ...process.env,
    HELM_SETTINGS_FILE: fixture.settingsFile,
    HELM_SESSION_FILE: join(isolation, "session.toml"),
    HELM_QUEUE_DIR: join(isolation, "queue"),
    HELM_HOTLIST_FILE: join(isolation, "hotlist.toml"),
    HELM_CONNECTIONS_FILE: join(isolation, "connections.toml"),
    HELM_SAVED_SEARCHES_FILE: join(isolation, "saved-searches.json"),
    HELM_FOLDER_SUGGESTIONS_FILE: join(isolation, "folder-suggestions.toml"),
    WEBVIEW2_USER_DATA_FOLDER: join(isolation, "webview"),
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}`,
  },
});

let browser;
try {
  const endpoint = `http://127.0.0.1:${port}`;
  for (let attempt = 0; attempt < 60 && !browser; attempt++) {
    try {
      browser = await chromium.connectOverCDP(endpoint, { timeout: 1000 });
    } catch {
      if (processUnderTest.exitCode !== null) throw new Error("Helm exited before WebView2 attached");
      await wait(500);
    }
  }
  if (!browser) throw new Error("WebView2 did not publish its debugging endpoint");
  const context = browser.contexts()[0];
  const page = context.pages()[0] ?? await context.waitForEvent("page");
  page.setDefaultTimeout(20_000);
  const network = [];
  page.on("request", (request) => network.push(request.url()));
  const select = (name) => page.getByTestId("pane-left-rows").locator(`.row[aria-label=${JSON.stringify(name)}]`).click();
  const viewerBody = page.getByTestId("viewer-scroller");
  const search = page.getByTestId("viewer-search-input");
  async function open(name) {
    await select(name);
    await page.keyboard.press("F3");
    await expect(page.getByTestId("viewer-overlay")).toBeVisible();
  }
  async function close() {
    await page.getByTestId("viewer-close").click();
    await expect(page.getByTestId("viewer-overlay")).toBeHidden();
  }

  await open("rich.md");
  await expect(page.getByTestId("viewer-markdown").getByRole("heading", { name: "Rendered fixture" })).toBeVisible();
  await expect(page.getByTestId("viewer-markdown").locator("script,img")).toHaveCount(0);
  await page.getByTestId("viewer-mode-text").click();
  await expect(viewerBody).toContainText("# Rendered fixture");
  await viewerBody.press("Control+f");
  await page.getByTestId("viewer-search-regex").check();
  await search.fill("(");
  await search.press("Enter");
  await expect(page.locator('[data-error-kind="InvalidViewerRegex"]')).toBeVisible();
  await search.fill(String.raw`NEEDLE \d+`);
  await search.press("Enter");
  await expect(page.locator(".file-preview__match--active").filter({ hasText: "NEEDLE 42" })).toBeVisible();
  await search.press("Enter");
  await expect(page.locator(".file-preview__match--active").filter({ hasText: "NEEDLE 81" })).toBeVisible();
  await close();

  await open("rich.csv");
  await expect(page.getByTestId("viewer-table").getByText("Field1", { exact: true })).toBeVisible();
  await page.locator('[aria-label="Table navigation"] input').fill("20000");
  await page.locator('[aria-label="Table navigation"]').getByRole("button", { name: "Go" }).click();
  await expect(page.getByTestId("viewer-table").getByText("final", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Next columns" }).click();
  await expect(page.getByTestId("viewer-table").getByText("Field9", { exact: true })).toBeVisible();
  await close();

  await open("rich.pdf");
  const center = () => page.locator("[data-preview-body] canvas").evaluate((canvas) => {
    return [...canvas.getContext("2d").getImageData(canvas.width / 2, canvas.height / 2, 1, 1).data];
  });
  await expect.poll(center).toEqual([255, 0, 0, 255]);
  await viewerBody.press("Control+f");
  await expect(search).toBeVisible();
  await expect(page.getByTestId("viewer-search-regex")).not.toBeChecked();
  const pdfMarker = "%PDF-1.4";
  await search.fill(pdfMarker);
  await search.press("Enter");
  await expect(viewerBody.locator("mark.file-preview__match--active")
    .getByText(pdfMarker, { exact: true })).toBeVisible();
  await page.getByTestId("viewer-mode-auto").click();
  await expect(search).toBeHidden();
  await expect.poll(center).toEqual([255, 0, 0, 255]);
  await page.getByRole("button", { name: "Next page" }).click();
  await expect.poll(center).toEqual([0, 0, 255, 255]);
  await expect(page.getByText("Page 2 of 2", { exact: true })).toBeVisible();
  await close();

  await select("rich.md");
  await page.keyboard.press("Control+q");
  await expect(page.getByTestId("quick-view-markdown").getByText("Rendered fixture")).toBeVisible();
  await page.getByRole("group", { name: "Quick view mode" }).getByRole("button", { name: "Text" }).click();
  await expect(page.getByTestId("quick-view-scroller")).toContainText("# Rendered fixture");
  await page.keyboard.press("Control+Shift+f");
  await expect(page.getByTestId("quick-view-search-regex")).toBeVisible();
  await select("rich.pdf");
  await select("retarget.txt");
  await expect(page.getByTestId("quick-view-scroller")).toContainText("New quick view target");
  await expect(page.getByTestId("quick-view").locator("canvas")).toHaveCount(0);
  expect(network.some((url) => url.startsWith("https://preview.invalid"))).toBe(false);
  console.log("Windows WebView2 viewer product checks passed");
} finally {
  await browser?.close();
  if (processUnderTest.exitCode === null) processUnderTest.kill();
  const resolved = await realpath(isolation);
  if (dirname(resolved) === await realpath(resolve(tmpdir())) && basename(resolved).startsWith("helm-pw-iso-")) {
    await rm(resolved, { recursive: true, force: true, maxRetries: 8, retryDelay: 150 });
  }
}
