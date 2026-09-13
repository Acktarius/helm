import { query } from "../api";
import { execute } from "../coreCommandGateway";
import type { NetworkServer, NetworkShare, NetworkShares, OpenAttempt } from "../generated/api";
import { openSmbMountAssistance } from "./smbMount";
import type { ExecutedPane } from "../keys/resolver";
import type { SmbNetworkLocationDraft } from "./addNetworkLocation";

// Shared by Places and setup; cached core IDs survive individual overlay instances.
const browseIds = new Map<string, number>();
export function nextShareBrowseRequestId(server: NetworkServer): number {
  const next = Math.max(browseIds.get(server.host) ?? 0, server.browse?.request_id ?? 0) + 1;
  browseIds.set(server.host, next);
  return next;
}
/**
 * Finished asynchronous opens, reported once by core.
 *
 * `locations.open_smb_assist` returns as soon as core accepts it — the OS
 * mount helper runs off the workspace lock — so this is where a refusal (a
 * dismissed authentication dialog) becomes visible again.
 */
export async function readOpenOutcomes(): Promise<OpenAttempt[]> {
  const result = await query("OpenOutcomes");
  if (!("OpenOutcomes" in result)) throw new Error("Could not read the result of the open.");
  return result.OpenOutcomes;
}
export async function loadNetworkShares(): Promise<NetworkShares> {
  const result = await query("NetworkShares");
  if (!("NetworkShares" in result)) throw new Error("Could not read network shares. Try Refresh.");
  return result.NetworkShares;
}
export function filterNetworkShares(server: NetworkServer, needle: string): NetworkShare[] {
  const filter = needle.trim().toLocaleLowerCase();
  return server.shares.filter((share) => [share.share, share.address, ...share.saved_nicknames]
    .some((value) => value.toLocaleLowerCase().includes(filter)));
}
export function shareSetupDraft(share: NetworkShare, intent: "save" | "edit", nickname?: string): SmbNetworkLocationDraft {
  if (intent === "edit" && (nickname == null || !share.saved_nicknames.includes(nickname))) {
    throw new Error("Choose a saved location to edit.");
  }
  return { type: "smb", host: share.host, share: share.share, intent,
    ...(intent === "edit" ? { nickname, savedNickname: nickname } : {}) };
}
/**
 * Is this server browsing right now, according to core?
 *
 * Derived from `ShareBrowseState.pending` rather than from "the command call
 * resolved": the browse runs on a worker outside the workspace lock, so
 * `locations.browse_shares` returns while the server is still enumerating.
 * Reading the flag also shows a browse another view started.
 */
export function isServerBrowsing(snapshot: NetworkShares | null, host: string): boolean {
  return snapshot?.servers.find((server) => server.host === host)?.browse?.pending === true;
}
export interface NetworkBrowserState {
  snapshot: NetworkShares | null;
  browsing: string | null;
  busyShare: string | null;
  error: string | null;
}
export type ShareAction = "open" | "connect" | "disconnect";
/** Own asynchronous work for one mounted Places view. Abandoning never cancels OS work. */
/** How often a browse is re-read while core still reports it pending. */
export const BROWSE_SETTLE_MS = 200;
/** Bounded budget core is asked to enumerate within. */
export const BROWSE_TIMEOUT_MS = 5000;
/** Slack over the request's own timeout, so the last answer still lands. */
export const BROWSE_SETTLE_MARGIN_MS = 3000;

/**
 * How many re-reads follow a browse of this timeout to its settled state.
 *
 * Derived from the request's own `timeout_ms` rather than a fixed count: a
 * browse allowed more time than the poll bound would otherwise leave
 * "Loading shares…" on screen until something else refreshed.
 */
export function browseSettleReads(timeoutMs: number): number {
  return Math.ceil((timeoutMs + BROWSE_SETTLE_MARGIN_MS) / BROWSE_SETTLE_MS);
}

