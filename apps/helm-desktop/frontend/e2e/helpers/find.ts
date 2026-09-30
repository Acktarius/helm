/**
 * Shared helpers for the expanded-Find native acceptance specs
 * (workspace-find-redesign task 7.8): `find-saved-searches`,
 * `find-criteria-coverage` and `find-preview-layout`.
 *
 * The fixture is generated here, so every expected number is derived from
 * the files written below — never typed into a spec:
 *
 *   listing/ (the launch root)
 *     docs/guide.txt        "…needle…" on line 2
 *     docs/readme.md
 *     docs/sub/deep.txt     "…needle…" on line 3
 *     src/main.rs, src/util.rs        (util.rs holds the needle)
 *     build/out.txt         needle — a folder the exclusion tests prune
 *     node_modules/pkg/dep.txt        needle — likewise
 *     data/latin1.txt       invalid UTF-8: a content search cannot read it
 *     blobs/blob-00..59.bin 60 binary files (NUL byte): skipped by a content
 *                           search, more than one page of skipped details
 *   extra/                  a second search folder outside the listing
 *     other.txt, nested/deep2.txt
 *
 * Domain outcomes are read from core through the same `run_query` bridge the
 * webview uses (FindStatus / Find / FindResults / FindSkipped), and from the
 * files the app writes (saved-searches.json and its recent-history sibling),
 * so a spec asserts what happened, not only what the page says.
 *
 * Linux / WebKitGTK only, like every native spec here (see e2e/README.md).
 */
