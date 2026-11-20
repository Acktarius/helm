/**
 * Pack dialog decisions (`file.pack`, Alt+F5 — UX-02).
 *
 * Core's `file.pack` takes `NameArgs { name }` only: it packs the chosen set
 * (marks, else the cursor row) into `<other pane folder>/<name>`, and the
 * name's extension picks the format (`pack_kind_from_name` in `helm-vfs`).
 * So the dialog collects one name; the destination is shown, not chosen, and
 * the format picker only rewrites the extension.
 */

export interface PackFormat {
  id: "zip" | "tar.gz" | "tar";
  label: string;
  extension: string;
}

const ZIP: PackFormat = { id: "zip", label: "ZIP (.zip)", extension: ".zip" };
const TAR_GZ: PackFormat = { id: "tar.gz", label: "TAR.GZ (.tar.gz)", extension: ".tar.gz" };
const TAR: PackFormat = { id: "tar", label: "TAR (.tar)", extension: ".tar" };

/** Exactly the destinations `helm-vfs` can encode — nothing else is offered. */
export const PACK_FORMATS: readonly PackFormat[] = [ZIP, TAR_GZ, TAR];

/** The format picked when the name has none. */
export const DEFAULT_PACK_FORMAT = ZIP;

/** The format `name` already ends in (`.tgz` counts as tar.gz), or null. */
export function packFormatOf(name: string): PackFormat | null {
  const lower = name.toLowerCase();
  if (lower.endsWith(".tar.gz") || lower.endsWith(".tgz")) return TAR_GZ;
  if (lower.endsWith(".tar")) return TAR;
  if (lower.endsWith(".zip")) return ZIP;
  return null;
}

function stripPackExtension(name: string): string {
  const lower = name.toLowerCase();
  for (const suffix of [".tar.gz", ".tgz", ".tar", ".zip"]) {
    if (lower.endsWith(suffix)) return name.slice(0, name.length - suffix.length);
  }
  return name;
}

/** Replace (or add) the archive extension so the name matches `format`. */
export function withPackFormat(name: string, format: PackFormat): string {
  return `${stripPackExtension(name.trim())}${format.extension}`;
}

/** Last segment of a display path (`/a/b` → `b`, `C:\x\y` → `y`). */
function lastSegment(path: string | null | undefined): string {
  if (path == null) return "";
  const parts = path.split(/[\\/]/).filter((part) => part.length > 0 && !/^[A-Za-z]:$/.test(part));
  return parts.at(-1) ?? "";
}

export interface PackDefaultInput {
  /** Core's `SelectionSummary.selected_count` for the active tab. */
  selectedCount: number;
  /** The active pane's cursor row as rendered (null on `..` or nothing). */
  cursor: { name: string; is_dir: boolean } | null;
  /** The active tab's folder path. */
  folderPath: string | null | undefined;
}

/**
 * Archive name prefilled in the dialog. Marks pack many items, so the
 * archive is named after the folder they live in; with no marks core packs
 * the cursor row, so the archive is named after it (a file loses its own
 * extension: `report.txt` → `report.zip`).
 */
export function defaultPackName(input: PackDefaultInput): string {
  let stem = "";
  if (input.selectedCount === 0 && input.cursor != null) {
    const { name, is_dir } = input.cursor;
    const dot = name.lastIndexOf(".");
    stem = !is_dir && dot > 0 ? name.slice(0, dot) : name;
  }
  if (stem.length === 0) stem = lastSegment(input.folderPath);
  if (stem.length === 0) stem = "archive";
  return `${stem}${DEFAULT_PACK_FORMAT.extension}`;
}

/**
 * Trim and validate a confirmed archive name for `Execute` args.
 *
 * A name without a packable extension gets `format`'s, so "out" with ZIP
 * picked becomes `out.zip` instead of a scan-time refusal. Empty names and
 * names with a path separator (core appends the name to the other pane's
 * folder as one segment) → null: the caller must not dispatch.
 */
export function confirmedPackArgs(raw: string, format: PackFormat): { name: string } | null {
  const trimmed = raw.trim();
  if (trimmed.length === 0 || /[\\/]/.test(trimmed)) return null;
  const name = packFormatOf(trimmed) != null ? trimmed : `${trimmed}${format.extension}`;
  if (stripPackExtension(name).length === 0) return null;
  return { name };
}
