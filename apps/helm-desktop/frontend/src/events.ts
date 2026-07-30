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

/**
 * The tab an event concerns, or `null` when it concerns no tab at all.
 *
 * The wire gained a third variant — `JobUpdated`, from the operation queue —
 * and this narrowing stopped compiling the moment it did. That is the drift
 * trap working as designed (ADR-0018): the frontend cannot quietly go on
 * believing in a two-variant union.
 *
 * A job event is *not* a listing event and must not be answered by refetching
 * a tab. It returns `null`, and the caller ignores it here: job invalidation
 * for the progress strip lands in a later task group. Inventing listing
 * refresh from `JobUpdated` would treat the wrong kind of event as a panel
 * address.
 */
export function affectedTab(event: CoreEvent): number | null {
  if ("ListingUpdated" in event) return event.ListingUpdated.tab;
  if ("ListingInvalidated" in event) return event.ListingInvalidated.tab;
  return null;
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
    const tab = affectedTab(message.payload);
    if (tab !== null) onInvalidated(tab);
  });
}