import { mkdir, mkdtemp, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";

import type { BrowserPageAdapter, TauriPage } from "@srsholmes/tauri-playwright";

import { expect } from "../fixtures.ts";
import type { SmokeFixture } from "./fixture.ts";

export const PLACEHOLDER_MARKER = "helm-frontend-not-built";
export const ATTACH_TIMEOUT_MS = 45_000;
export const ASSERT_TIMEOUT_MS = 30_000;

/** Files the name search `*.txt` finds under the launch root, by relative path. */
export const TXT_UNDER_ROOT = [
  "build/out.txt",
  "data/latin1.txt",
  "docs/guide.txt",
  "docs/sub/deep.txt",
  "node_modules/pkg/dep.txt",
] as const;
/** Files the content search `needle` finds under the launch root. */
export const NEEDLE_UNDER_ROOT = [
  "build/out.txt",
  "docs/guide.txt",
  "docs/sub/deep.txt",
  "node_modules/pkg/dep.txt",
  "src/util.rs",
] as const;
export const BINARY_FILE_COUNT = 60;
/** The `docs/guide.txt` line that carries the needle (1-based). */
export const GUIDE_NEEDLE_LINE = 2;

export interface FindFixture extends SmokeFixture {
  /** A second search folder next to the listing (holds `other.txt`, `nested/deep2.txt`). */
  extra: string;
  /** What `HELM_SAVED_SEARCHES_FILE` points at (see helpers/app.ts). */
  savedFile: string;
  /** Recent-search history: the saved-searches file's sibling. */
  recentFile: string;
}

export async function createFindFixture(): Promise<FindFixture> {
  const isolation = await mkdtemp(join(tmpdir(), "helm-pw-find-"));
  const root = join(isolation, "listing");
  const extra = join(isolation, "extra");
  const put = async (base: string, relative: string, body: string | Buffer) => {
    const file = join(base, relative);
    await mkdir(join(file, ".."), { recursive: true });
    await writeFile(file, body);
  };

  await put(root, "docs/guide.txt", "guide\nthe needle is here on line two\n");
  await put(root, "docs/readme.md", "# readme\n");
  await put(root, "docs/sub/deep.txt", "deep\ndeeper\nthe needle deep down\n");
  await put(root, "src/main.rs", "fn main() {}\n");
  await put(root, "src/util.rs", "fn needle() {}\n");
  await put(root, "build/out.txt", "build output with a needle\n");
  await put(root, "node_modules/pkg/dep.txt", "dependency needle\n");
  await put(root, "data/latin1.txt", Buffer.from([0xff, 0xfe, 0xfd, 0x0a, 0xc3, 0x28]));
  for (let i = 0; i < BINARY_FILE_COUNT; i += 1) {
    await put(root, `blobs/blob-${String(i).padStart(2, "0")}.bin`, Buffer.from([0x00, 0x01, 0x02, 0x6e, 0x65]));
  }
  await put(extra, "other.txt", "other needle\n");
  await put(extra, "nested/deep2.txt", "deep two\n");

  const settingsFile = join(isolation, "settings.toml");
  await writeFile(settingsFile, 'version = 1\n[ui]\ntheme = "dark"\nfirst_run_seen = true\n', "utf8");
  return {
    root,
    entryNames: ["blobs", "build", "data", "docs", "node_modules", "src"],
    isolation,
    settingsFile,
    extra,
    savedFile: join(isolation, "saved-searches.json"),
    recentFile: join(isolation, "saved-searches.recent.json"),
  };
}

/**
 * The main window's page, once the panes have rows (no placeholder frontend).
 * The fixture's `tauriPage` is typed as a Tauri page or the browser adapter
 * (`waitForWindow` exists only on the former); these specs run in tauri mode.
 */
export async function attachMainWindow(fixturePage: TauriPage | BrowserPageAdapter): Promise<TauriPage> {
  const tauriPage = fixturePage as TauriPage;
  const page = await tauriPage.waitForWindow((window) => window.label === "main" || Boolean(window.visible), {
    timeout: 60_000,
  });
  expect((await page.content()).includes(PLACEHOLDER_MARKER)).toBe(false);
  await page.waitForSelector('[data-testid="pane-left"]', 30_000);
  await expect(page.getByTestId("pane-left-rows").locator(".row").first()).toBeVisible({ timeout: 30_000 });
  return page;
}

/** One saved-search entry as stored on disk. */
export interface StoredSearch {
  name: string;
  criteria: Record<string, unknown>;
}

/** Drives the Find dialog and reads core's answers for one desktop page. */
export class FindDriver {
  constructor(readonly page: TauriPage) {}

  static sel(id: string): string {
    return `[data-testid="${id}"]`;
  }

  tid(id: string) {
    return this.page.locator(FindDriver.sel(id));
  }

  async text(id: string): Promise<string> {
    return (((await this.page.locator(FindDriver.sel(id)).textContent()) ?? "").replace(/\s+/g, " ")).trim();
  }

  async count(id: string): Promise<number> {
    return this.page.locator(FindDriver.sel(id)).count();
  }

  /** `run_query` through the webview's own bridge — core's authoritative answer. */
  async query<T = any>(query: unknown): Promise<T> {
    return (await this.page.evaluate(
      `window.__TAURI_INTERNALS__.invoke("run_query", {query: ${JSON.stringify(query)}})`,
    )) as T;
  }

  async status(): Promise<any> {
    return (await this.query({ FindStatus: {} })).FindStatus;
  }

  /** Every hit of the current search in discovery order (core paths). */
  async hits(): Promise<string[]> {
    const found = await this.query({ Find: { offset: 0, len: 500 } });
    return found.Find.window.rows.map((row: { name: string }) => row.name);
  }

  async rowCount(): Promise<number> {
    return (await this.page.evaluate(
      `document.querySelectorAll('[data-testid="find-results"] [role="option"]').length`,
    )) as number;
  }

  async activeTestId(): Promise<string | null> {
    return (await this.page.evaluate(`document.activeElement?.getAttribute("data-testid") ?? null`)) as string | null;
  }

  async footer(): Promise<string> {
    return this.text("find-footer");
  }

  /** Wait until the footer's text matches `pattern` (a RegExp source). */
  async waitFooter(pattern: RegExp, timeout = ASSERT_TIMEOUT_MS): Promise<void> {
    await this.page.waitForFunction(
      `new RegExp(${JSON.stringify(pattern.source)}).test(document.querySelector('[data-testid="find-footer"]')?.textContent ?? "")`,
      timeout,
    );
  }

  /** The search has ended, however it ended. */
  async waitIdle(): Promise<void> {
    await this.waitFooter(/^(Complete|Finished|No matches|Stopped|Failed)/);
  }

  async waitFeedback(tone: "success" | "error", pattern?: RegExp): Promise<string> {
    await this.page.waitForFunction(
      `(() => { const el = document.querySelector('[data-testid="find-saved-feedback"]'); return el != null && el.getAttribute("data-tone") === ${JSON.stringify(
        tone,
      )}${pattern ? ` && new RegExp(${JSON.stringify(pattern.source)}, ${JSON.stringify(pattern.flags)}).test(el.textContent ?? "")` : ""}; })()`,
      ASSERT_TIMEOUT_MS,
    );
    return this.text("find-saved-feedback");
  }

  async open(): Promise<void> {
    if ((await this.count("find-overlay")) > 0) return;
    await this.page.keyboard.press("Alt+F7");
    await expect(this.tid("find-overlay"), "Alt+F7 did not open Find").toBeVisible({ timeout: 15_000 });
  }

  async close(): Promise<void> {
    if ((await this.count("find-overlay")) === 0) return;
    await this.tid("find-close").click();
    await expect(this.tid("find-overlay")).toHaveCount(0, { timeout: 10_000 });
  }

  async goto(tab: "search" | "advanced" | "saved"): Promise<void> {
    await this.tid(tab === "search" ? "find-tab-search" : tab === "saved" ? "find-tab-saved" : "find-advanced-toggle").click();
  }

  /** Every criterion back to its default (results are kept by design). */
  async reset(): Promise<void> {
    await this.open();
    await this.goto("saved");
    await this.tid("find-reset-criteria").click();
    await this.goto("search");
  }

  /** Fill Search-page fields and press Search; waits for the search to end. */
  async search(fields: { name?: string; content?: string; root?: string }, wait = true): Promise<void> {
    if (fields.root != null) await this.tid("find-root-input").fill(fields.root);
    await this.tid("find-name-input").fill(fields.name ?? "");
    await this.tid("find-content-input").fill(fields.content ?? "");
    await this.tid("find-start").click();
    if (wait) await this.waitIdle();
  }

  /** Add a folder to the custom list the way a user does. */
  async addRoot(path: string): Promise<void> {
    await this.tid("find-root-input").fill(path);
    await this.tid("find-root-add").click();
  }

  savedRow(name: string) {
    return this.page.locator(`[data-testid="find-saved-row"][data-name=${JSON.stringify(name)}]`);
  }

  /** Percent of each named control that is visible now and whether it is reachable by scrolling. */
  async reach(): Promise<LayoutReach> {
    return (await this.page.evaluate(LAYOUT_REACH_SCRIPT)) as LayoutReach;
  }
}

export interface LayoutReach {
  visibleNow: Record<string, number | null>;
  reachable: Record<string, boolean | null>;
  dialog: [number, number];
  dialogFits: boolean;
  dialogScrollsSideways: boolean;
  fontSize: string;
}

/**
 * A control is *reachable* when a user can bring it fully into view: the
 * scrollers (overflow auto/scroll) may be scrolled, but a container that
 * clips without scrolling (overflow hidden) cannot be moved by a user, so a
 * control that only appears after scrolling one of those is not reachable.
 */
export const LAYOUT_REACH_SCRIPT = `(() => {
  const shown = (el) => {
    const r = el.getBoundingClientRect();
    if (r.width === 0 || r.height === 0) return 0;
    let { left, right, top, bottom } = r;
    left = Math.max(left, 0); top = Math.max(top, 0);
    right = Math.min(right, innerWidth); bottom = Math.min(bottom, innerHeight);
    for (let a = el.parentElement; a; a = a.parentElement) {
      const s = getComputedStyle(a);
      if (s.overflowX === "visible" && s.overflowY === "visible") continue;
      const b = a.getBoundingClientRect();
      if (s.overflowX !== "visible") { left = Math.max(left, b.left); right = Math.min(right, b.right); }
      if (s.overflowY !== "visible") { top = Math.max(top, b.top); bottom = Math.min(bottom, b.bottom); }
    }
    const area = Math.max(0, right - left) * Math.max(0, bottom - top);
    return Math.round((area / (r.width * r.height)) * 100);
  };
  const reachable = (el) => {
    const hidden = [];
    for (let a = el.parentElement; a; a = a.parentElement) {
      const s = getComputedStyle(a);
      if (/(hidden|clip)/.test(s.overflowX) || /(hidden|clip)/.test(s.overflowY)) hidden.push([a, a.scrollLeft, a.scrollTop]);
    }
    el.scrollIntoView({ block: "nearest", inline: "nearest" });
    const moved = hidden.filter(([a, l, t]) => a.scrollLeft !== l || a.scrollTop !== t);
    for (const [a, l, t] of hidden) { a.scrollLeft = l; a.scrollTop = t; }
    return moved.length === 0 && shown(el) >= 98;
  };
  const dlg = document.querySelector('[data-testid="find-overlay"]');
  const d = dlg.getBoundingClientRect();
  const controls = {
    title: ".find-overlay__header h2",
    close: '[data-testid="find-close"]',
    status: '[data-testid="find-footer"]',
    search: '[data-testid="find-start"]',
    preview: '[data-testid="find-preview-toggle"]',
    copyPath: '[data-testid="find-copy-path"]',
    showInPane: '[data-testid="find-feed"]',
    jump: '[data-testid="find-jump"]',
    pagePrev: '[data-testid="find-page-prev"]',
    pageNext: '[data-testid="find-page-next"]',
  };
  const visibleNow = {};
  for (const [name, sel] of Object.entries(controls)) {
    const el = document.querySelector(sel);
    visibleNow[name] = el instanceof HTMLElement ? shown(el) : null;
  }
  const reach = {};
  for (const [name, sel] of Object.entries(controls)) {
    const el = document.querySelector(sel);
    reach[name] = el instanceof HTMLElement ? reachable(el) : null;
  }
  return {
    visibleNow,
    reachable: reach,
    dialog: [Math.round(d.width), Math.round(d.height)],
    dialogFits: d.left >= -0.5 && d.top >= -0.5 && d.right <= innerWidth + 0.5 && d.bottom <= innerHeight + 0.5,
    dialogScrollsSideways: dlg.scrollWidth > dlg.clientWidth + 1,
    fontSize: getComputedStyle(document.documentElement).fontSize,
  };
})()`;
