// Run from the worktree root on Windows after building the release desktop.
// Set HELM_DESKTOP_BIN to test a different release executable.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { createServer } from "node:net";
import { dirname, join, resolve } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { fileURLToPath } from "node:url";

const bin = resolve(process.env.HELM_DESKTOP_BIN ?? "S:/cargo-tgt/context-menu-keeps-marks/release/helm-desktop.exe");
const require = createRequire(resolve("apps/helm-desktop/frontend/package.json"));
const scratchParent = dirname(fileURLToPath(import.meta.url));
const names = ["alpha", "bravo", "charlie", "delta"].map((name) => name + ".txt");
const marked = names.slice(0, 2);
const unmarked = names[2];
const timeout = 10_000;

async function freePort() {
  const server = createServer().listen(0, "127.0.0.1");
  await once(server, "listening");
  const { port } = server.address();
  await new Promise((done, reject) => server.close((error) => error ? reject(error) : done()));
  return port;
}

function powershell(command, env = process.env) {
  return execFileSync("powershell.exe", [
    "-NoProfile", "-NonInteractive", "-Command",
    "$ErrorActionPreference = 'Stop'; [Console]::OutputEncoding = [System.Text.Encoding]::UTF8; " + command,
  ], { env, encoding: "utf8", windowsHide: true, timeout });
}

const clipboardApi = "Add-Type -Namespace HelmAcceptance -Name Clipboard -MemberDefinition " +
  "'[DllImport(\"user32.dll\")] public static extern uint GetClipboardSequenceNumber();'; ";
const clipboardSequence = "[HelmAcceptance.Clipboard]::GetClipboardSequenceNumber()";

function currentClipboardSequence() {
  const sequence = powershell(clipboardApi + clipboardSequence).trim();
  assert.match(sequence, /^\d+$/, "Could not read the Windows clipboard sequence");
  return sequence;
}

function readNewClipboard(previousSequence) {
  // Checking the sequence number does not open the clipboard. Reading its
  // contents while the app is still preparing the write can lock it out.
  return powershell(clipboardApi +
    "$deadline = [DateTime]::UtcNow.AddSeconds(5); " +
    "while (" + clipboardSequence + " -eq " + previousSequence + ") { " +
    "if ([DateTime]::UtcNow -ge $deadline) { throw 'Copy Path did not publish new clipboard data' }; " +
    "Start-Sleep -Milliseconds 50 }; " +
    "Start-Sleep -Milliseconds 100; [Console]::Write([string](Get-Clipboard -Raw))")
    .replaceAll("\r\n", "\n");
}

async function clickAtCenter(page, locator, button = "left") {
  await locator.waitFor({ state: "visible" });
  const box = await locator.boundingBox();
  assert.ok(box, "Target has no bounding box");
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2, { button });
}

async function assertHealthy(page) {
  const { body, alerts } = await page.evaluate(() => ({
    body: document.body.innerText,
    alerts: [...document.querySelectorAll('.statusbar__error, .shell-overlay__error, [role="alert"], [role="alertdialog"]')]
      .filter((node) => node.getClientRects().length > 0)
      .map((node) => node.innerText.trim())
      .filter((message) => message && message !== "Copied to clipboard."),
  }));
  assert.deepEqual(alerts, [], "Visible error banners or status");
  assert.doesNotMatch(body, /nothing is selected|nothing chosen|failed to copy|scope (?:is )?stale/i);
}

async function connect(chromium, port, child) {
  const origin = "http://127.0.0.1:" + port;
  const deadline = Date.now() + 30_000;
  let lastError;
  while (Date.now() < deadline && child.exitCode === null) {
    try {
      return await chromium.connectOverCDP(origin, { timeout: 1_000 });
    } catch (error) {
      lastError = error.message;
      await delay(250);
    }
  }
  throw new Error("CDP unavailable. Helm exit code: " + child.exitCode + ". " + lastError);
}

