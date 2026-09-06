import { invoke } from "@tauri-apps/api/core";

import { phosphorPaths } from "../icons/phosphor";
import type { FileTypeRequest } from "./fileTypeIcons";

// Bundled, authored type marks on Helm's existing Phosphor file outline.
// Same 256-unit grid, 16-unit strokes and currentColor as the generic glyph.
// This module is loaded only after the bounded rows have already rendered.
const marks = {
  text: "M80 120H176V136H80ZM80 152H176V168H80ZM80 184H144V200H80Z",
  code: "M100 116L112 128L84 156L112 184L100 196L60 156ZM156 116L196 156L156 196L144 184L172 156L144 128Z",
  image: "M72 192L108 140L132 168L152 144L184 192ZM176 120A12 12 0 1 1 152 120A12 12 0 1 1 176 120Z",
  audio: "M120 112H176V128H136V180A24 20 0 1 1 120 161Z",
  video: "M96 112L176 156L96 200Z",
  archive: "M112 112H128V128H112ZM128 128H144V144H128ZM112 144H128V160H112ZM128 160H144V176H128ZM112 176H128V192H112Z",
  pdf: "M88 112H132A32 32 0 0 1 132 176H104V200H88ZM104 128V160H132A16 16 0 0 0 132 128Z",
  table: "M72 112H184V200H72ZM88 128V144H112V128ZM128 128V144H168V128ZM88 160V184H112V160ZM128 160V184H168V160Z",
};
const groups: [keyof typeof marks, string][] = [
  ["text", "txt md markdown log rst rtf"],
  ["code", "rs js jsx ts tsx mjs cjs json toml yaml yml xml html css scss py sh bash c h cpp hpp go java rb php sql"],
  ["image", "png jpg jpeg gif webp svg avif bmp ico tiff tif heic"],
  ["audio", "mp3 wav flac ogg m4a aac opus"],
  ["video", "mp4 webm mov mkv avi m4v"],
  ["archive", "zip gz bz2 xz tar 7z rar zst"],
  ["pdf", "pdf"],
  ["table", "csv tsv xls xlsx ods"],
];
const artwork = new Map(groups.flatMap(([kind, extensions]) =>
  extensions.split(" ").map((extension) => [extension, phosphorPaths.file + marks[kind]] as const),
));

export function lookup(extension: string): string | null {
  return artwork.get(extension) ?? null;
}

// ------------------------------------------------- the system icon theme ---
/**
 * The pixel size Helm asks the system icon theme for.
 *
 * Deliberately larger than any icon size Helm displays: an icon is delivered
 * **once per type per session**, and one delivery has to serve every icon-size
 * choice and every display scale, so changing the size setting re-renders the
 * panes without asking the theme anything again. 48 is a standard freedesktop
 * icon size that covers the largest configurable icon at a 2x display scale;
 * SVG themes scale from it exactly and raster themes only ever downscale,
 * which is the direction that does not show artefacts.
 */
export const THEMED_ICON_REQUEST_PX = 48;

/**
 * How many answered types this session keeps.
 *
 * Every other bound in this path is explicit — the pane cache at 64, the
 * frontend batch at 16, the command's own refusal at 32, the platform cache's
 * retained bytes — and this map should not be the exception. A directory tree
 * of hash-suffixed build artefacts makes almost every row a novel extension,
 * and an unbounded memo there grows one entry per type for the life of the
 * webview while holding base64 payloads.
 *
 * 512 is chosen against the thing it must cover: a pane window is 200 rows,
 * so the map holds more distinct types than two full panes can show, and a
 * user browsing ordinary trees never reaches it. Eviction is oldest-first,
 * and evicting is always safe — it costs one repeat round trip for a type
 * that has not been seen in a long time, never a wrong icon.
 */
const DELIVERED_LIMIT = 512;

/**
 * Types this session has already asked the shell about, and what came back:
 * a settled `string` (the themed artwork), a settled `null` ("the theme has
 * no icon for this type", which includes a system with no readable icon theme
 * at all), or the in-flight promise of one of those.
 *
 * The promise arm is what makes "at most one delivery per distinct type" hold
 * *while an ask is outstanding*. Both panes mount together and commonly list
 * overlapping types, so recording only the settled answer let two panes have
 * the same key in flight at once and each pay for its own round trip. The
 * intent is recorded the moment it is formed, so the second pane awaits the
 * first pane's answer instead of asking again.
 *
 * Module state on purpose: it is what makes the claim true across every pane,
 * tab and window, where a per-pane cache would ask again for each one.
 */
const delivered = new Map<string, string | null | Promise<string | null>>();

/** Record an answer (or the promise of one), evicting oldest-first at the
 *  bound. Re-setting an existing key keeps its original position, which is
 *  what settling an in-flight entry should do — it was already counted. */
function remember(key: string, answer: string | null | Promise<string | null>): void {
  delivered.set(key, answer);
  while (delivered.size > DELIVERED_LIMIT) {
    const oldest = delivered.keys().next();
    if (oldest.done) break;
    delivered.delete(oldest.value);
  }
}

/**
 * Themed artwork for a bounded batch of file types.
 *
 * Called by `fileTypeIcons.ts`'s pane controller, which has already reduced
 * its visible window to distinct types. Types absent from the result have no
 * themed icon and keep the bundled artwork {@link lookup} supplies.
 */
export async function resolveThemed(
  requests: readonly FileTypeRequest[],
): Promise<ReadonlyMap<string, string>> {
  const wanted = requests.filter((request) => !delivered.has(request.key));
  if (wanted.length > 0) {
    // One promise per batch, recorded against every key it will answer,
    // *before* the first await — so a second pane asking for any of these
    // keys in the same tick joins this ask rather than starting its own.
    const asked = (async () => {
      try {
        const resolved = await invoke<{ key: string; src: string }[]>("resolve_file_type_icons", {
          requests: wanted.map(({ key, name }) => ({ key, name })),
          sizePx: THEMED_ICON_REQUEST_PX,
        });
        const bySrc = new Map(resolved.map(({ key, src }) => [key, src]));
        for (const { key } of wanted) remember(key, bySrc.get(key) ?? null);
      } catch (error) {
        // A system with no icon theme, or a shell that could not be asked, is
        // ordinary operation. Remember the absence so these types are never
        // asked again this session, then let the caller drop the batch back to
        // bundled artwork — which is what its rejection branch does.
        for (const { key } of wanted) remember(key, null);
        throw error;
      }
    })();
    // A rejection is delivered to whoever awaits it below; this handler only
    // stops the shared promise from being an unhandled rejection for the
    // panes that merely joined it.
    for (const { key } of wanted) {
      remember(key, asked.then(() => resolvedValue(key), () => null));
    }
    await asked;
  }
  const art = new Map<string, string>();
  for (const { key } of requests) {
    // Every key is either settled by now or in flight from another caller.
    const answer = delivered.get(key);
    const src = answer instanceof Promise ? await answer : answer;
    if (src) art.set(key, src);
  }
  return art;
}

/** The settled answer for `key` after its batch resolved — used to turn the
 *  shared in-flight promise into this key's own value. */
function resolvedValue(key: string): string | null {
  const answer = delivered.get(key);
  return answer instanceof Promise ? null : answer ?? null;
}

