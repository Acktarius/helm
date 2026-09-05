import { phosphorPaths } from "../icons/phosphor";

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
