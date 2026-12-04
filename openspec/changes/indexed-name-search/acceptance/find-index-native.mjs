// indexed-name-search task 7.2: runtime check of the desktop Search method,
// unavailable state, index-labelled results and "Search folders instead"
// against the real helm-desktop binary (built with --features e2e-testing so
// HELM_NAME_INDEX_FIXTURE swaps the OS index for a FakeNameIndex fixture).
// WebView2 remote debugging + Playwright over CDP; real keys and pointer.
//
// Usage (repo root):
//   node openspec/changes/indexed-name-search/acceptance/find-index-native.mjs \
//     --bin <target>/debug/helm-desktop.exe --out <evidence dir>
import { createRequire } from "node:module";
import { spawn } from "node:child_process";
import { mkdtempSync, mkdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const require = createRequire(resolve("apps/helm-desktop/frontend/package.json"));
const { chromium } = require("playwright-core");

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, value, index, all) => (index % 2 === 0 ? [...pairs, [value.replace(/^--/, ""), all[index + 1]]] : pairs), []),
);
const bin = resolve(args.bin);
const out = resolve(args.out ?? "find-index-evidence");
mkdirSync(out, { recursive: true });

const results = [];
function check(name, ok, detail) {
  results.push({ name, ok: Boolean(ok), detail });
  console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail === undefined ? "" : `  ${JSON.stringify(detail)}`}`);
}

// ---------- fixture tree + index fixtures ----------
const base = mkdtempSync(join(tmpdir(), "helm-fin-"));
const work = join(base, "work");
mkdirSync(join(work, "sub"), { recursive: true });
for (const name of ["alpha.txt", "bravo.txt", "notes.md"]) writeFileSync(join(work, name), name);
writeFileSync(join(work, "sub", "charlie.txt"), "charlie");
const expectedHits = ["alpha.txt", "bravo.txt", "charlie.txt"];
const available = join(base, "index-available.json");
writeFileSync(available, JSON.stringify({
  backend: "everything",
  version: "fixture",
  // The Local provider hands backends verbatim Windows paths; the fake's
  // coverage table matches exactly (Everything itself strips `\\?\`).
  coverage: { [`\\\\?\\${work}`]: "covered" },
  // gone.txt is in the index but not on disk: a stale entry.
  candidates: ["alpha.txt", "bravo.txt", "gone.txt", "notes.md", join("sub", "charlie.txt")].map((name) => join(work, name)),
}));
const unavailable = join(base, "index-unavailable.json");
writeFileSync(unavailable, JSON.stringify({ backend: "everything", unavailable: "not_running" }));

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
    HELM_FOLDER_SUGGESTIONS_FILE: join(dir, "folder-suggestions.toml"),
    WEBVIEW2_USER_DATA_FOLDER: join(dir, "webview2"),
  };
}

async function launch(theme, fixture, port) {
  const child = spawn(bin, [work], {
    env: { ...process.env, ...isolation(theme), HELM_NAME_INDEX_FIXTURE: fixture, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}` },
    stdio: "ignore",
  });
  let browser;
  for (let attempt = 0; attempt < 120 && browser == null; attempt += 1) {
    try { browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`); } catch { await new Promise((done) => setTimeout(done, 500)); }
  }
  if (browser == null) { child.kill(); throw new Error("CDP never came up"); }
  let page;
  for (let attempt = 0; attempt < 60 && page == null; attempt += 1) {
    page = browser.contexts().flatMap((context) => context.pages())[0];
    if (page == null) await new Promise((done) => setTimeout(done, 250));
  }
  await page.waitForSelector('[data-testid="pane-left-rows"] .row', { timeout: 30_000 });
  return { child, browser, page };
}

async function close({ child, browser }) {
  await browser.close().catch(() => {});
  child.kill();
}

const text = (page, testid) => page.evaluate((id) => document.querySelector(`[data-testid="${id}"]`)?.textContent?.trim() ?? null, testid);
const texts = (page, testid) => page.evaluate((id) => [...document.querySelectorAll(`[data-testid="${id}"]`)].map((el) => el.textContent.trim()), testid);
async function click(page, testid) {
  const box = await page.locator(`[data-testid="${testid}"]`).boundingBox();
  if (box == null) throw new Error(`${testid} not visible`);
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
}
async function waitFor(page, fn, arg, label, timeout = 15_000) {
  try { await page.waitForFunction(fn, arg, { timeout }); } catch { throw new Error(`timed out: ${label}`); }
}
async function hits(page) {
  return page.evaluate(() => [...document.querySelectorAll('[data-testid="find-results"] [role="option"]')]
    .map((row) => row.textContent.trim()));
}
const hitNames = (rows) => expectedHits.filter((name) => rows.some((row) => row.includes(name))).sort();

async function openFind(page) {
  await page.evaluate(() => document.querySelector('[data-testid="pane-left-rows"]')?.focus());
  await page.keyboard.press("Alt+F7");
  await page.waitForSelector('[data-testid="find-overlay"][open]', { timeout: 10_000 });
  await waitFor(page, () => !/Checking index availability/.test(document.querySelector('[data-testid="find-index-availability"]')?.textContent ?? "Checking"), null, "availability");
}
async function search(page, name, method) {
  const input = page.locator('[data-testid="find-name-input"]');
  await input.fill(name);
  await page.locator('[data-testid="find-search-method"]').selectOption(method);
  await click(page, "find-start");
}
const settled = (page) => waitFor(page, () => {
  const button = document.querySelector('[data-testid="find-start"]');
  return button?.textContent?.trim() === "Search" && !button.disabled && document.querySelector('[data-testid="find-result-counts"]') != null;
}, null, "search settled");

async function focusRing(page, theme) {
  // Tab from the name field until the Search method select has focus.
  await page.locator('[data-testid="find-name-input"]').focus();
  for (let step = 0; step < 15; step += 1) {
    const at = await page.evaluate(() => document.activeElement?.getAttribute("data-testid"));
    if (at === "find-search-method") break;
    await page.keyboard.press("Tab");
  }
  await page.waitForTimeout(600); // let focus transitions finish
  const ring = await page.evaluate(() => {
    const el = document.activeElement;
    const style = getComputedStyle(el);
    return {
      testid: el?.getAttribute("data-testid"),
      label: el?.labels?.[0]?.textContent?.trim() ?? null,
      outline: `${style.outlineStyle} ${style.outlineWidth} ${style.outlineColor}`,
      shadow: style.boxShadow,
      focusVisible: el?.matches(":focus-visible"),
    };
  });
  // A visible ring: a drawn outline, or a box-shadow with non-zero size and alpha.
  const outlineDrawn = ring.outline.split(" ")[0] !== "none" && parseFloat(ring.outline.split(" ")[1]) > 0;
  const shadowDrawn = ring.shadow !== "none" && !/\/ 0\)/.test(ring.shadow) && /[1-9][\d.]*px/.test(ring.shadow);
  check(`${theme}: Search method reachable by Tab and labelled`, ring.testid === "find-search-method" && ring.label === "Search method", ring);
  check(`${theme}: focused Search method shows a focus indicator`, ring.focusVisible && (outlineDrawn || shadowDrawn), ring);
  await page.screenshot({ path: join(out, `${theme}-method-focus.png`) });
}

try {
  // ---------- A: Everything not running (Daylight) ----------
  {
    const app = await launch("light", unavailable, 9341);
    const { page } = app;
    try {
      await openFind(page);
      const availability = await text(page, "find-index-availability");
      check("unavailable: availability names Everything not running with a fix", /Everything is not running\./.test(availability ?? "") && (availability ?? "").length > "Everything is not running.".length + 3, availability);
      const options = await page.evaluate(() => [...document.querySelectorAll('[data-testid="find-search-method"] option')].map((o) => o.textContent.trim()));
      const disabled = await page.evaluate(() => document.querySelector('[data-testid="find-search-method"]').disabled);
      check("unavailable: method enabled; Search folders selectable", !disabled && options[0] === "Search folders" && options.includes("Only use Everything"), { options, disabled });
      await focusRing(page, "daylight");

      await search(page, "*.txt", "off");
      await settled(page);
      const before = await hits(page);
      check("unavailable: folder search finds the fixture files", JSON.stringify(hitNames(before)) === JSON.stringify(expectedHits), before);

      await search(page, "*.txt", "require");
      await waitFor(page, () => document.querySelector('[data-testid="find-index-error"]') != null, null, "inline IndexUnavailable");
      const error = await text(page, "find-index-error");
      const after = await hits(page);
      check("unavailable: Only use Everything is refused inline", /unavailable|not running|index/i.test(error ?? ""), error);
      check("unavailable: previous results stay listed after the refusal", JSON.stringify(after) === JSON.stringify(before), { before, after });
      await page.screenshot({ path: join(out, "daylight-require-refused.png") });
    } finally {
      await close(app);
    }
  }

  // ---------- B: index available (Night) ----------
  {
    const app = await launch("night-helm", available, 9342);
    const { page } = app;
    try {
      await openFind(page);
      const availability = await text(page, "find-index-availability");
      check("available: availability reads Everything available · live", /Everything available · live/.test(availability ?? ""), availability);
      await focusRing(page, "night");

      await search(page, "*.txt", "auto");
      await settled(page);
      const indexed = await hits(page);
      const sources = await texts(page, "find-result-source");
      check("available: index-answered hits equal the files on disk (stale entry dropped)", JSON.stringify(hitNames(indexed)) === JSON.stringify(expectedHits) && !indexed.some((row) => row.includes("gone.txt")), indexed);
      check("available: footer names the Everything index, live, and 1 stale entry", sources.some((s) => /From the Everything index · live/.test(s) && /1 stale entry/.test(s)), sources);
      const retry = await page.locator('[data-testid="find-search-folders"]').count();
      check("available: Search folders instead is offered on index results", retry === 1, retry);
      await page.screenshot({ path: join(out, "night-index-results.png") });

      await click(page, "find-search-folders");
      await waitFor(page, () => document.querySelector('[data-testid="find-search-folders"]') == null, null, "retry started");
      await settled(page);
      const walked = await hits(page);
      const walkedSources = await texts(page, "find-result-source");
      check("retry: folder search finds the same files", JSON.stringify(hitNames(walked)) === JSON.stringify(expectedHits), walked);
      check("retry: results no longer claim the index", !walkedSources.some((s) => /index/.test(s)), walkedSources);
      await page.screenshot({ path: join(out, "night-search-folders-instead.png") });
    } finally {
      await close(app);
    }
  }
} catch (error) {
  check("drive completed without an exception", false, String(error?.stack ?? error));
}

writeFileSync(join(out, "results.json"), JSON.stringify({ bin, base, results }, null, 2));
const failed = results.filter((r) => !r.ok).length;
console.log(`${results.length - failed}/${results.length} passed`);
process.exit(failed ? 1 : 0);
