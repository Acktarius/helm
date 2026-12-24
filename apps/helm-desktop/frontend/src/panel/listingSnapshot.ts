import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type { PaneChromeSnapshot, WindowResult } from "../generated/api";

const LISTING_SNAPSHOT_CHANNEL = "helm://listing-snapshot";

export interface ListingPushSnapshot {
  tab: number;
  generation: number;
  chrome: PaneChromeSnapshot;
  window: WindowResult;
}

const appliedListingGeneration = new Map<number, number>();

/** Record that `tab` already rendered the pushed snapshot for `generation`. */
export function recordPushedListingGeneration(tab: number, generation: number): void {
  appliedListingGeneration.set(tab, generation);
}

/**
 * Consume a matching pushed-snapshot marker for `(tab, generation)`.
 * Returns `true` only when the exact event generation was already published,
 * so any later or unpushed invalidation always triggers a normal refetch.
 */
export function consumePushedListingGeneration(
  tab: number,
  generation: number | undefined,
): boolean {
  if (generation === undefined) return false;
  if (appliedListingGeneration.get(tab) !== generation) return false;
  appliedListingGeneration.delete(tab);
  return true;
}

/**
 * Subscribe to desktop-pushed first-screen listing snapshots when running
 * inside Tauri. Returns a no-op cleanup in non-Tauri test environments.
 */
export function onListingSnapshot(
  onSnapshot: (snapshot: ListingPushSnapshot) => void,
): Promise<UnlistenFn> {
  if (typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) {
    return Promise.resolve(() => undefined);
  }
  return listen<ListingPushSnapshot>(LISTING_SNAPSHOT_CHANNEL, (message) => {
    onSnapshot(message.payload);
  });
}
