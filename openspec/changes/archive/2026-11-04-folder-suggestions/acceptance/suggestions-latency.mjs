// folder-suggestions task 12.2: picker open and warm search latency with
// 1,000 favorites, 500 suggestions and 200 recents, on the real helm-desktop
// release binary (Windows WebView2 over CDP). Same method as 8b
// (workspace-favorites-navigation/native-acceptance.cjs): native keydown to
// the first animation frame after 50 loaded options; cached search as a
// native IPC roundtrip. Two phases on one fixture: suggestions on, then off.
//
// Usage (repo root):
//   node openspec/changes/folder-suggestions/acceptance/suggestions-latency.mjs \
//     --bin target/release/helm-desktop.exe --out <evidence dir>
import { createRequire } from "node:module";
import { spawn } from "node:child_process";
import { mkdtempSync, mkdirSync, writeFileSync, rmSync } from "node:fs";
import { join, resolve } from "node:path";
import os from "node:os";

const require = createRequire(resolve("apps/helm-desktop/frontend/package.json"));
const { chromium } = require("playwright-core");

const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, value, index, all) => (index % 2 === 0 ? [...pairs, [value.replace(/^--/, ""), all[index + 1]]] : pairs), []),
);
const bin = resolve(args.bin ?? "target/release/helm-desktop.exe");
const out = resolve(args.out ?? "folder-suggestions-latency");
mkdirSync(out, { recursive: true });
const sleep = ms => new Promise(done => setTimeout(done, ms));
const FAVORITES = 1000, SUGGESTIONS = 500, RECENTS = 200, SAMPLES = 21;

// ---------- fixture ----------
// Not under the system temp folder: temp is a built-in exclusion.
mkdirSync(resolve("target/native-fixtures"), { recursive: true });
const base = mkdtempSync(join(resolve("target/native-fixtures"), "helm-lat-"));
const folder = rel => { const full = join(base, ...rel.split("/")); mkdirSync(full, { recursive: true }); return full; };
const pad = n => String(n).padStart(4, "0");
const start = folder("start");
writeFileSync(join(start, "readme.txt"), "x"); // a row to wait for at launch
const favorites = Array.from({ length: FAVORITES }, (_, n) => folder(`fav/f${pad(n)}`));
const suggested = Array.from({ length: SUGGESTIONS }, (_, n) => folder(`sug/s${pad(n)}`));
// Excluded by `**/helm-lat-rec`, so these become recents but never suggestions.
const recents = Array.from({ length: RECENTS }, (_, n) => folder(`helm-lat-rec/r${pad(n)}`));
const iso = folder("isolation");
const files = {
  settings: join(iso, "settings.toml"),
  hotlist: join(iso, "hotlist.toml"),
  suggestions: join(iso, "folder-suggestions.toml"),
};
const helmPath = native => `/${native.replace(/^([A-Za-z]):/, "$1").replace(/\\/g, "/")}`;
const segments = native => helmPath(native).slice(1).split("/");
writeFileSync(files.hotlist, "version = 2\nrevision = 1\n" + favorites.map((dir, n) =>
  `\n[[favorite]]\nid = "fav-${pad(n)}"\nname = "Favorite ${pad(n)}"\n[favorite.target]\nkind = "local"\nsegments = [${segments(dir).map(value => `{ kind = "text", value = ${JSON.stringify(value)} }`).join(", ")}]\n`).join(""));
const today = new Date().toISOString().slice(0, 10);
writeFileSync(files.suggestions, `version = 1\ninstance = "latency-fixture"\nepoch = 1\n` + suggested.map((dir, n) =>
  `\n[[folder]]\nvisits = ${(1 + SUGGESTIONS - n).toFixed(2)}\nlast_visit = ${today}\n\n[folder.path]\nkind = "local"\n` +
  segments(dir).map(value => `\n[[folder.path.segments]]\nkind = "text"\nvalue = ${JSON.stringify(value)}\n`).join("")).join(""));
