// Checks the Windows icon default in the real helm-desktop, through WebView2
// remote debugging. Uses an isolated profile and its own folders, and one
// temporary file type under HKCU that it removes at the end.
//
//   node openspec/changes/.../windows-icons-native.mjs --bin <helm-desktop.exe> --out <dir>
import { createRequire } from "node:module";
import { spawn, execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const { chromium } = createRequire(resolve("apps/helm-desktop/frontend/package.json"))("playwright-core");
const args = Object.fromEntries(process.argv.slice(2).join(" ").split("--").filter(Boolean).map((a) => a.trim().split(" ")));
const bin = resolve(args.bin);
const out = resolve(args.out);
mkdirSync(out, { recursive: true });

let failed = 0;
const check = (name, ok, detail) => {
  if (!ok) failed += 1;
  console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail === undefined ? "" : `  ${JSON.stringify(detail)}`}`);
};
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

const base = mkdtempSync(join(tmpdir(), "helm-icons-"));
const work = join(base, "work");
const types = "txt pdf docx xlsx pptx zip png jpg gif bmp html xml json css js ps1 bat cmd ini log dll reg url mp3 wav rtf".split(" ");
for (const folder of ["first", "second"]) {
  mkdirSync(join(work, folder), { recursive: true });
  for (const type of types) writeFileSync(join(work, folder, `sample.${type}`), "");
  writeFileSync(join(work, folder, "book.helmtestbook"), "");
  writeFileSync(join(work, folder, "nothing.helmtestnone"), "");
}
const reg = (...a) => execFileSync("reg", a, { stdio: "ignore" });
const keys = ["HKCU\\Software\\Classes\\.helmtestbook", "HKCU\\Software\\Classes\\HelmTest.Book"];

async function run(label, port, settingsText) {
  const dir = join(base, label);
  mkdirSync(dir);
  const settings = join(dir, "settings.toml");
  if (settingsText) writeFileSync(settings, settingsText);
  const child = spawn(bin, [work], {
    stdio: "ignore",
    env: {
      ...process.env,
      HELM_SETTINGS_FILE: settings,
      HELM_SESSION_FILE: join(dir, "session.json"),
      HELM_QUEUE_DIR: join(dir, "queue"),
      HELM_HOTLIST_FILE: join(dir, "hotlist.toml"),
      HELM_CONNECTIONS_FILE: join(dir, "connections.toml"),
      HELM_SAVED_SEARCHES_FILE: join(dir, "saved-searches.json"),
      HELM_FOLDER_SUGGESTIONS_FILE: join(dir, "suggestions.toml"),
      WEBVIEW2_USER_DATA_FOLDER: join(dir, "webview"),
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}`,
    },
  });
  try {
    let browser;
    for (let i = 0; i < 80 && !browser; i += 1) {
      browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`).catch(() => undefined);
      if (!browser) await sleep(500);
    }
    if (!browser) throw new Error("the app window never answered");
    let page;
    for (let i = 0; i < 40 && !page; i += 1) {
      page = browser.contexts().flatMap((c) => c.pages())[0];
      if (!page) await sleep(250);
    }
    const rows = '[data-testid="pane-left-rows"]';
    await page.waitForSelector(`${rows} [aria-label="first"]`, { timeout: 30_000 });
    // A new profile opens with an introduction in front of the panes.
    for (let i = 0; i < 5 && await page.evaluate(() => !!document.querySelector("dialog[open]")); i += 1) {
      await page.keyboard.press("Escape");
      await sleep(300);
    }
    const enter = async (folder) => {
      await page.evaluate((selector) => {
        const start = performance.now();
        window.__icons = { rows: null, last: null, frames: 0 };
        let images = -1;
        const step = () => {
          const pane = document.querySelector(selector);
          if (pane?.querySelector('[aria-label="sample.txt"]')) {
            const now = performance.now() - start;
            window.__icons.rows ??= now;
            const count = pane.querySelectorAll("img.row__icon").length;
            if (count !== images) { images = count; window.__icons.last = now; }
          }
          if (performance.now() - start < 6000) requestAnimationFrame(step);
          else window.__icons.done = true;
        };
        requestAnimationFrame(step);
      }, rows);
      await page.dblclick(`${rows} [aria-label="${folder}"] .row__name`);
      await page.waitForFunction(() => window.__icons.done, null, { timeout: 15_000 });
      const timing = await page.evaluate(() => window.__icons);
      const icons = await page.evaluate((selector) => ({
        dpr: devicePixelRatio,
        cells: Object.fromEntries([...document.querySelectorAll(`${selector} .row:not(.row--parent)`)].map((row) => {
          const img = row.querySelector("img.row__icon");
          const svg = row.querySelector("svg.row__icon");
          return [row.getAttribute("aria-label"), img ? { px: img.naturalWidth, shown: img.getBoundingClientRect().width }
            : { role: svg?.dataset.iconRole, set: svg?.dataset.iconSet }];
        })),
      }), rows);
      await page.screenshot({ path: join(out, `${label}-${folder}.png`) });
      return { timing: { rows: Math.round(timing.rows), icons: Math.round(timing.last) }, ...icons };
    };
    const back = async () => {
      await page.dblclick(`${rows} .row--parent`);
      await page.waitForSelector(`${rows} [aria-label="second"]`, { timeout: 10_000 });
    };
    const first = await enter("first");
    await back();
    const second = await enter("second");
    return { first, second, settings: existsSync(settings) ? readFileSync(settings, "utf8") : null };
  } finally {
    // Only this run's own process tree.
    try { execFileSync("taskkill", ["/T", "/F", "/PID", String(child.pid)], { stdio: "ignore" }); } catch { /* already gone */ }
    await sleep(500);
  }
}

try {
  reg("add", `${keys[0]}\\OpenWithProgids`, "/v", "HelmTest.Book", "/t", "REG_SZ", "/d", "", "/f");
  reg("add", `${keys[1]}\\DefaultIcon`, "/ve", "/t", "REG_SZ", "/d", `${process.env.SystemRoot}\\System32\\shell32.dll,3`, "/f");

  const fresh = await run("new-profile", 9341, null);
  const { cells, dpr } = fresh.first;
  const images = Object.entries(cells).filter(([, cell]) => cell.px);
  check("a new profile shows Windows icons", images.length >= 20, { images: images.length, without: Object.keys(cells).filter((name) => !cells[name].px) });
  check("icons arrive at the size shown", images.every(([, cell]) => cell.px === Math.round(cell.shown * dpr)), { dpr, px: [...new Set(images.map(([, c]) => c.px))] });
  check("a program in the open-with list supplies the icon", !!cells["book.helmtestbook"]?.px, cells["book.helmtestbook"]);
  check("a type without any icon keeps Helm's artwork", cells["nothing.helmtestnone"]?.role === "file", cells["nothing.helmtestnone"]);

  const old = await run("existing-profile", 9342, 'version = 1\n[ui]\nfirst_run_seen = true\ntheme = "night-helm"\n');
  const kept = Object.values(old.first.cells);
  check("an existing profile keeps Outline", kept.length > 20 && kept.every((cell) => cell.set === "outline"), { rows: kept.length });

  console.log("ms after opening the folder:", JSON.stringify({
    "System, first time": fresh.first.timing, "System, same types again": fresh.second.timing,
    "Outline, first time": old.first.timing, "Outline, again": old.second.timing,
  }));
} finally {
  for (const key of keys) try { reg("delete", key, "/f"); } catch { /* not created */ }
  try { rmSync(base, { recursive: true, force: true, maxRetries: 5, retryDelay: 500 }); } catch (error) { console.log("left behind:", base, error.code); }
}
process.exit(failed ? 1 : 0);
