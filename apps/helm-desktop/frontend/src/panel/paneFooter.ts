import type { Row } from "../generated/api";
import { formatBytes } from "./format";

/** Footer count/selection line from the bounded window plus the tab total. */
export function paneSelectionSummary(input: {
  total: number;
  selectedRows: ReadonlyArray<Pick<Row, "is_dir" | "size" | "selected">>;
}): string {
  const selected = input.selectedRows.filter((row) => row.selected);
  if (selected.length === 0) {
    return `${input.total} ${input.total === 1 ? "item" : "items"}`;
  }
  const files = selected.filter((row) => !row.is_dir);
  const folders = selected.length - files.length;
  let count: string;
  if (folders === 0) {
    count = `${files.length} ${files.length === 1 ? "file" : "files"} selected`;
  } else if (files.length === 0) {
    count = `${folders} ${folders === 1 ? "folder" : "folders"} selected`;
  } else {
    count = `${selected.length} items selected`;
  }
  if (files.length === 0) return count;
  const bytes = files.reduce((sum, row) => sum + row.size, 0);
  return `${count} · ${formatBytes(bytes)}`;
}
