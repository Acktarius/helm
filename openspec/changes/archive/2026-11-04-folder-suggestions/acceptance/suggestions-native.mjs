// folder-suggestions native acceptance (tasks 9.2–9.5) against the real
// helm-desktop release binary on Windows: WebView2 remote debugging +
// Playwright over CDP. Real keys and pointer input, the rendered DOM, and the
// real files on disk (suggestions store, hotlist, settings). Every expected
// value is derived from the fixture built here.
//
// Usage (repo root):
//   node openspec/changes/folder-suggestions/acceptance/suggestions-native.mjs \
//     --bin target/release/helm-desktop.exe --out <evidence dir>
import { createRequire } from "node:module";
import { spawn } from "node:child_process";
import { mkdtempSync, mkdirSync, writeFileSync, existsSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";

const require = createRequire(resolve("apps/helm-desktop/frontend/package.json"));
const { chromium } = require("playwright-core");

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, value, index, all) => (index % 2 === 0 ? [...pairs, [value.replace(/^--/, ""), all[index + 1]]] : pairs), []),
);
const bin = resolve(args.bin ?? "target/release/helm-desktop.exe");
const out = resolve(args.out ?? "folder-suggestions-evidence");
mkdirSync(out, { recursive: true });

const results = [];
function check(name, ok, detail) {
  results.push({ name, ok: Boolean(ok), detail });
  console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail === undefined ? "" : `  ${JSON.stringify(detail)}`}`);
}
const sleep = ms => new Promise(done => setTimeout(done, ms));

// ---------- fixture ----------
// Not under the system temp folder: temp is a built-in exclusion, so nothing there is ever learned.
mkdirSync(resolve("target/native-fixtures"), { recursive: true });
const base = mkdtempSync(join(resolve("target/native-fixtures"), "helm-fs-"));
const folder = rel => { const full = join(base, ...rel.split("/")); mkdirSync(full, { recursive: true }); return full; };
const start = folder("start"), docs = folder("docs"), helm = folder("projects/helm"), reports = folder("work/reports");
for (const dir of [start, docs, helm, reports]) writeFileSync(join(dir, "readme.txt"), "x");
const iso = folder("isolation");
const files = {
  settings: join(iso, "settings.toml"),
  hotlist: join(iso, "hotlist.toml"),
  suggestions: join(iso, "folder-suggestions.toml"),
};
const SETTINGS_ON = 'version = 1\n[ui]\nfirst_run_seen = true\ntheme = "THEME"\n[navigation]\nrecord_recent_folders = true\nfolder_suggestions = true\n';
function writeSettings(theme) { writeFileSync(files.settings, SETTINGS_ON.replace("THEME", theme)); }
const env = theme => ({
  HELM_SETTINGS_FILE: files.settings,
  HELM_SESSION_FILE: join(iso, "session.json"),
  HELM_QUEUE_DIR: join(iso, "queue"),
  HELM_HOTLIST_FILE: files.hotlist,
  HELM_CONNECTIONS_FILE: join(iso, "connections.toml"),
  HELM_SAVED_SEARCHES_FILE: join(iso, "saved-searches.json"),
  HELM_FOLDER_SUGGESTIONS_FILE: files.suggestions,
  HELM_SUGGESTIONS_TRACE: "",
});
const read = path => existsSync(path) ? readFileSync(path, "utf8") : "";
// The store keeps lossless path segments; a folder's last segment is enough to find it.
const stored = name => read(files.suggestions).includes(`value = "${name}"`);

async function launch(theme, port) {
  const child = spawn(bin, [start], { env: { ...process.env, ...env(theme), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}` }, stdio: "ignore" });
  let browser;
  for (let attempt = 0; attempt < 120 && browser == null; attempt += 1) {
    try { browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`); } catch { await sleep(500); }
  }
  if (browser == null) throw new Error("CDP never came up");
  let page;
  for (let attempt = 0; attempt < 60 && page == null; attempt += 1) {
    page = browser.contexts().flatMap(context => context.pages())[0];
    if (page == null) await sleep(250);
  }
  await page.waitForSelector('[data-testid="pane-left-rows"] .row', { timeout: 30_000 });
  return { child, browser, page };
}
async function stop(app) {
  await app.browser.close().catch(() => {});
  app.child.kill();
  await sleep(800);
}
async function waitFor(predicate, label, timeout = 15_000) {
  const started = Date.now();
  while (Date.now() - started < timeout) { if (await predicate()) return true; await sleep(200); }
  console.log(`timed out: ${label}`);
  return false;
}
const helmPath = native => `/${native.replace(/^([A-Za-z]):/, "$1").replace(/\\/g, "/")}`;
async function panePath(page) {
  return page.evaluate(() => {
    const crumbs = [...document.querySelectorAll('[data-testid^="pane-left-breadcrumb-"]')];
    return crumbs.length ? crumbs[crumbs.length - 1].getAttribute("data-target") : null;
  });
}
async function openPicker(page) {
  await page.evaluate(() => document.querySelector('[data-testid="pane-left-rows"]')?.focus());
  await page.keyboard.press("Control+d");
  await page.waitForSelector('[data-testid="favorites-picker"][open]', { timeout: 10_000 });
  await page.waitForFunction(() => document.querySelectorAll('#favorites-results [role="option"]').length > 0
    || document.querySelector(".favorites-picker__empty"), null, { timeout: 10_000 });
  await sleep(300);
}
async function closePicker(page) {
  await page.keyboard.press("Escape");
  await page.waitForFunction(() => !document.querySelector('[data-testid="favorites-picker"][open]'), null, { timeout: 5_000 }).catch(() => {});
}
async function jumpTo(page, native) {
  await openPicker(page);
  await page.keyboard.type(native);
  await page.waitForFunction(() => [...document.querySelectorAll('#favorites-results [role="option"]')]
    .some(option => option.getAttribute("aria-label")?.startsWith("Open path")), null, { timeout: 10_000 });
  await page.keyboard.press("Enter");
  await waitFor(async () => (await panePath(page)) === helmPath(native), `navigate ${native}`);
  await sleep(400);
}
async function pickerModel(page) {
  return page.evaluate(() => {
    const list = document.querySelector("#favorites-results");
    const items = [...(list?.children ?? [])].map(child => child.getAttribute("role") === "presentation"
      ? { head: child.querySelector(".favorites-picker__section-label")?.textContent }
      : { name: child.getAttribute("aria-label")?.split(",")[0], label: child.getAttribute("aria-label"),
        selected: child.getAttribute("aria-selected") === "true", suggested: child.getAttribute("data-suggested") === "true" });
    const chips = [...document.querySelectorAll(".favorites-picker__sources button")].map(chip => chip.textContent);
    return { items, chips, text: document.querySelector('[data-testid="favorites-picker"]')?.textContent ?? "" };
  });
}
async function selectRow(page, name) {
  for (let i = 0; i < 12; i++) {
    const model = await pickerModel(page);
    if (model.items.find(item => item.name === name)?.selected) return true;
    await page.keyboard.press("ArrowDown"); await sleep(120);
  }
  return false;
}

try {
  // ---------- session 1 (daylight): learn from real navigation ----------
  writeSettings("light");
  let app = await launch("light", 9341);
  let page = app.page;
  for (const target of [helm, reports, helm, docs, helm, start]) await jumpTo(page, target);
  // The last visit is promoted by the next navigation; the workspace timer writes after the debounce.
  const learned = await waitFor(() => stored("helm") && stored("reports"), "suggestions file written by the timer", 20_000);
  check("9.2 learn: real navigation writes helm and reports to the store (no flush call)", learned, read(files.suggestions).length);
  // Save docs as a favorite through the picker, from the docs folder.
  await jumpTo(page, docs);
  await openPicker(page);
  await page.locator(".favorites-picker__actions button", { hasText: "Add current folder" }).click();
  await waitFor(() => read(files.hotlist).includes('value = "docs"'), "docs favorite saved");
  check("setup: docs saved as a favorite", read(files.hotlist).includes('value = "docs"'));
  await closePicker(page);
  await jumpTo(page, start);
  await stop(app);

  // ---------- session 2 (daylight): Suggested survives a restart ----------
  app = await launch("light", 9342);
  page = app.page;
  await openPicker(page);
  let model = await pickerModel(page);
  const sequence = model.items.map(item => item.head ? "head:" + item.head : item.name);
  const favAt = sequence.indexOf("docs"), headAt = sequence.indexOf("head:Suggested");
  const helmAt = sequence.indexOf("helm"), reportsAt = sequence.indexOf("reports");
  check("9.2 order: favorite, then the Suggested band, after a restart", favAt === 0 && headAt === 1 && helmAt > headAt && reportsAt > headAt, sequence);
  check("9.2 rank: helm (3 visits) before reports (1 visit)", helmAt < reportsAt, sequence);
  check("9.2 first row highlighted as before", model.items.find(item => !item.head)?.selected === true);
  check("9.2 Suggested filter chip present", model.chips.includes("Suggested"), model.chips);
  const helmRow = model.items.find(item => item.name === "helm");
  check("9.2 accessible name: Suggested, name and full path", helmRow?.label?.includes("Suggested") && helmRow.label.includes("helm") && /projects.helm/.test(helmRow.label), helmRow?.label);
  check("9.2 no score or visit count in rows", !/\b\d+\.\d\d\b|visits?/i.test(model.items.filter(item => !item.head).map(item => item.label).join(" ")));
  await page.screenshot({ path: join(out, "picker-suggested-daylight-1280.png") });

  // ---------- 9.3: keyboard Forget on reports ----------
  check("9.3 select reports by keyboard", await selectRow(page, "reports"));
  await page.keyboard.press("ContextMenu");
  await page.waitForSelector('[data-testid="forget-suggestion"]', { timeout: 5_000 });
  await page.screenshot({ path: join(out, "picker-row-menu-daylight-1280.png") });
  await page.locator('[data-testid="forget-suggestion"]').click();
  await page.waitForSelector('[data-testid="suggestion-notice"]', { timeout: 5_000 });
  model = await pickerModel(page);
  check("9.3 Forget removes the row", !model.items.some(item => item.name === "reports"), model.items.map(item => item.name ?? item.head));
  check("9.3 Forget is announced", model.text.includes("Forgot suggestion reports"));
  const beforeEnter = await panePath(page);
  await page.keyboard.press("Enter"); await sleep(600);
  check("9.3 Enter is inert until a deliberate selection", (await panePath(page)) === beforeEnter && await page.evaluate(() => !!document.querySelector('[data-testid="favorites-picker"][open]')));
  check("9.3 the file lacks the forgotten folder", await waitFor(() => !stored("reports"), "reports removed from disk"), read(files.suggestions).length);

  // ---------- 9.3: Add helm to favorites ----------
  check("9.3 select helm", await selectRow(page, "helm"));
  await page.keyboard.press("F10", { delay: 0 }).catch(() => {});
  await page.keyboard.down("Shift"); await page.keyboard.press("F10"); await page.keyboard.up("Shift");
  await page.waitForSelector('[data-testid="promote-suggestion"]', { timeout: 5_000 });
  await page.locator('[data-testid="promote-suggestion"]').click();
  check("9.3 the favorite exists after promotion", await waitFor(() => read(files.hotlist).includes('value = "helm"'), "helm favorite saved"));
  // The favorites store publishes the new record asynchronously; the picker
  // refreshes on the favorites-invalidated event.
  await waitFor(async () => {
    const current = await pickerModel(page);
    return current.items.some(item => item.name === "helm" && item.label?.includes("Favorite"));
  }, "promoted row refreshed", 8_000);
  model = await pickerModel(page);
  const promoted = model.items.find(item => item.name === "helm");
  check("9.3 the promoted row reads as a favorite, not Suggested", promoted && !promoted.suggested && promoted.label.includes("Favorite"), model.items.map(item => item.head ? "head:" + item.head : item.label));
  await closePicker(page);
  await stop(app);

  // ---------- night: picker + settings, 1280 and 1024 ----------
  writeSettings("dark");
  for (const helmFolder of [reports, helm]) void helmFolder; // fixtures unchanged
  app = await launch("dark", 9343);
  page = app.page;
  for (const target of [reports, start]) await jumpTo(page, target); // relearn one suggestion for the night shots
  await waitFor(() => stored("reports"), "reports relearned", 20_000);
  await openPicker(page);
  model = await pickerModel(page);
  const invokingRow = model.items.find(item => item.name === "start");
  check("9.2 the invoking folder is never drawn as Suggested", !invokingRow || !invokingRow.suggested, model.items.map(item => item.head ? "head:" + item.head : item.label));
  await page.screenshot({ path: join(out, "picker-suggested-night-1280.png") });
  await page.setViewportSize?.({ width: 1024, height: 768 }).catch(() => {});
  await sleep(400);
  await page.screenshot({ path: join(out, "picker-suggested-night-1024.png") });
  await page.setViewportSize?.({ width: 1280, height: 800 }).catch(() => {});

  // ---------- 9.4: Settings via "Why suggested?" ----------
  await page.locator('[data-testid="why-suggested"]').click();
  await page.waitForSelector('[data-testid="suggestion-settings"]', { timeout: 10_000 });
  await page.locator('[data-testid="suggestion-settings"]').scrollIntoViewIfNeeded();
  await page.screenshot({ path: join(out, "settings-suggestions-night-1280.png") });
  const input = page.locator('[data-testid="suggestion-exclusion-input"]');
  await input.fill("docs/private");
  await page.locator('[data-testid="suggestion-exclusion-add"]').click();
  await page.waitForSelector('[data-testid="suggestion-exclusion-error"]', { timeout: 5_000 });
  check("9.4 a refused pattern keeps the draft", (await input.inputValue()) === "docs/private");
  check("9.4 a refused pattern leaves the stored list unchanged", !read(files.settings).includes("docs/private"));
  await page.screenshot({ path: join(out, "settings-refused-pattern-night-1280.png") });
  await input.fill("");
  const toggle = page.locator('[data-testid="general-folder-suggestions"]');
  check("9.4 the switch shows the stored on state", await toggle.isChecked());
  await toggle.click();
  await page.waitForSelector('[data-testid="suggestion-settings-status"]', { timeout: 10_000 });
  const statusText = await page.locator('[data-testid="suggestion-settings-status"]').textContent();
  check("9.4 turning off reports the deletion", statusText?.includes("Learned folders were deleted"), statusText);
  check("9.4 turning off removes the file", await waitFor(() => !existsSync(files.suggestions), "store deleted"));
  check("9.4 the switch shows off as stored", !(await toggle.isChecked()) && read(files.settings).includes("folder_suggestions = false"));
  await page.screenshot({ path: join(out, "settings-disabled-night-1280.png") });
  await page.keyboard.press("Escape"); await sleep(500);
  await openPicker(page);
  model = await pickerModel(page);
  check("9.2 disabled: no Suggested chip, section or badge", !model.chips.includes("Suggested") && !model.items.some(item => item.head === "Suggested" || item.label?.includes("Suggested")), model.chips);
  await page.screenshot({ path: join(out, "picker-disabled-night-1280.png") });
  await closePicker(page);
  await stop(app);

  // ---------- full band + enlarged UI (daylight) ----------
  writeSettings("light");
  const many = ["alpha", "bravo", "charlie", "delta", "echo", "foxtrot"].map(name => folder("many/" + name));
  for (const dir of many) writeFileSync(join(dir, "readme.txt"), "x");
  app = await launch("light", 9345);
  page = app.page;
  for (const target of [...many, start]) await jumpTo(page, target);
  await waitFor(() => many.every(dir => stored(dir.split(/[\/]/).pop())), "six folders learned", 25_000);
  await openPicker(page);
  model = await pickerModel(page);
  const band = model.items.slice(model.items.findIndex(item => item.head === "Suggested") + 1);
  const bandRows = band.slice(0, band.findIndex(item => item.head) < 0 ? band.length : band.findIndex(item => item.head));
  check("9.5 full: the Suggested band holds at most 5 rows", bandRows.length === 5, bandRows.map(item => item.name));
  await page.screenshot({ path: join(out, "picker-full-daylight-1280.png") });
  // Enlarged UI: 200% display scaling of a 1280x800 window leaves a 640x400 CSS
  // viewport at device pixel ratio 2. Assert the geometry, not just the ratio.
  const cdp = await page.context().newCDPSession(page);
  await cdp.send("Emulation.setDeviceMetricsOverride", { width: 640, height: 400, deviceScaleFactor: 2, mobile: false });
  await sleep(800);
  const enlarged = await page.evaluate(() => {
    const dialog = document.querySelector('[data-testid="favorites-picker"]')?.getBoundingClientRect();
    const row = document.querySelector('#favorites-results [role="option"]')?.getBoundingClientRect();
    return { ratio: window.devicePixelRatio, width: window.innerWidth, height: window.innerHeight,
      dialogWidth: dialog?.width ?? 0, dialogRight: dialog?.right ?? 0, rowHeight: row?.height ?? 0 };
  });
  check("9.5 enlarged: 200% scaling of a 1280x800 window (640x400 CSS at 2x) and the picker still fits", enlarged.ratio === 2 && enlarged.width === 640 && enlarged.height === 400 && enlarged.dialogWidth > 0 && enlarged.dialogRight <= enlarged.width + 1 && enlarged.rowHeight > 0, enlarged);
  await page.screenshot({ path: join(out, "picker-full-enlarged-2x-daylight-1280.png") });
  await page.locator('[data-testid="why-suggested"]').click();
  await page.waitForSelector('[data-testid="suggestion-settings"]', { timeout: 10_000 });
  await page.locator('[data-testid="suggestion-settings"]').scrollIntoViewIfNeeded();
  const settingsFit = await page.evaluate(() => {
    const panel = document.querySelector('[data-testid="suggestion-settings"]')?.getBoundingClientRect();
    return { width: window.innerWidth, panelRight: panel?.right ?? 0, panelWidth: panel?.width ?? 0 };
  });
  check("9.5 enlarged: the suggestion settings fit the 640 px CSS width", settingsFit.panelWidth > 0 && settingsFit.panelRight <= settingsFit.width + 1, settingsFit);
  // Which Settings elements (if any) are wider than their scrolling content box at this width.
  const overflow = await page.evaluate(() => {
    const panel = document.querySelector('[data-testid="suggestion-settings"]');
    let scroller = panel?.parentElement;
    while (scroller && !(scroller.scrollWidth > scroller.clientWidth + 1)) scroller = scroller.parentElement;
    if (!scroller) return { overflow: false };
    const right = scroller.getBoundingClientRect().left + scroller.clientWidth;
    const culprits = [...scroller.querySelectorAll("*")].filter(el => el.getBoundingClientRect().right > right + 1 && el.children.length === 0)
      .map(el => (el.closest("[data-setting-id]")?.getAttribute("data-setting-id") ?? "") + " " + (el.textContent ?? "").trim().slice(0, 30));
    return { overflow: true, scrollWidth: scroller.scrollWidth, clientWidth: scroller.clientWidth, culprits: [...new Set(culprits)].slice(0, 15),
      suggestionCulprits: [...new Set(culprits)].filter(text => /suggest|exclusion/.test(text)) };
  });
  check("9.5 enlarged: no suggestion control causes horizontal overflow", !overflow.overflow || overflow.suggestionCulprits.length === 0, overflow);
  await page.screenshot({ path: join(out, "settings-suggestions-enlarged-2x-daylight-1280.png") });
  await cdp.send("Emulation.setDeviceMetricsOverride", { width: 1024, height: 768, deviceScaleFactor: 1, mobile: false });
  await sleep(500);
  await page.screenshot({ path: join(out, "settings-suggestions-daylight-1024.png") });
  await cdp.send("Emulation.clearDeviceMetricsOverride");
  await page.keyboard.press("Escape"); await sleep(400);
  await stop(app);

  // ---------- empty but enabled: suggestions on, nothing learned yet ----------
  // An existing, valid store with no records: suggestions are on and nothing is learned yet.
  writeFileSync(files.suggestions, 'version = 1\ninstance = "fs-empty"\nepoch = 0\n');
  app = await launch("light", 9346);
  page = app.page;
  await openPicker(page);
  model = await pickerModel(page);
  check("9.5 empty but enabled: no Suggested chip, section or placeholder", !model.chips.includes("Suggested") && !model.items.some(item => item.head) && !/suggest/i.test(model.text.replace("Why suggested?", "")), model.chips);
  await page.screenshot({ path: join(out, "picker-empty-enabled-daylight-1280.png") });
  await closePicker(page);
  await stop(app);

  // ---------- recovered: a corrupt store at startup ----------
  writeSettings("light");
  writeFileSync(files.suggestions, "this is not toml = = =\n");
  app = await launch("light", 9344);
  page = app.page;
  const backup = join(iso, "folder-suggestions.corrupt.toml");
  check("recovered: the corrupt file is moved to the single backup", await waitFor(() => existsSync(backup), "backup created"));
  const banner = await page.evaluate(() => document.body.innerText);
  check("recovered: the statusbar names the recovery", /suggestions/i.test(banner) && /backup|corrupt/i.test(banner), banner.split("\n").filter(line => /suggest/i.test(line)));
  await page.screenshot({ path: join(out, "recovered-daylight-1280.png") });
  await stop(app);
} catch (error) {
  check("acceptance run completed without an exception", false, String(error?.stack ?? error));
}

writeFileSync(join(out, "results.json"), JSON.stringify({ base, results, passed: results.filter(r => r.ok).length, total: results.length }, null, 2));
console.log(`\n${results.filter(r => r.ok).length}/${results.length} passed`);
process.exit(results.every(r => r.ok) ? 0 : 1);
