import type { Command, PaneChromeSnapshot, SortKey } from "../generated/api";

export type VisibleSortKey = "Name" | "Size" | "Mtime";

export interface SortHeaderModel {
  key: VisibleSortKey;
  visibleLabel: string;
  visibleIndicator: "↑" | "↓" | "";
  accessibleName: string;
  pressed: boolean;
}

const labels: Record<VisibleSortKey, string> = {
  Name: "Name",
  Size: "Size",
  Mtime: "Modified",
};

/** Project core sort state onto the three visible controls without local state. */
export function paneSortHeaders(chrome: PaneChromeSnapshot): SortHeaderModel[] {
  const activeVisibleKey: VisibleSortKey = chrome.sort_key === "Ext" ? "Name" : chrome.sort_key;
  const direction = chrome.sort_direction === "Asc" ? "ascending" : "descending";
  const indicator = chrome.sort_direction === "Asc" ? "↑" : "↓";

  return (["Name", "Size", "Mtime"] as const).map((key) => {
    const pressed = key === activeVisibleKey;
    const coreLabel = chrome.sort_key === "Ext" ? "Extension" : labels[activeVisibleKey];
    const label = labels[key];
    return {
      key,
      pressed,
      visibleIndicator: pressed ? indicator : "",
      visibleLabel: pressed && chrome.sort_key === "Ext" ? `${label} · Extension` : label,
      accessibleName: pressed
        ? `${label}, sorted by ${coreLabel} ${direction}`
        : `${label}, current sort is ${coreLabel} ${direction}`,
    };
  });
}

/** Registered semantic action; omitted direction leaves same-key toggling to core. */
export function sortHeaderCommand(key: SortKey): Command {
  return { Execute: { id: "view.sort", args: { key } } };
}