const settings = on => `version = 1\n[ui]\nfirst_run_seen = true\ntheme = "light"\n[navigation]\nrecord_recent_folders = true\nfolder_suggestions = ${on}\nsuggestion_exclusions = ['**/helm-lat-rec']\n`;
const env = {
  HELM_SETTINGS_FILE: files.settings,
  HELM_SESSION_FILE: join(iso, "session.json"),
  HELM_QUEUE_DIR: join(iso, "queue"),
  HELM_HOTLIST_FILE: files.hotlist,
  HELM_CONNECTIONS_FILE: join(iso, "connections.toml"),
  HELM_SAVED_SEARCHES_FILE: join(iso, "saved-searches.json"),
  HELM_FOLDER_SUGGESTIONS_FILE: files.suggestions,
  HELM_SUGGESTIONS_TRACE: "",
};

async function launch(port) {
  const child = spawn(bin, [start], { env: { ...process.env, ...env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}` }, stdio: "ignore" });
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
  await sleep(1500);
}
const query = (page, q) => page.evaluate(q => window.__TAURI_INTERNALS__.invoke("run_query", { query: q }), q);
const dispatch = (page, command) => page.evaluate(command => window.__TAURI_INTERNALS__.invoke("dispatch_command", { command }), command);
const total = async (page, source) => (await query(page, { FolderSearch: { query: { text: "", source, offset: 0, len: 1 } } })).FolderSearch.total;
async function panePath(page) {
  return page.evaluate(() => {
    const crumbs = [...document.querySelectorAll('[data-testid^="pane-left-breadcrumb-"]')];
    return crumbs.length ? crumbs[crumbs.length - 1].getAttribute("data-target") : null;
  });
}
async function visit(page, native) {
  const target = helmPath(native);
  await dispatch(page, { Navigate: { path: target } });
  const started = Date.now();
  while (Date.now() - started < 10_000) {
    if ((await panePath(page)) === target) return;
    await sleep(20);
  }
  throw new Error(`navigation to ${target} never landed`);
}
const p95 = values => [...values].sort((a, b) => a - b)[Math.ceil(values.length * 0.95) - 1];
const median = values => [...values].sort((a, b) => a - b)[Math.floor(values.length / 2)];
const round = value => Math.round(value * 10) / 10;

async function phase(name, on, port) {
  writeFileSync(files.settings, settings(on));
  const app = await launch(port);
  const { page } = app;
  try {
    // Recents are session-only, so each phase walks them again (oldest first).
    for (const dir of [...recents].reverse()) await visit(page, dir);
    await visit(page, start);
    await sleep(500);
    const counts = {
      favorites: await total(page, "favorites"),
      suggested: await total(page, "suggested"),
      recent: await total(page, "recent"),
      observation: (await query(page, { FolderSuggestions: { offset: 0, len: 1 } })).FolderSuggestions.total,
    };
    console.log(`${name} fixture counts ${JSON.stringify(counts)}`);
    await page.evaluate(() => document.querySelector('[data-testid="pane-left-rows"]')?.focus());
    const opens = [], driverOpens = [];
    const searches = { favorite: [], suggestion: [], recent: [], suggestedFilter: [] };
    for (let i = 0; i < SAMPLES; i += 1) {
      await page.evaluate(() => { window.__favoriteTiming = new Promise(resolve => {
        document.addEventListener("keydown", () => { const begun = performance.now(); const observer = new MutationObserver(() => {
          if (document.querySelectorAll('#favorites-results [role="option"]').length >= 50 && document.querySelector('.favorites-picker__results')?.getAttribute("aria-busy") === "false") {
            observer.disconnect(); requestAnimationFrame(() => resolve(performance.now() - begun));
          }
        }); observer.observe(document.body, { childList: true, subtree: true, attributes: true }); }, { capture: true, once: true });
      }); });
      const t = performance.now();
      await page.keyboard.press("Control+d");
      await page.waitForFunction(() => document.querySelectorAll('#favorites-results [role="option"]').length >= 50, null, { timeout: 15_000 });
      driverOpens.push(performance.now() - t);
      opens.push(await page.evaluate(() => window.__favoriteTiming));
      const timed = (text, source) => page.evaluate(async ({ text, source }) => {
        const begun = performance.now();
        await window.__TAURI_INTERNALS__.invoke("run_query", { query: { FolderSearch: { query: { text, source, offset: 0, len: 50 } } } });
        return performance.now() - begun;
      }, { text, source });
      searches.favorite.push(await timed(`Favorite ${pad((i * 37) % FAVORITES)}`, "all"));
      searches.suggestion.push(await timed(`s${pad((i * 23) % SUGGESTIONS)}`, "all"));
      searches.recent.push(await timed(`r${pad((i * 9) % RECENTS)}`, "all"));
      searches.suggestedFilter.push(await timed("", "suggested"));
      await page.keyboard.press("Escape");
      await page.waitForFunction(() => !document.querySelector('[data-testid="favorites-picker"][open]'), null, { timeout: 5_000 }).catch(() => {});
      await sleep(100);
    }
    const warm = opens.slice(1);
    return {
      phase: name,
      suggestions: on,
      counts,
      samples: SAMPLES,
      firstOpenMs: round(opens[0]),
      warmPickerP95Ms: round(p95(warm)),
      warmPickerMedianMs: round(median(warm)),
      driverPickerP95Ms: round(p95(driverOpens.slice(1))),
      searchP95Ms: Object.fromEntries(Object.entries(searches).map(([key, values]) => [key, round(p95(values.slice(1)))])),
      rawMs: { opens: opens.map(round), searches: Object.fromEntries(Object.entries(searches).map(([key, values]) => [key, values.map(round)])) },
    };
  } finally {
    await stop(app);
  }
}

const receipt = {
  date: new Date().toISOString(),
  platform: "Windows native Tauri / WebView2 (release binary)",
  binary: bin,
  hardware: { cpu: os.cpus()[0].model, cores: os.cpus().length, memoryGiB: +(os.totalmem() / 2 ** 30).toFixed(1), os: `${os.type()} ${os.release()}` },
  fixture: { favorites: FAVORITES, suggestions: SUGGESTIONS, recents: RECENTS },
  goals: { warmPickerP95Ms: 100, searchP95Ms: 50, source: "8b proposed goals; not P1 gates" },
  method: "native keydown to first animation frame after >= 50 loaded options with aria-busy=false; 1 first open + 20 warm; searches are native IPC run_query roundtrips over the cached collections (first sample dropped); driver timing reported separately",
  phases: [],
};
let failed = null;
try {
  receipt.phases.push(await phase("suggestions-on", true, 9441));
  receipt.phases.push(await phase("suggestions-off", false, 9442));
} catch (error) {
  failed = String(error?.stack ?? error);
  receipt.error = failed;
} finally {
  writeFileSync(join(out, "latency.json"), JSON.stringify(receipt, null, 2) + "\n");
  try { rmSync(base, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }); } catch (error) { console.warn(`fixture cleanup: ${error.code}`); }
}
for (const phase of receipt.phases) console.log(`LATENCY ${JSON.stringify({ ...phase, rawMs: undefined })}`);
const expected = { favorites: FAVORITES, recent: RECENTS };
const countsOk = receipt.phases.length === 2 && receipt.phases.every(phase =>
  phase.counts.favorites === expected.favorites && phase.counts.recent === expected.recent
  && (phase.suggestions ? phase.counts.suggested === SUGGESTIONS && phase.counts.observation === SUGGESTIONS : phase.counts.suggested === 0));
if (failed || !countsOk) {
  console.log(`FOLDER_SUGGESTIONS_LATENCY_FAILED ${failed ?? "fixture counts did not match"}`);
  process.exit(1);
}
console.log("FOLDER_SUGGESTIONS_LATENCY_DONE");
