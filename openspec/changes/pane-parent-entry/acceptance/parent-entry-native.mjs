// pane-parent-entry acceptance (tasks 4.2–4.4) against the real helm-desktop
// release binary on Windows: WebView2 remote debugging + Playwright over CDP.
// Drives real keys and pointer input, reads the rendered DOM, and checks the
// real filesystem for side effects. Writes JSON results and screenshots next to
// --out. Every expected value is derived from the fixture built here.
//
// Usage (from repo root):
//   node openspec/changes/pane-parent-entry/acceptance/parent-entry-native.mjs \
//     --bin target/release/helm-desktop.exe --out <evidence dir>
import { createRequire } from "node:module";
import { spawn, execFileSync } from "node:child_process";
import { mkdtempSync, mkdirSync, writeFileSync, existsSync, readdirSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const require = createRequire(resolve("apps/helm-desktop/frontend/package.json"));
const { chromium } = require("playwright-core");

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, value, index, all) => (index % 2 === 0 ? [...pairs, [value.replace(/^--/, ""), all[index + 1]]] : pairs), []),
);
const bin = resolve(args.bin ?? "target/release/helm-desktop.exe");
const out = resolve(args.out ?? "parent-entry-evidence");
mkdirSync(out, { recursive: true });

const results = [];
function check(name, ok, detail) {
  results.push({ name, ok: Boolean(ok), detail });
  console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail === undefined ? "" : `  ${JSON.stringify(detail)}`}`);
}

// ---------- fixture ----------
const base = mkdtempSync(join(tmpdir(), "helm-ppe-"));
const work = join(base, "work");
const inner = join(work, "inner");
mkdirSync(inner, { recursive: true });
mkdirSync(join(work, "apps"));
const files = { "alpha.txt": "alpha", "bravo.md": "# bravo", "charlie.log": "c".repeat(2048) };
for (const [name, body] of Object.entries(files)) writeFileSync(join(work, name), body);
writeFileSync(join(inner, "x.txt"), "x");
const zipSrc = join(base, "zipsrc");
mkdirSync(join(zipSrc, "sub"), { recursive: true });
writeFileSync(join(zipSrc, "readme.txt"), "readme");
writeFileSync(join(zipSrc, "sub", "y.txt"), "y");
execFileSync("powershell", ["-NoProfile", "-Command", `Compress-Archive -Path '${zipSrc}\\*' -DestinationPath '${join(work, "bundle.zip")}'`]);
const workContent = readdirSync(work).sort();

function tree(dir) {
  const entries = [];
  for (const name of readdirSync(dir).sort()) {
    const full = join(dir, name);
    const stat = statSync(full);
    entries.push(`${name}${stat.isDirectory() ? "/" : `:${stat.size}`}`);
    if (stat.isDirectory()) for (const child of tree(full)) entries.push(`${name}/${child}`);
  }
  return entries;
}
const baseTreeBefore = tree(base).filter((entry) => !entry.startsWith("isolation"));

// ---------- launch ----------
function isolation(theme) {
  const dir = mkdtempSync(join(base, "isolation-"));
  const settings = join(dir, "settings.toml");
  writeFileSync(settings, `version = 1\n[ui]\nfirst_run_seen = true\ntheme = "${theme}"\n`);
  return {
    HELM_SETTINGS_FILE: settings,
    HELM_SESSION_FILE: join(dir, "session.json"),
    HELM_QUEUE_DIR: join(dir, "queue"),
    HELM_HOTLIST_FILE: join(dir, "hotlist.toml"),
    HELM_CONNECTIONS_FILE: join(dir, "connections.toml"),
    HELM_SAVED_SEARCHES_FILE: join(dir, "saved-searches.json"),
  };
}

async function launch(startDir, theme, port) {
  const child = spawn(bin, [startDir], {
    env: { ...process.env, ...isolation(theme), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}` },
    stdio: "ignore",
  });
  let browser;
  for (let attempt = 0; attempt < 120 && browser == null; attempt += 1) {
    try {
      browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`);
    } catch {
      await new Promise((done) => setTimeout(done, 500));
    }
  }
  if (browser == null) throw new Error("CDP never came up");
  let page;
  for (let attempt = 0; attempt < 60 && page == null; attempt += 1) {
    page = browser.contexts().flatMap((context) => context.pages())[0];
    if (page == null) await new Promise((done) => setTimeout(done, 250));
  }
  await page.waitForSelector('[data-testid="pane-left-rows"] .row', { timeout: 30_000 });
  return { child, browser, page };
}

async function pane(page, side = "left") {
  return page.evaluate((side) => {
    const rows = [...document.querySelectorAll(`[data-testid="pane-${side}-rows"] .row`)].map((row) => ({
      name: row.getAttribute("aria-label"),
      parent: row.classList.contains("row--parent"),
      cursor: row.classList.contains("row--cursor"),
      selected: row.classList.contains("row--selected"),
      hasCheck: row.querySelector("input.row__check") != null,
      slot: row.querySelector(".row__check-slot") != null,
      upIcon: row.querySelector(".row__icon--parent") != null,
      ext: row.querySelector(".row__extension")?.textContent?.trim() ?? null,
      size: row.querySelector(".row__size")?.textContent?.trim() ?? null,
      modified: row.querySelector(".row__modified")?.textContent?.trim() ?? null,
      description: row.getAttribute("aria-description"),
      top: row.getBoundingClientRect().top,
    })).sort((a, b) => a.top - b.top);
    const crumbs = [...document.querySelectorAll(`[data-testid^="pane-${side}-breadcrumb-"]`)];
    const path = crumbs.length ? crumbs[crumbs.length - 1].getAttribute("data-target") : null;
    const footer = document.querySelector(`[data-testid="pane-${side}-footer"]`)?.textContent ?? "";
    return { rows, path, footer };
  }, side);
}

async function focusPane(page, side = "left") {
  await page.evaluate((side) => document.querySelector(`[data-testid="pane-${side}-rows"]`)?.focus(), side);
}

async function settle(page, predicate, label, timeout = 10_000) {
  const started = Date.now();
  let last;
  while (Date.now() - started < timeout) {
    last = await pane(page);
    if (predicate(last)) return last;
    await page.waitForTimeout(100);
  }
  throw new Error(`timed out waiting for ${label}: ${JSON.stringify(last)}`);
}

const cursorName = (state) => state.rows.find((row) => row.cursor)?.name ?? null;
const helmPath = (native) => `/${native.replace(/^([A-Za-z]):/, "$1").replace(/\\/g, "/")}`;

// ---------- 4.2 / 4.3 / 4.4 daylight ----------
const app = await launch(work, "light", 9333);
const { page } = app;
try {
  await page.setViewportSize?.({ width: 1440, height: 900 }).catch(() => {});
  let state = await settle(page, (s) => s.rows.length > 1 && s.path === helmPath(work), "work listing");
  const parentRow = state.rows[0];
  check("render: first row is the parent entry", parentRow.parent && parentRow.name === "..", parentRow);
  check("render: up-arrow glyph, no checkbox, aligned slot", parentRow.upIcon && !parentRow.hasCheck && parentRow.slot, parentRow);
  check("render: Ext/Size/Modified empty", parentRow.ext === "" && parentRow.size === "" && parentRow.modified === "", parentRow);
  check("render: accessible description", parentRow.description === "Parent folder", parentRow.description);
  check("render: content rows keep checkboxes", state.rows.slice(1).every((row) => row.hasCheck && !row.parent), state.rows.length);
  check("footer counts content only", state.footer.includes(`${workContent.length} items`), { footer: state.footer, content: workContent.length });
  await page.screenshot({ path: join(out, "daylight-work.png") });

  // Keyboard: Home -> parent, Down -> first content, Up -> back to parent.
  await focusPane(page);
  await page.keyboard.press("Home");
  state = await settle(page, (s) => cursorName(s) === "..", "cursor on parent after Home");
  check("keyboard: Home rests on the parent entry", cursorName(state) === "..");
  await page.keyboard.press("ArrowDown");
  state = await settle(page, (s) => cursorName(s) !== "..", "cursor down");
  const firstContent = cursorName(state);
  await page.keyboard.press("ArrowUp");
  state = await settle(page, (s) => cursorName(s) === "..", "cursor up onto parent");
  check("keyboard: Up from the first content row reaches the parent", cursorName(state) === "..", { firstContent });

  // 4.3 exclusions, with the cursor on the parent and nothing selected.
  await page.keyboard.press("Space");
  await page.waitForTimeout(400);
  state = await pane(page);
  check("exclusion: Space on the parent marks nothing", !state.rows.some((row) => row.selected), state.footer);
  await page.keyboard.press("Insert");
  await page.waitForTimeout(400);
  state = await pane(page);
  check("exclusion: Insert on the parent marks nothing", !state.rows.some((row) => row.selected), state.footer);

  for (const [label, key] of [["F8 trash", "F8"], ["Shift+Delete", "Shift+Delete"], ["F5 copy", "F5"], ["F6 move", "F6"], ["Shift+F6 rename", "Shift+F6"]]) {
    await focusPane(page);
    await page.keyboard.press("Home");
    await settle(page, (s) => cursorName(s) === "..", "cursor on parent");
    await page.keyboard.press(key);
    await page.waitForTimeout(800);
    const dialog = await page.evaluate(() => {
      const open = [...document.querySelectorAll('[role="dialog"], [role="alertdialog"], .row__rename-input')];
      return open.map((node) => (node.getAttribute("aria-label") ?? node.textContent ?? "").slice(0, 120));
    });
    const bodyText = await page.evaluate(() => document.body.innerText);
    check(`exclusion: ${label} tells the user nothing is chosen`, /nothing is selected/i.test(bodyText), bodyText.split("\n").filter((line) => /nothing|rename/i.test(line)).slice(0, 4));
    check(`exclusion: ${label} leaves no parked rename draft`, !/Resume rename/i.test(bodyText) && !/Rename of \.\./.test(bodyText));
    await page.screenshot({ path: join(out, `exclusion-${key.replace(/\W+/g, "-")}.png`) });
    await page.keyboard.press("Escape");
    await page.waitForTimeout(300);
    const after = tree(base).filter((entry) => !entry.startsWith("isolation"));
    check(`exclusion: ${label} with the cursor on the parent changes nothing on disk`, JSON.stringify(after) === JSON.stringify(baseTreeBefore), { dialogs: dialog });
    const mentionsParent = dialog.some((text) => /\bwork\b|\.\./.test(text) && !/nothing/i.test(text));
    check(`exclusion: ${label} opens no dialog targeting the parent`, !mentionsParent, dialog);
  }

  // Ctrl+C on the parent copies no files to the OS clipboard.
  execFileSync("powershell", ["-NoProfile", "-Command", "Set-Clipboard -Value 'sentinel'"]);
  await focusPane(page);
  await page.keyboard.press("Home");
  await page.keyboard.press("Control+c");
  await page.waitForTimeout(600);
  const dropList = execFileSync("powershell", ["-NoProfile", "-Command", "(Get-Clipboard -Format FileDropList | ForEach-Object { $_.FullName }) -join '|'"]).toString().trim();
  check("exclusion: Ctrl+C on the parent puts no files on the clipboard", dropList === "", dropList);

  // Select-all and a range anchored on the parent.
  await focusPane(page);
  await page.keyboard.press("Control+a");
  state = await settle(page, (s) => s.rows.filter((row) => row.selected).length > 0, "select all");
  check("exclusion: select-all marks every content row and not the parent",
    !state.rows[0].selected && state.rows.slice(1).every((row) => row.selected) && state.footer.includes(`${workContent.length} item`),
    { footer: state.footer });
  // Num * (select.invert) on an all-marked view clears every mark; the
  // parent must stay unmarked through the inversion too.
  await page.keyboard.press("NumpadMultiply");
  state = await settle(page, (s) => !s.rows.some((row) => row.selected), "invert clears");
  check("exclusion: invert never marks the parent", !state.rows[0].selected);
  await page.keyboard.press("Home");
  await settle(page, (s) => cursorName(s) === "..", "cursor on parent for range");
  await page.keyboard.press("Shift+End");
  state = await settle(page, (s) => s.rows.slice(1).every((row) => row.selected), "Shift+End range");
  check("exclusion: Shift+End from the parent marks content only", !state.rows[0].selected, state.footer);
  await page.keyboard.press("Shift+ArrowUp");
  state = await settle(page, (s) => !s.rows[s.rows.length - 1].selected, "Shift+Up shrink");
  const marked = state.rows.filter((row) => row.selected).length;
  check("range: Shift+Up shrinks the span from the far end deterministically", marked === state.rows.length - 2 && !state.rows[0].selected, { marked, rows: state.rows.length });
  await page.keyboard.press("Shift+Home");
  state = await settle(page, (s) => !s.rows.some((row) => row.selected), "Shift+Home clears");
  check("range: Shift+Home back to the parent marks nothing", !state.rows.some((row) => row.selected));

  // Drag from the parent row arms nothing.
  const box = await page.locator('[data-testid="pane-left-rows"] .row--parent').boundingBox();
  await page.mouse.move(box.x + 40, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + 300, box.y + 120, { steps: 12 });
  const dragging = await page.evaluate(() => document.querySelector('[class*="drag-ghost"], [class*="dragging"], [data-drag-active="true"]') != null);
  await page.mouse.up();
  check("exclusion: dragging the parent row starts no drag", !dragging, dragging);

  // Enter on the parent goes up; cursor lands on the exited folder.
  await focusPane(page);
  await page.keyboard.press("Home");
  await settle(page, (s) => cursorName(s) === "..", "cursor on parent");
  await page.keyboard.press("Enter");
  state = await settle(page, (s) => s.path === helmPath(base), "Enter goes up");
  state = await settle(page, (s) => cursorName(s) === "work", "landing on exited folder");
  check("activation: Enter on the parent goes up and lands on the exited folder", state.path === helmPath(base) && cursorName(state) === "work", { path: state.path, cursor: cursorName(state) });

  // Entering a folder lands on the parent entry (TC behaviour).
  await page.keyboard.press("Enter");
  state = await settle(page, (s) => s.path === helmPath(work), "enter work");
  state = await settle(page, (s) => cursorName(s) === "..", "entry landing on parent");
  check("landing: entering a folder starts on the parent entry", cursorName(state) === "..");

  // Double-click the parent goes up.
  await page.locator('[data-testid="pane-left-rows"] .row--parent').dblclick();
  state = await settle(page, (s) => s.path === helmPath(base), "double-click goes up");
  check("activation: double-click on the parent goes up", state.path === helmPath(base));

  // nav.parent (Backspace) still works and agrees.
  await page.keyboard.press("Enter");
  await settle(page, (s) => s.path === helmPath(work), "back into work");
  await page.keyboard.press("Backspace");
  state = await settle(page, (s) => s.path === helmPath(base), "Backspace goes up");
  check("nav.parent: Backspace goes up to the same place", state.path === helmPath(base));

  // Archive: enter bundle.zip, parent entry at its root leaves the archive.
  await page.keyboard.press("Enter");
  await settle(page, (s) => s.path === helmPath(work), "into work for archive");
  const zipIndex = (await pane(page)).rows.findIndex((row) => row.name === "bundle.zip");
  await page.keyboard.press("Home");
  for (let step = 0; step < zipIndex; step += 1) await page.keyboard.press("ArrowDown");
  await settle(page, (s) => cursorName(s) === "bundle.zip", "cursor on zip");
  await page.keyboard.press("Enter");
  state = await settle(page, (s) => s.path?.endsWith("bundle.zip") && s.rows.some((row) => row.name === "readme.txt"), "inside archive");
  check("archive: the archive root shows the parent entry", state.rows[0]?.parent === true, state.rows.map((row) => row.name));
  await page.screenshot({ path: join(out, "daylight-archive-root.png") });
  await page.keyboard.press("Home");
  await page.keyboard.press("Enter");
  state = await settle(page, (s) => s.path === helmPath(work), "parent leaves the archive");
  check("archive: activating the parent at the archive root leaves the archive", state.path === helmPath(work) && cursorName(state) === "bundle.zip", { path: state.path, cursor: cursorName(state) });

  // Root: walk up with Backspace until the path stops changing; no parent entry there.
  let previous = null;
  for (let step = 0; step < 40; step += 1) {
    state = await pane(page);
    if (state.path === previous) break;
    previous = state.path;
    await page.keyboard.press("Backspace");
    await page.waitForTimeout(700);
  }
  state = await settle(page, (s) => s.rows.length > 0, "drive root listing");
  check("root: no parent entry at the drive root", !state.rows.some((row) => row.parent), { path: state.path, first: state.rows[0]?.name });
  await page.screenshot({ path: join(out, "daylight-drive-root.png") });

  // Final disk check.
  const after = tree(base).filter((entry) => !entry.startsWith("isolation"));
  check("disk: fixture tree unchanged by the whole run", JSON.stringify(after) === JSON.stringify(baseTreeBefore));
} finally {
  await app.browser.close().catch(() => {});
  app.child.kill();
}

// ---------- 4.4 night ----------
const night = await launch(work, "night-helm", 9334);
try {
  await settle(night.page, (s) => s.rows.length > 1, "night listing");
  await night.page.screenshot({ path: join(out, "night-work.png") });
  check("night: parent entry renders", (await pane(night.page)).rows[0]?.parent === true);
} finally {
  await night.browser.close().catch(() => {});
  night.child.kill();
}

writeFileSync(join(out, "results.json"), JSON.stringify({ fixture: base, bin, results }, null, 2));
const failed = results.filter((result) => !result.ok);
console.log(`\n${results.length - failed.length}/${results.length} passed`);
process.exit(failed.length === 0 ? 0 : 1);
