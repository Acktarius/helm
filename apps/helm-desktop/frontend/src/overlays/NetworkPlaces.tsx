import { createEffect, createMemo, createSignal, For, onCleanup, Show } from "solid-js";
import type { NetworkServer, NetworkShare, NetworkShares } from "../generated/api";
import { PHOSPHOR_VIEWBOX, phosphorPaths } from "../icons/phosphor";
import type { LocationStripItem } from "../panel/paneLocations";
import type { ExecutedPane } from "../keys/resolver";
import type { NetworkLocationDraft } from "./addNetworkLocation";
import { createNetworkBrowser, filterNetworkShares, isServerBrowsing, restoreNetworkShareFocus, shareSetupDraft, type NetworkBrowserState, type ShareAction } from "./networkShares";

interface NetworkPlacesProps {
  pane: ExecutedPane;
  locationsRevision: number;
  filter: string;
  mounted: LocationStripItem[];
  disabled: boolean;
  onBusyChange: (busy: boolean) => void;
  onDrillChange: (active: boolean) => void;
  onSnapshot: (snapshot: NetworkShares) => void;
  onSetup: (draft: NetworkLocationDraft) => void;
  onOpen: (command: "locations.open" | "locations.open_smb_assist") => void;
  onChanged: () => void;
}

/** Network identity and mount capability come exclusively from the core projection. */
export function NetworkPlaces(props: NetworkPlacesProps) {
  const [state, setState] = createSignal<NetworkBrowserState>({ snapshot: null, browsing: null, busyShare: null, error: null });
  const [host, setHost] = createSignal<string | null>(null);
  const [filter, setFilter] = createSignal("");
  const [menu, setMenu] = createSignal<string | null>(null);
  const [feedback, setFeedback] = createSignal<string | null>(null);
  const [actionError, setActionError] = createSignal<string | null>(null);
  let root: HTMLElement | undefined;
  let returnFocus: HTMLElement | undefined;
  let returnAddress = "";
  let lastProjection: NetworkShares | null = null;
  let alive = true;
  let generation = 0;
  const browser = createNetworkBrowser((next) => {
    const focused = document.activeElement as HTMLElement | null;
    const focusedAddress = root?.contains(focused)
      ? focused?.closest<HTMLElement>("[data-share-address]")?.dataset.shareAddress : undefined;
    setState(next);
    props.onBusyChange(next.busyShare != null);
    if (focusedAddress) queueMicrotask(() => {
      if (alive && !focused?.isConnected) restoreNetworkShareFocus(root, focusedAddress);
    });
    if (next.snapshot && next.snapshot !== lastProjection) {
      lastProjection = next.snapshot;
      props.onSnapshot(next.snapshot);
    }
  });
  const server = createMemo(() => state().snapshot?.servers.find((item) => item.host === host()));
  const servers = createMemo(() => {
    const needle = props.filter.trim().toLocaleLowerCase();
    return state().snapshot?.servers.filter((item) => [item.host, item.label, item.address, "SMB", ...item.shares.flatMap((share) => [share.share, ...share.saved_nicknames])]
      .some((value) => value.toLocaleLowerCase().includes(needle))) ?? [];
  });
  createEffect(() => { void props.locationsRevision; void browser.refresh(); });
  onCleanup(() => { alive = false; generation += 1; browser.dispose(); });

  function clearView() {
    generation += 1;
    browser.abandon();
    setMenu(null); setFeedback(null); setActionError(null); setFilter("");
  }
  function browse(server: NetworkServer) {
    clearView(); setHost(server.host); props.onDrillChange(true);
    queueMicrotask(() => root?.querySelector<HTMLInputElement>("input")?.focus());
    if (state().snapshot?.browse_supported) void browser.browse(server);
  }
  function back() {
    const previous = host(); clearView(); setHost(null); props.onDrillChange(false);
    queueMicrotask(() => {
      Array.from(root?.querySelectorAll<HTMLButtonElement>("[data-server-host]") ?? [])
        .find((button) => button.dataset.serverHost === previous)?.focus();
    });
  }
  function closeMenu() {
    setMenu(null);
    if (returnFocus?.isConnected) returnFocus.focus();
    else restoreNetworkShareFocus(root, returnAddress);
  }
  function openMenu(share: NetworkShare, target: HTMLElement) {
    returnFocus = target;
    returnAddress = share.address;
    setMenu(share.address);
    queueMicrotask(() => root?.querySelector<HTMLButtonElement>("[data-share-actions] button:not(:disabled)")?.focus());
  }
  async function act(share: NetworkShare, action: ShareAction, mountId?: string) {
    if (state().busyShare || props.disabled) return;
    const request = generation;
    setActionError(null); setFeedback(null);
    try {
      if (!await browser.act(share, action, props.pane, mountId) || !alive || request !== generation) return;
      if (action === "disconnect") {
        closeMenu(); setFeedback(`${share.share} disconnected.`); props.onChanged();
      } else props.onOpen(action === "open" ? "locations.open" : "locations.open_smb_assist");
    } catch (error) {
      if (alive && request === generation) setActionError(error instanceof Error ? error.message : String(error));
    }
  }
  async function copy(share: NetworkShare) {
    const request = generation;
    try {
      await navigator.clipboard.writeText(share.address);
      if (alive && request === generation) { closeMenu(); setFeedback("Address copied."); }
    } catch (error) {
      if (alive && request === generation) setActionError(`Could not copy address: ${String(error)}`);
    }
  }
  function primary(share: NetworkShare, target: HTMLElement) {
    if (share.mounts.length > 1) openMenu(share, target);
    else void act(share, share.mounts.length ? "open" : "connect", share.mounts[0]?.location_id);
  }
  function onKeyDown(event: KeyboardEvent) {
    if (event.key === "Escape" && menu()) {
      event.preventDefault(); event.stopPropagation(); closeMenu();
    } else if (event.key === "ArrowLeft" && host() && !(event.target instanceof HTMLInputElement)) {
      event.preventDefault(); event.stopPropagation(); back();
    }
  }
  function ShareRow(rowProps: { share: NetworkShare; compact?: boolean }) {
    const share = rowProps.share;
    const capacity = () => props.mounted.find((item): item is Extract<LocationStripItem, { action: "open" }> => item.action === "open"
      && share.mounts.some((mount) => mount.location_id === item.locationIdForOpen));
    return <li class="network-places__share" data-share-address={share.address}>
      <div class="network-places__share-line" onKeyDown={(event) => {
        if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) {
          event.preventDefault(); event.stopPropagation(); openMenu(share, event.target as HTMLElement);
        }
      }}>
        <button type="button" class="locations-menu__row network-places__primary" data-location-focus
          disabled={state().busyShare != null || props.disabled} onClick={(event) => primary(share, event.currentTarget)}>
          <svg class="locations-menu__provider-icon" viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true"><path d={phosphorPaths.provNetwork} /></svg>
          <span class="locations-menu__row-main">
            <span class="locations-menu__row-title">{rowProps.compact ? `${share.host} / ${share.share}` : share.share}</span>
            <span class="locations-menu__row-id">{share.address}</span>
            <Show when={capacity()}>{(item) =>
              <>
                <span class="locations-menu__capacity">{item().capacityCopy}</span>
                <Show when={item().usedRatio != null}>
                  <span class="locations-menu__space-track" data-testid="location-space-track" aria-hidden="true">
                    <span class="locations-menu__space-fill" data-testid="location-space-fill"
                      style={{ width: `${(item().usedRatio ?? 0) * 100}%` }} />
                  </span>
                </Show>
              </>
            }</Show>
            <span class="locations-menu__capacity">{share.mounts.length ? "Connected" : "Not connected"}{share.saved_nicknames.length ? " · Saved" : ""}</span>
          </span>
          <span class="locations-menu__row-action">{state().busyShare === share.address ? "Working…" : share.mounts.length ? "" : "Connect"}</span>
        </button>
        <button type="button" class="shell-overlay__btn network-places__actions-button" data-location-focus
          aria-label={`Actions for ${share.share}`} aria-expanded={menu() === share.address}
          onClick={(event) => menu() === share.address ? closeMenu() : openMenu(share, event.currentTarget)}>Actions</button>
      </div>
      <Show when={menu() === share.address}>
        <div class="network-places__actions" data-share-actions role="group" aria-label={`${share.share} actions`}>
          <For each={share.mounts}>{(mount, index) => <>
            <button type="button" class="shell-overlay__btn" data-location-focus disabled={state().busyShare != null || props.disabled}
              onClick={() => void act(share, "open", mount.location_id)}>Open{share.mounts.length > 1 ? ` mount ${index() + 1} (${mount.location_id})` : ""}</button>
            <button type="button" class="shell-overlay__btn" data-location-focus
              disabled={!mount.disconnect_supported || state().busyShare != null || props.disabled} title={mount.disconnect_reason ?? undefined}
              onClick={() => void act(share, "disconnect", mount.location_id)}>Disconnect{share.mounts.length > 1 ? ` mount ${index() + 1}` : ""}</button>
            <Show when={!mount.disconnect_supported}><span class="locations-menu__capacity">{mount.disconnect_reason ?? "Disconnect is unavailable."}</span></Show>
          </>}</For>
          <Show when={share.mounts.length === 0}>
            <button type="button" class="shell-overlay__btn" data-location-focus disabled={state().busyShare != null || props.disabled}
              onClick={() => void act(share, "connect")}>Connect</button>
            <button type="button" class="shell-overlay__btn" data-location-focus disabled={state().busyShare != null || props.disabled}
              onClick={() => props.onSetup({ type: "smb", host: share.host, share: share.share, intent: "connect" })}>Connection setup</button>
          </Show>
          <Show when={share.saved_nicknames.length === 0}>
            <button type="button" class="shell-overlay__btn" data-location-focus disabled={state().busyShare != null || props.disabled}
              onClick={() => props.onSetup(shareSetupDraft(share, "save"))}>Save location</button>
          </Show>
          <For each={share.saved_nicknames}>{(nickname) =>
            <button type="button" class="shell-overlay__btn" data-location-focus disabled={state().busyShare != null || props.disabled}
              onClick={() => props.onSetup(shareSetupDraft(share, "edit", nickname))}>Edit saved location: {nickname}</button>
          }</For>
          <button type="button" class="shell-overlay__btn" data-location-focus onClick={() => void copy(share)}>Copy address</button>
          <button type="button" class="shell-overlay__btn" data-location-focus onClick={closeMenu}>Close actions</button>
        </div>
      </Show>
    </li>;
  }
  return <section ref={root} class="network-places" aria-label="Network servers" onKeyDown={onKeyDown}>
    <Show when={host() == null} fallback={<>
      <button type="button" class="shell-overlay__btn network-places__back" data-location-focus data-testid="network-back" onClick={back}>
        Back to Network / {host()} · SMB
      </button>
      <div class="locations-menu__filter"><input type="search" data-testid="network-share-filter" aria-label="Filter shares"
        placeholder="Filter shares…" value={filter()} onInput={(event) => { setFilter(event.currentTarget.value); setMenu(null); }} /></div>
      <Show keyed when={server()} fallback={<p class="locations-menu__status">This server is no longer advertised. Enter a share name or go back.</p>}>
        {(current) => {
          const server = current;
          return <>
            <Show when={state().browsing === server.host || isServerBrowsing(state().snapshot, server.host)}><p class="locations-menu__status" role="status">Loading shares… Known shares remain available.</p></Show>
            <Show when={server.browse?.error}><p class="locations-menu__error" role="alert">{server.browse?.error} Retry with Refresh or enter a share name.</p></Show>
            <Show when={server.truncated || server.browse?.truncated}><p class="locations-menu__status">Only some shares are shown. Filter these results or enter a known share name.</p></Show>
            <ul class="locations-menu__list" aria-label={`${server.host} shares`}>
              <For each={filterNetworkShares(server, filter())}>{(share) => <ShareRow share={share} />}</For>
            </ul>
            <Show when={filterNetworkShares(server, filter()).length === 0 && !state().browsing && !isServerBrowsing(state().snapshot, server.host)}>
              <p class="locations-menu__status">{filter() ? "No shares match this filter." : server.browse?.error ? "No known shares. Enter a share name to connect." : "No shares listed. Enter a share name to connect."}</p>
            </Show>
          </>;
        }}
      </Show>
      <div class="network-places__toolbar">
        <button type="button" class="shell-overlay__btn" data-location-focus data-testid="network-manual-share" disabled={state().busyShare != null || props.disabled}
          onClick={() => props.onSetup({ type: "smb", host: host()!, share: "", intent: "connect", focusField: "share" })}>Enter share name</button>
        <button type="button" class="shell-overlay__btn" data-location-focus data-testid="network-refresh"
          disabled={state().browsing != null || (host() != null && isServerBrowsing(state().snapshot, host()!)) || !state().snapshot?.browse_supported || !server()}
          onClick={() => { const current = server(); if (current) void browser.browse(current); }}>Refresh</button>
      </div>
      <Show when={state().snapshot && !state().snapshot!.browse_supported}>
        <p class="locations-menu__status">{state().snapshot?.browse_reason ?? "Share browsing is unavailable. Enter a share name."}</p>
      </Show>
    </>}>
      <h3 class="locations-menu__section">Network</h3>
      <Show when={state().snapshot} fallback={<Show when={!state().error}><p class="locations-menu__status" role="status">Loading known servers…</p></Show>}>
        <ul class="locations-menu__list" aria-label="Servers and connected shares">
          <For each={servers()}>{(server) => <li>
            <button type="button" class="locations-menu__row network-places__primary" data-location-focus data-server-host={server.host}
              onClick={() => browse(server)}>
              <svg class="locations-menu__provider-icon" viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true"><path d={phosphorPaths.provNetwork} /></svg>
              <span class="locations-menu__row-main"><span class="locations-menu__row-title">{server.label} · SMB</span><span class="locations-menu__row-id">{server.address}</span></span>
              <span class="locations-menu__row-action">Browse shares</span>
            </button>
            <ul class="locations-menu__list" aria-label={`${server.host} connected shares`}>
              <For each={server.shares.filter((share) => share.mounts.length > 0)}>{(share) => <ShareRow share={share} compact />}</For>
            </ul>
          </li>}</For>
        </ul>
        <Show when={servers().length === 0}><p class="locations-menu__status">{props.filter ? "No servers match." : "No known SMB servers. Connect to a server manually."}</p></Show>
        <Show when={state().snapshot?.truncated}><p class="locations-menu__status">Only some servers are shown. Connect manually to another server.</p></Show>
      </Show>
    </Show>
    <Show when={state().error}><p class="locations-menu__error" role="alert">{state().error}</p><button type="button" class="shell-overlay__btn" data-location-focus onClick={() => void browser.refresh()}>Reload known shares</button></Show>
    <Show when={actionError()}><p class="locations-menu__error" role="alert">{actionError()}</p></Show>
    <Show when={feedback()}><p class="locations-menu__status" role="status">{feedback()}</p></Show>
  </section>;
}