function killTree(pid) {
  const output = execFileSync("taskkill.exe", ["/PID", String(pid), "/T", "/F"], {
    encoding: "utf8", windowsHide: true, timeout,
  });
  console.log(output.trim());
}

async function stopDesktop(child, exited, browser, profile) {
  try {
    if (child?.pid != null && child.exitCode === null && child.signalCode === null) {
      killTree(child.pid);
      await exited;
    }
  } finally {
    await browser?.close();
    // Cover a WebView process left behind if Helm exited before taskkill.
    if (child?.pid != null) {
      const survivors = () => powershell(
        "Get-CimInstance Win32_Process -Filter \"Name = 'msedgewebview2.exe'\" | " +
        "Where-Object { $_.CommandLine -and $_.CommandLine.Contains($env:HELM_TEST_WEBVIEW_PROFILE) } | " +
        "Select-Object -ExpandProperty ProcessId",
        { ...process.env, HELM_TEST_WEBVIEW_PROFILE: profile },
      ).trim();
      const remaining = survivors();
      if (remaining) {
        // A root kill can take several candidates down together.
        for (const pid of remaining.split(/\s+/)) {
          if (survivors().split(/\s+/).includes(pid)) killTree(pid);
        }
        assert.equal(survivors(), "", "Isolated WebView2 processes still running");
      }
    }
  }
}

async function drive(page, fixture) {
  const pane = page.getByTestId("pane-left-rows");
  const row = (name) => pane.getByRole("option", { name, exact: true });
  const menu = page.getByTestId("context-menu");
  const copyPath = menu.getByRole("menuitem", { name: "Copy Path", exact: true });
  const renderedMarks = () => pane.locator(".row--selected").evaluateAll((rows) =>
    rows.map((element) => element.getAttribute("aria-label")).sort());

  async function check(label, run) {
    try {
      await run();
      await assertHealthy(page);
      console.log("PASS " + label);
    } catch (error) {
      const body = await page.locator("body").innerText({ timeout: 1_000 }).catch(() => "");
      throw new Error(label + ": " + error.message + "\nRendered body:\n" + body);
    }
  }

  async function assertMarks() {
    assert.deepEqual(await renderedMarks(), marked);
    assert.equal(await row(unmarked).getAttribute("aria-selected"), "false");
  }

  function assertClipboard(expected, previousSequence) {
    const expectedPaths = expected.map((name) => join(fixture, name)).sort();
    const text = readNewClipboard(previousSequence);
    assert.deepEqual(text.split("\n").sort(), expectedPaths, "Native clipboard text differs");
  }

  async function copyFromMenu(expected) {
    assert.notEqual(await copyPath.getAttribute("aria-disabled"), "true", "Copy Path is disabled");
    const previousSequence = currentClipboardSequence();
    await clickAtCenter(page, copyPath);
    await menu.waitFor({ state: "hidden" });
    assertClipboard(expected, previousSequence);
    await assertMarks();
  }

  await check("fixture rendered in the left pane with no marks", async () => {
    for (const name of names) await row(name).waitFor({ state: "visible" });
    assert.deepEqual(await renderedMarks(), []);
  });
  await check("alpha.txt and bravo.txt marked through their row checkboxes", async () => {
    for (const name of marked) {
      await clickAtCenter(page, row(name).locator("input.row__check"));
      await pane.locator('.row--selected[aria-label="' + name + '"]').waitFor({ state: "visible" });
    }
    await assertMarks();
  });
  await check("right-click on charlie.txt leaves both marks visible while the menu is open", async () => {
    await clickAtCenter(page, row(unmarked), "right");
    await menu.waitFor({ state: "visible" });
    await assertMarks();
  });
  await check("Copy Path on charlie.txt writes its plain Windows path and leaves marks intact", async () => {
    await copyFromMenu([unmarked]);
  });
  await check("Copy Path after menu close writes both marked paths via the command palette", async () => {
    // The palette runs the regular command without preparing another context
    // menu, so a leaked one-row target cannot be hidden by that preparation.
    await pane.focus();
    await page.keyboard.press("Control+p");
    const palette = page.getByRole("dialog", { name: "Command palette", exact: true });
    await palette.getByRole("textbox").fill("file.copy_path");
    const command = palette.getByText("Copy Path to Clipboard", { exact: true });
    await command.waitFor({ state: "visible" });
    const previousSequence = currentClipboardSequence();
    await command.click();
    await palette.waitFor({ state: "hidden" });
    assertClipboard(marked, previousSequence);
    await assertMarks();
  });
  await check("Shift+F10 Copy Path writes both marked paths", async () => {
    await pane.focus();
    await page.keyboard.press("Shift+F10");
    await menu.waitFor({ state: "visible" });
    await assertHealthy(page);
    await copyFromMenu(marked);
  });
  await check("right-click Copy Path on alpha.txt writes both marked paths and leaves marks intact", async () => {
    await clickAtCenter(page, row(marked[0]), "right");
    await menu.waitFor({ state: "visible" });
    await assertMarks();
    await assertHealthy(page);
    await copyFromMenu(marked);
  });
}

