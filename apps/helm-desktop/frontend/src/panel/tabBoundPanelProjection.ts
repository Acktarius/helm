import { createSignal } from "solid-js";
import type { PaneChromeSnapshot, WindowResult } from "../generated/api";
import type { WindowRequest } from "./window";

interface StoredPanelProjection {
  tab: number;
  chrome: PaneChromeSnapshot;
  window: WindowResult;
  held: WindowRequest;
}

interface StoredDraft {
  tab: number;
  value: string;
}

/** Keeps a mounted panel's last projection visible only for its owning tab. */
export function createTabBoundPanelProjection(activeTab: () => number) {
  const [stored, setStored] = createSignal<StoredPanelProjection | null>(null);
  const [storedDraft, setStoredDraft] = createSignal<StoredDraft | null>(null);
  const current = () => {
    const value = stored();
    return value?.tab === activeTab() ? value : null;
  };
  return {
    chrome: () => current()?.chrome ?? null,
    window: () => current()?.window ?? null,
    held: () => current()?.held ?? null,
    draft: () => {
      const value = storedDraft();
      return value?.tab === activeTab() ? value.value : "";
    },
    editDraft(value: string): void {
      setStoredDraft({ tab: activeTab(), value });
    },
    publish(tab: number, chrome: PaneChromeSnapshot, window: WindowResult, held: WindowRequest, chromeFresh = true): void {
      if (tab !== activeTab()) return;
      setStored({ tab, chrome, window, held });
      if (chromeFresh) setStoredDraft({ tab, value: chrome.filter ?? "" });
    },
    publishChrome(tab: number, chrome: PaneChromeSnapshot): boolean {
      const value = stored();
      if (tab !== activeTab() || value?.tab !== tab) return false;
      setStored({ ...value, chrome });
      return true;
    },
  };
}