export function createNetworkBrowser(
  publish: (state: NetworkBrowserState) => void,
  wait: (ms: number) => Promise<void> = (ms) => new Promise((resolve) => { setTimeout(resolve, ms); }),
  timeoutMs: number = BROWSE_TIMEOUT_MS,
) {
  let state: NetworkBrowserState = { snapshot: null, browsing: null, busyShare: null, error: null };
  let alive = true;
  let view = 0;
  let read = 0;
  let acting = false;
  const browsing = new Map<string, ReturnType<typeof execute>>();
  const update = (patch: Partial<NetworkBrowserState>) => {
    state = { ...state, ...patch };
    if (alive) publish(state);
  };
  async function refresh() {
    if (!alive) return;
    const requestedView = view;
    const requestedRead = ++read;
    try {
      const snapshot = await loadNetworkShares();
      if (alive && requestedView === view && requestedRead === read) update({ snapshot, error: null });
    } catch (error) {
      if (alive && requestedView === view && requestedRead === read) update({ error: String(error) });
    }
  }
  return {
    refresh,
    abandon() { view += 1; read += 1; update({ browsing: null, error: null }); },
    dispose() { alive = false; view += 1; read += 1; },
    async browse(server: NetworkServer) {
      if (!alive || state.browsing === server.host) return;
      const requestedView = view;
      update({ browsing: server.host, error: null });
      try {
        let pending = browsing.get(server.host);
        if (!pending) {
          pending = execute("locations.browse_shares", { host: server.host, request_id: nextShareBrowseRequestId(server), timeout_ms: timeoutMs, max_results: 128 });
          browsing.set(server.host, pending);
        }
        await pending;
        // The command returns when core accepts the request, so follow the
        // pending flag rather than clearing the marker on that acceptance.
        if (alive && requestedView === view) {
          await refresh();
          const reads = browseSettleReads(timeoutMs);
          for (let read = 0; read < reads; read += 1) {
            if (!alive || requestedView !== view) break;
            if (!isServerBrowsing(state.snapshot, server.host)) break;
            await wait(BROWSE_SETTLE_MS);
            if (!alive || requestedView !== view) break;
            await refresh();
          }
        }
      } catch (error) {
        if (alive && requestedView === view) update({ error: String(error) });
      } finally {
        browsing.delete(server.host);
        if (alive && requestedView === view) update({ browsing: null });
      }
    },
    async act(share: NetworkShare, action: ShareAction, pane: ExecutedPane, mountId?: string): Promise<boolean> {
      if (!alive || acting) return false;
      const mount = share.mounts.find((item) => item.location_id === mountId);
      if (action !== "connect" && !mount) throw new Error("Choose a mount to open or disconnect.");
      if (action === "disconnect" && !mount!.disconnect_supported) {
        throw new Error(mount!.disconnect_reason ?? "This mount cannot be disconnected by Helm.");
      }
      const requestedView = view;
      acting = true;
      update({ busyShare: share.address, error: null });
      try {
        // Awaits the off-lock OS mount, so a refused sign-in still throws here.
        if (action === "connect") await openSmbMountAssistance(share.host, share.share, execute, pane, readOpenOutcomes);
        else if (action === "open") await execute("locations.open", { id: mount!.location_id, pane });
        else await execute("locations.disconnect", { id: mount!.location_id });
        if (!alive || requestedView !== view) return false;
        if (action === "disconnect") await refresh();
        return alive && requestedView === view;
      } finally {
        acting = false;
        if (alive) update({ busyShare: null });
      }
    },
  };
}

/** Resolve the replacement DOM row by core address, never by a stale node reference. */
export function restoreNetworkShareFocus(root: HTMLElement | undefined, address: string): void {
  const row = Array.from(root?.querySelectorAll<HTMLElement>("[data-share-address]") ?? [])
    .find((item) => item.dataset.shareAddress === address);
  const target = row?.querySelector<HTMLElement>(".network-places__actions-button")
    ?? root?.querySelector<HTMLElement>("input, [data-server-host]");
  target?.focus();
}
