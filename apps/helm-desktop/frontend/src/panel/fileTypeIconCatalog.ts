import { invoke } from "@tauri-apps/api/core";

import { phosphorPaths } from "../icons/phosphor";
import { ICON_BATCH_SIZE, type FileTypeRequest } from "./fileTypeIcons";
import { IconDataCache, iconStringBytes } from "./iconDataCache";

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
 * **once while its cached answer remains resident**, and one delivery has to serve every icon-size
 * choice and every display scale, so changing the size setting re-renders the
 * panes without asking the theme anything again. 48 is a standard freedesktop
 * icon size that covers the largest configurable icon at a 2x display scale;
 * SVG themes scale from it exactly and raster themes only ever downscale,
 * which is the direction that does not show artefacts.
 */
export const THEMED_ICON_REQUEST_PX = 48;

// Entry caps bound null answers and bookkeeping independently of image bytes.
const delivered = new IconDataCache<string | null>(512, iconStringBytes);
// Pending promises are separate from evictable results: neither byte pressure
// nor navigation can forget a request while another pane is still joining it.
const pending = new Map<string, Promise<string | null>>();
const MAX_PENDING_TYPES = 2 * ICON_BATCH_SIZE;
const MAX_TYPE_KEY_UNITS = 1024;

/** Resident types share artwork across panes; eviction permits a new delivery.
 * The return map has its own byte cap, so a large batch cannot bypass the store. */
export async function resolveThemed(
  requests: readonly FileTypeRequest[],
): Promise<ReadonlyMap<string, string>> {
  const unique = [...new Map(requests.slice(0, ICON_BATCH_SIZE)
    .filter(({ key }) => key.length <= MAX_TYPE_KEY_UNITS)
    .map(request => [request.key, request])).values()];
  let wanted = unique.filter(({ key }) => !delivered.has(key) && !pending.has(key));
  // Backpressure waits for capacity; it never caches a temporary busy state as
  // a missing icon. Normal two-pane scheduling fits exactly in this bound.
  while (pending.size + wanted.length > MAX_PENDING_TYPES) {
    await Promise.race(pending.values());
    wanted = unique.filter(({ key }) => !delivered.has(key) && !pending.has(key));
  }
  let asked: Promise<void> | undefined;
  if (wanted.length > 0) {
    const batch = new IconDataCache<string | null>(ICON_BATCH_SIZE, iconStringBytes);
    asked = (async () => {
      try {
        const resolved = await invoke<{ key: string; src: string }[]>("resolve_file_type_icons", {
          requests: wanted.map(({ key, name, is_dir }) => ({ key, name, ...(is_dir ? { is_dir: true } : {}) })),
          sizePx: THEMED_ICON_REQUEST_PX,
        });
        for (const { key } of wanted) {
          const src = resolved.find(answer => answer.key === key)?.src ?? null;
          if (!batch.set(key, src)) batch.set(key, null);
        }
        for (const [key, src] of batch.snapshot()) delivered.set(key, src);
      } catch (error) {
        for (const { key } of wanted) delivered.set(key, null);
        throw error;
      }
    })();
    for (const { key } of wanted) {
      pending.set(key, asked.then(() => batch.get(key) ?? null, () => null));
    }
    // Register cleanup after the promises, including synchronous invoke failure.
    const release = () => { for (const { key } of wanted) pending.delete(key); };
    void asked.then(release, release);
  }
  // Capture shared promises before settlement deletes their pending entries.
  const answers = unique.map(({ key }) => [key, pending.get(key) ?? delivered.get(key)] as const);
  if (asked) await asked;
  const art = new IconDataCache<string>(ICON_BATCH_SIZE, iconStringBytes);
  for (const [key, answer] of answers) {
    const src = await answer;
    if (src) art.set(key, src);
  }
  return art.snapshot();
}
