import type { Row } from "../generated/api";

/** Presentation only; full row.name remains the identity and accessible name. */
export function fileNameParts(row: Pick<Row, "name" | "is_dir">): { stem: string; extension: string } {
  const dot = row.name.lastIndexOf(".");
  if (row.is_dir || dot <= 0 || dot === row.name.length - 1) {
    return { stem: row.name, extension: "" };
  }
  return { stem: row.name.slice(0, dot), extension: row.name.slice(dot + 1) };
}