async function main() {
  assert.equal(process.platform, "win32", "This acceptance drive requires Windows");
  assert.ok(existsSync(bin), "Release desktop binary not found: " + bin);
  const { chromium } = require("playwright-core");
  const scratch = mkdtempSync(join(scratchParent, ".right-click-keeps-marks-"));
  const fixture = join(scratch, "fixture");
  const settings = join(scratch, "settings.toml");
  const profile = join(scratch, "webview");
  let child;
  let exited;
  let browser;
  try {
    mkdirSync(fixture);
    const localAppData = join(scratch, "local-app-data");
    mkdirSync(localAppData);
    for (const name of names) writeFileSync(join(fixture, name), name + "\n");
    writeFileSync(settings, "version = 1\n[ui]\nfirst_run_seen = true\n");
    const port = await freePort();
    const env = Object.fromEntries(Object.entries(process.env)
      .filter(([key]) => !key.toUpperCase().startsWith("HELM_")));
    child = spawn(bin, [fixture], {
      env: {
        ...env,
        WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=" + port,
        WEBVIEW2_USER_DATA_FOLDER: profile,
        LOCALAPPDATA: localAppData,
        HELM_SETTINGS_FILE: settings,
        HELM_SESSION_FILE: join(scratch, "session.json"),
        HELM_QUEUE_DIR: join(scratch, "queue"),
        HELM_HOTLIST_FILE: join(scratch, "hotlist.toml"),
        HELM_CONNECTIONS_FILE: join(scratch, "connections.toml"),
        HELM_SAVED_SEARCHES_FILE: join(scratch, "saved-searches.json"),
        HELM_FOLDER_SUGGESTIONS_FILE: join(scratch, "folder-suggestions.toml"),
        HELM_KEYMAP_FILE: join(scratch, "keymap.toml"),
      },
      stdio: "ignore",
    });
    exited = once(child, "exit");
    // A failed spawn rejects both event waits. Handle the exit wait immediately
    // so the spawn wait can report the original error.
    exited.catch(() => {});
    await once(child, "spawn");
    console.log("Started isolated Helm PID " + child.pid + " on CDP port " + port);
    browser = await connect(chromium, port, child);
    const context = browser.contexts()[0];
    assert.ok(context, "CDP connected without a browser context");
    const page = context.pages()[0] ?? await context.waitForEvent("page", { timeout });
    page.setDefaultTimeout(timeout);
    await drive(page, fixture);
  } finally {
    await stopDesktop(child, exited, browser, profile);
    assert.equal(dirname(resolve(scratch)), scratchParent);
    rmSync(scratch, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  }
  console.log("PASS right-click-keeps-marks");
}

main().catch((error) => {
  console.error("FAIL " + error.message);
  process.exitCode = 1;
});
