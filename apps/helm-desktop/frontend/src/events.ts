/**
 * Listening to core's invalidation events.
 *
 * An event says *which tab is stale*, never what changed. The panel responds
 * by re-querying that tab — which is the only correct response, because a
 * missed event must be recoverable and therefore no event may be the sole
 * carrier of anything (ADR-0004, ADR-0010).
 *
 * That property is what makes the shell's polling pump acceptable: it
 * coalesces bursts, so events *are* dropped, and dropping them costs nothing
 * but latency.
 */
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type { Event as CoreEvent } from "./generated/api";

/** Must match `EVENT_CHANNEL` in `src/events.rs`. */
const CHANNEL = "helm://listing";

/** The tab an event concerns, whichever variant it is. */
export function affectedTab(event: CoreEvent): number {
  return "ListingUpdated" in event ? event.ListingUpdated.tab : event.ListingInvalidated.tab;
}

/**
 * Call `onInvalidated` with the tab id of every event that arrives.
 *
 * Deliberately hands over only the tab id: a caller that received the whole
 * event might start reading `total` from it and rendering that, which is
 * state carried by the event stream — recoverable in principle, but now
 * *sourced* from a channel that drops. The tab id is an address, not data.
 */
export async function onListingInvalidated(
  onInvalidated: (tab: number) => void,
): Promise<UnlistenFn> {
  return listen<CoreEvent>(CHANNEL, (message) => {
    onInvalidated(affectedTab(message.payload));
  });
}
