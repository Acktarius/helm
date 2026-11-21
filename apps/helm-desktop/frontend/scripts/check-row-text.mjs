#!/usr/bin/env node
/**
 * Row-text clipping gate (UX-18) — does a row name keep its descenders?
 *
 * `.row__name` truncates with `overflow: hidden`, which clips at its own
 * line box. At the inherited `--line-tight` (1.2) the line box was 15.59px
 * while the font's content area needed 16px, so `g p q y` lost their tails
 * (`icon.png` read `icon.pnq`) in every pane and in Settings' Sample listing.
 *
 * Like `check-icon-clamp.mjs`, this is a browser measurement against the real
 * `tokens.css` and `base.css`: only layout knows whether a line box is tall
 * enough for the font it holds. For every density, the text's own glyph box
 * (a Range over the text node: the font's ascent + descent) must lie inside
 * its overflow-clipped cell, and the cell inside its row. Fractional
 * rectangles, not `scrollHeight`/`clientHeight`: those round to whole pixels
 * and called 15.59 vs 16 a tie.
 *
 * Usage: `npm run check:row-text`. Exits non-zero, naming each failing cell.
 */
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";

const styles = (name) =>
  readFileSync(fileURLToPath(new URL(`../src/styles/${name}`, import.meta.url)), "utf8");

const DENSITIES = ["default", "compact", "comfortable"];
/** Every overflow-clipped text cell a listing row renders. */
const CELLS = ["name", "extension", "modified", "hit-head"];

const PAGE = `<!doctype html>
<html>
  <head>
    <style>${styles("tokens.css")}</style>
    <style>${styles("base.css")}</style>
  </head>
  <body>
    <div class="pane panel" data-active="true">
      <div class="row row--file row--selected" id="row" style="height: var(--row-height)">
        <span class="row__name-cell">
          <span class="row__name" id="name">gypsy_quip.jpg</span>
          <span class="row__hit"><span class="row__hit-name">
            <span class="row__hit-name-head" id="hit-head">gypsy_quip</span>
            <span class="row__hit-name-tail">.jpg</span>
          </span></span>
        </span>
        <span class="row__extension" id="extension">jpg</span>
        <span class="row__size">1 KB</span>
        <span class="row__modified" id="modified">2026-07-09 12:34</span>
      </div>
    </div>
  </body>
</html>`;

const failures = [];
const browser = await chromium.launch();
try {
  const page = await browser.newPage();
  await page.setContent(PAGE);
  for (const density of DENSITIES) {
    const cells = await page.evaluate(
      ([density, ids]) => {
        const root = document.documentElement;
        if (density === "default") root.removeAttribute("data-density");
        else root.setAttribute("data-density", density);
        const row = document.getElementById("row").getBoundingClientRect();
        return ids.map((id) => {
          const el = document.getElementById(id);
          const rect = el.getBoundingClientRect();
          const range = document.createRange();
          range.selectNodeContents(el);
          const glyphs = range.getBoundingClientRect();
          return {
            id,
            clipped: Math.max(rect.top - glyphs.top, glyphs.bottom - rect.bottom),
            inside: rect.top >= row.top - 0.5 && rect.bottom <= row.bottom + 0.5,
          };
        });
      },
      [density, CELLS],
    );
    for (const cell of cells) {
      if (cell.clipped > 0.01) {
        failures.push(`density=${density} .${cell.id}: glyphs overflow the clipped cell by ` +
          `${cell.clipped.toFixed(2)}px — descenders are cut off`);
      }
      if (!cell.inside) failures.push(`density=${density} .${cell.id}: overflows its row`);
    }
  }
  if (failures.length > 0) {
    console.error("row-text check: FAIL");
    for (const failure of failures) console.error(`  - ${failure}`);
    process.exit(1);
  }
  console.log(`row-text check: PASS  (${DENSITIES.length} densities x ${CELLS.length} clipped text cells)`);
} finally {
  await browser.close();
}
