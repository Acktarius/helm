/**
 * The Network and Server pane bodies (workspace-network-browser, N02/N03).
 *
 * DOM glue only. Every fact rendered here is a core projection read by
 * `cataloguePanel.ts`, and every action is a typed command on the shell's one
 * `CoreCommandGateway`. The pane never probes the network, never reads
 * capacity, and never decides for itself what an endpoint supports: the row's
 * `capabilities` do, so a control that is disabled is disabled because the
 * running platform said so.
 *
 * There is one browsing composition: the same two-tab control, the same
 * Name/Type/Status columns and the same single overflow trigger serve the
 * populated, empty, partial, unavailable and unsupported states.
 */
import { createEffect, createMemo, createSignal, For, on, onCleanup, Show } from "solid-js";

import type { CoreCommandGateway } from "../coreCommandGateway";
import type {
  CatalogueMount,
  CatalogueRow,
  DiscoveryStatusSnapshot,
  NetworkRouteView,
  NetworkShare,
  NetworkShares,
  PaneRoute,
  PaneSide,
} from "../generated/api";
import { PHOSPHOR_VIEWBOX, phosphorPaths } from "../icons/phosphor";
import {
  defaultSftpNetworkLocationDraft,
  type NetworkLocationDraft,
} from "../overlays/addNetworkLocation";
import {
  catalogueRowAriaLabel,
  catalogueRowMenuTestId,
  catalogueRowSecondary,
  catalogueEmptyState,
  catalogueRowState,
  catalogueTypeLabel,
  catalogueViewTestId,
  createCatalogueController,
  discoveryPresentation,
  type CatalogueControllerDeps,
  moveCatalogueCursor,
  resolveCatalogueCursor,
  shareRowAriaLabel,
  shareRowState,
  shareViewState,
  unsupportedRowDetail,
  type CatalogueActivation,
  type CatalogueProjection,
} from "./cataloguePanel";

export interface CataloguePanelProps {
  /** The tab's typed route: `network` or `server`. */
  route: PaneRoute;
  side: PaneSide;
  /** Injectable reads, so a rendered-DOM test can script core's answers. */
  queryCore?: CatalogueControllerDeps["queryCore"];
  readOutcomes?: CatalogueControllerDeps["readOutcomes"];
  wait?: CatalogueControllerDeps["wait"];
  /** Bumped by `Event::LocationsChanged`; catalogue facts are re-read on it. */
  revision: number;
  commandGateway: CoreCommandGateway;
  /** Existing Back command — route history, not a local stack. */
  onBack: () => void;
  /** Explicit handoff to the existing setup dialog. */
  onNetworkLocation: (draft: NetworkLocationDraft) => void;
  /** More than one mount is an explicit question (N19), for this pane. */
  onChooseMount: (pane: PaneSide, target: OpenTarget, candidates: CatalogueMount[]) => void;
  /** A successful open changed the workspace. */
  onOpened: () => void;
  /** A refused open, with what it addressed — the shell reads its type. */
  onOpenFailure: (pane: PaneSide, target: OpenTarget, error: unknown) => void;
}

/** The minimum a chooser or an error needs to name what was being opened. */
export interface OpenTarget {
  id: string;
  label: string;
  address: string;
}

interface MenuItem {
  id: string;
  label: string;
  disabled?: boolean;
  reason?: string;
  run: () => void;
}

const VIEWS: readonly { view: NetworkRouteView; label: string }[] = [
  { view: "saved_connected", label: "Saved & connected" },
  { view: "nearby", label: "Nearby" },
];

let nextSubscriber = 1;

export function CataloguePanel(props: CataloguePanelProps) {
  const subscriber = nextSubscriber++;
  const [projection, setProjection] = createSignal<CatalogueProjection | null>(null);
  const [discovery, setDiscovery] = createSignal<DiscoveryStatusSnapshot | null>(null);
  const [shares, setShares] = createSignal<NetworkShares | null>(null);
  const [cursor, setCursor] = createSignal<string | null>(null);
  const [menuId, setMenuId] = createSignal<string | null>(null);
  const [detailId, setDetailId] = createSignal<string | null>(null);
  /** The partial-discovery error list — a different thing from a row's details. */
  const [errorsOpen, setErrorsOpen] = createSignal(false);
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  const [notice, setNotice] = createSignal<string | null>(null);
  const [draftFilter, setDraftFilter] = createSignal<string | null>(null);
  const [toolsOpen, setToolsOpen] = createSignal(false);
  let root: HTMLDivElement | undefined;
  let returnFocusId: string | null = null;
  let alive = true;

  const controller = createCatalogueController({
    pane: props.side,
    subscriber,
    commandGateway: props.commandGateway,
    publish: (next) => setProjection(next),
    ...(props.queryCore == null ? {} : { queryCore: props.queryCore }),
    ...(props.readOutcomes == null ? {} : { readOutcomes: props.readOutcomes }),
    ...(props.wait == null ? {} : { wait: props.wait }),
  });

  const rows = () => projection()?.rows ?? [];
  const routeFilter = () => (props.route.kind === "file" ? "" : props.route.filter ?? "");
  const filterText = () => draftFilter() ?? routeFilter();
  const serverHost = () => (props.route.kind === "server" ? props.route.host : null);
  const server = createMemo(() => {
    const host = serverHost();
    return host == null ? null : shares()?.servers.find((item) => item.host === host) ?? null;
  });
  const shareView = createMemo(() => shareViewState(server(), shares(), routeFilter()));
  const serverShares = () => shareView().shares;
  const discoveryState = createMemo(() => discoveryPresentation(discovery() ?? {
    status: { state: "idle" }, observations: [], round: 0, truncated: false, completion: null,
  }));
  const detailRow = createMemo(() => rows().find((row) => row.id === detailId()) ?? null);

  /** Resolve the replacement DOM row by core id, never by a stale node. */
  function focusRowById(id: string | null): void {
    if (id == null) return;
    root?.querySelector<HTMLElement>(`[data-row-id="${CSS.escape(id)}"]`)?.focus();
  }

  function fail(err: unknown): void {
    if (alive) setError(err instanceof Error ? err.message : String(err));
  }

  async function reload(): Promise<void> {
    const route = props.route;
    if (route.kind === "network") {
      const previousId = cursor();
      const previousIndex = Math.max(0, rows().findIndex((row) => row.id === previousId));
      await controller.refresh(route).catch(fail);
      await controller.readDiscovery().then((snapshot) => alive && setDiscovery(snapshot)).catch(fail);
      if (!alive) return;
      const resolved = resolveCatalogueCursor(rows(), previousId ?? route.cursor ?? null, previousIndex);
      setCursor(resolved);
      // Refresh changed state; the cursor stays on its endpoint, not its index.
      if (document.activeElement instanceof HTMLElement && root?.contains(document.activeElement)) {
        queueMicrotask(() => focusRowById(resolved));
      }
    } else if (route.kind === "server") {
      await controller.readShares().then((snapshot) => alive && setShares(snapshot)).catch(fail);
      if (alive && cursor() == null) setCursor(serverShares()[0]?.address ?? null);
    }
  }

  // Explicit dependencies: `reload` reads the cursor and then writes it, so a
  // tracking effect would re-run itself forever. Only the revision and the
  // route may re-read.
  createEffect(on([() => props.revision, () => props.route], () => {
    setDraftFilter(null);
    void reload();
  }));
  onCleanup(() => {
    alive = false;
    void controller.stopDiscovery().catch(() => undefined);
  });

  /** Typing only updates the draft; one commit turns it into a route change. */
  function typeFilter(value: string): void {
    setDraftFilter(value);
    controller.draftFilter(value);
  }

  function commitFilter(value: string): void {
    setDraftFilter(value);
    void controller.commitFilter(value, props.route).then(reload).catch(fail);
  }

  function moveCursor(delta: number): void {
    if (props.route.kind === "server") {
      const list = serverShares();
      const index = list.findIndex((share) => share.address === cursor());
      const next = list[Math.min(list.length - 1, Math.max(0, (index < 0 ? 0 : index) + delta))];
      if (next) { setCursor(next.address); focusRowById(next.address); }
      return;
    }
    const next = moveCatalogueCursor(rows(), cursor(), delta);
    if (next == null) return;
    setCursor(next);
    focusRowById(next);
    void controller.setCursor(next).catch(fail);
  }

  function closeMenu(): void {
    const id = returnFocusId;
    setMenuId(null);
    focusRowById(id);
  }

  function openMenu(id: string): void {
    returnFocusId = id;
    setMenuId(id);
    queueMicrotask(() => root?.querySelector<HTMLButtonElement>('[role="menu"] button:not(:disabled)')?.focus());
  }

  async function runActivation(outcome: CatalogueActivation, row: CatalogueRow): Promise<void> {
    if (outcome.kind === "opened") props.onOpened();
    else if (outcome.kind === "choose-mount") props.onChooseMount(props.side, row, outcome.candidates);
    else if (outcome.kind === "connect-setup") {
      props.onNetworkLocation({ ...defaultSftpNetworkLocationDraft(), host: row.host });
    } else if (outcome.kind === "unsupported") {
      setDetailId(row.id);
    }
  }

  function activate(row: CatalogueRow): void {
    if (busy()) return;
    setBusy(true);
    setError(null);
    void controller.activate(row)
      .then((outcome) => runActivation(outcome, row))
      .catch((err: unknown) => { props.onOpenFailure(props.side, row, err); fail(err); })
      .finally(() => alive && setBusy(false));
  }

  function shareTarget(share: NetworkShare): OpenTarget {
    return { id: share.address, label: share.share, address: share.address };
  }

  /**
   * Open one exact share.
   *
   * No client-side mount arithmetic: `locations.open_smb_assist` resolves an
   * existing mount, asks the OS when there is none, and refuses with
   * `AmbiguousMount` — carrying core's own roots and labels — when there are
   * several. The wait runs off the workspace lock, so the refusal a dismissed
   * sign-in produces arrives here, not on the command.
   */
  function openShare(share: NetworkShare): void {
    if (busy()) return;
    setBusy(true);
    setError(null);
    void controller.openShare(share.host, share.share)
      .then((outcome) => { if (outcome.kind === "opened") props.onOpened(); })
      .catch((err: unknown) => {
        props.onOpenFailure(props.side, shareTarget(share), err);
        fail(err);
      })
      .finally(() => alive && setBusy(false));
  }

  async function copyAddress(address: string): Promise<void> {
    try {
      await navigator.clipboard.writeText(address);
      if (alive) { closeMenu(); setNotice("Address copied."); }
    } catch (err) {
      fail(err);
    }
  }

  function rowMenuItems(row: CatalogueRow): MenuItem[] {
    const items: MenuItem[] = [];
    for (const mount of row.mounts) {
      items.push({ id: `open:${mount.location_id}`, label: `Open ${mount.label}`, run: () => {
        closeMenu();
        void controller.openMount(mount.location_id).then((outcome) => {
          if (outcome.kind === "opened") props.onOpened();
        }).catch((err: unknown) => { props.onOpenFailure(props.side, row, err); fail(err); });
      } });
      items.push({
        id: `disconnect:${mount.location_id}`,
        label: `Disconnect ${mount.label}`,
        disabled: !mount.disconnect_supported,
        reason: mount.disconnect_reason ?? undefined,
        run: () => {
          closeMenu();
          void props.commandGateway.execute("locations.disconnect", { id: mount.location_id })
            .then(() => props.onOpened()).catch(fail);
        },
      });
    }
    if (row.capabilities.browsable_server) {
      items.push({ id: "browse", label: "Browse server", run: () => { closeMenu(); activate(row); } });
    }
    items.push({
      id: "details",
      label: "Details",
      run: () => { setMenuId(null); setDetailId(row.id); },
    });
    items.push({ id: "copy", label: "Copy address", run: () => void copyAddress(row.address) });
    return items;
  }

  function shareMenuItems(share: NetworkShare): MenuItem[] {
    const items: MenuItem[] = share.mounts.map((mount) => ({
      id: `disconnect:${mount.location_id}`,
      label: "Disconnect",
      disabled: !mount.disconnect_supported,
      reason: mount.disconnect_reason ?? undefined,
      run: () => {
        closeMenu();
        void props.commandGateway.execute("locations.disconnect", { id: mount.location_id })
          .then(() => props.onOpened()).catch(fail);
      },
    }));
    items.push({ id: "copy", label: "Copy address", run: () => void copyAddress(share.address) });
    return items;
  }

  function onKeyDown(event: KeyboardEvent): void {
    if (event.target instanceof HTMLInputElement) return;
    if (event.key === "Escape" && menuId() != null) {
      event.preventDefault(); event.stopPropagation(); closeMenu(); return;
    }
    if (event.key === "Escape" && detailId() != null) {
      event.preventDefault(); event.stopPropagation(); setDetailId(null); return;
    }
    if (event.key === "Escape" && errorsOpen()) {
      event.preventDefault(); event.stopPropagation(); setErrorsOpen(false); return;
    }
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault(); event.stopPropagation(); moveCursor(event.key === "ArrowDown" ? 1 : -1); return;
    }
    if (event.key === "Enter") {
      event.preventDefault(); event.stopPropagation();
      if (props.route.kind === "server") {
        const share = serverShares().find((item) => item.address === cursor());
        if (share) openShare(share);
      } else {
        const row = rows().find((item) => item.id === cursor());
        if (row) activate(row);
      }
      return;
    }
    if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) {
      event.preventDefault(); event.stopPropagation();
      const id = cursor();
      if (id != null) openMenu(id);
    }
  }

  function RowMenu(menuProps: { id: string; label: string; items: MenuItem[] }) {
    return (
      <>
        <button
          type="button"
          class="catalogue__menu-trigger"
          data-testid={catalogueRowMenuTestId(menuProps.id)}
          aria-label={`Actions for ${menuProps.label}`}
          aria-haspopup="menu"
          aria-expanded={menuId() === menuProps.id}
          onClick={() => (menuId() === menuProps.id ? closeMenu() : openMenu(menuProps.id))}
        >
          <span aria-hidden="true">⋯</span>
        </button>
        <Show when={menuId() === menuProps.id}>
          <div class="catalogue__menu" role="menu" aria-label={`${menuProps.label} actions`}>
            <For each={menuProps.items}>
              {(item) => (
                <button
                  type="button"
                  role="menuitem"
                  class="catalogue__menu-item"
                  disabled={item.disabled}
                  aria-disabled={item.disabled ? "true" : undefined}
                  title={item.reason}
                  onClick={item.run}
                >
                  {item.label}
                </button>
              )}
            </For>
          </div>
        </Show>
      </>
    );
  }

  return (
    <div
      class="pane__body catalogue"
      ref={root}
      data-testid={`catalogue-${props.side}`}
      data-route-kind={props.route.kind}
      onKeyDown={onKeyDown}
    >
      <header class="catalogue__header">
        <nav class="catalogue__breadcrumb" data-testid="catalogue-breadcrumb" aria-label="Catalogue location">
          <svg class="catalogue__breadcrumb-icon" viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true">
            <path d={phosphorPaths.provNetwork} />
          </svg>
          <Show when={props.route.kind === "server" ? props.route : null} fallback={<span>Network</span>}>
            {(route) => (
              <>
                <button
                  type="button"
                  class="catalogue__crumb-link"
                  data-testid="catalogue-back"
                  onClick={() => props.onBack()}
                >
                  Network
                </button>
                <span class="catalogue__crumb-sep" aria-hidden="true">›</span>
                <span>{route().host}</span>
              </>
            )}
          </Show>
        </nav>
        <div class="catalogue__tools">
          <button
            type="button"
            class="catalogue__tool"
            data-testid="catalogue-connect"
            onClick={() => props.onNetworkLocation(defaultSftpNetworkLocationDraft())}
          >
            Connect to server…
          </button>
          {/* Wide panes dissolve this group into the toolbar (`display:
              contents`); a narrow pane collapses it behind one trigger. The
              tools move, they are never removed. */}
          <div class="catalogue__overflow">
            <button
              type="button"
              class="catalogue__overflow-trigger"
              data-testid="catalogue-overflow"
              aria-haspopup="menu"
              aria-expanded={toolsOpen()}
              aria-label="More network tools"
              onClick={() => setToolsOpen((open) => !open)}
            >
              <span aria-hidden="true">⋯</span>
            </button>
            <div class="catalogue__overflow-items" data-open={String(toolsOpen())}>
              <Show when={props.route.kind === "network"}>
                <button
                  type="button"
                  class="catalogue__tool"
                  data-testid="catalogue-refresh"
                  disabled={discoveryState().kind === "looking"}
                  onClick={() => void controller.refreshDiscovery().then(reload).catch(fail)}
                >
                  Refresh
                </button>
                <Show when={discoveryState().kind === "looking"}>
                  <button
                    type="button"
                    class="catalogue__tool"
                    data-testid="catalogue-stop"
                    onClick={() => void controller.stopDiscovery().then(reload).catch(fail)}
                  >
                    Stop search
                  </button>
                </Show>
              </Show>
              <Show when={props.route.kind === "server"}>
                <button
                  type="button"
                  class="catalogue__tool"
                  data-testid="catalogue-manual-share"
                  onClick={() => props.onNetworkLocation({
                    type: "smb", host: serverHost() ?? "", share: "", intent: "connect", focusField: "share",
                  })}
                >
                  Enter share…
                </button>
                <button
                  type="button"
                  class="catalogue__tool"
                  data-testid="catalogue-share-refresh"
                  disabled={!shareView().retryEnabled}
                  title={shareView().retryReason ?? undefined}
                  onClick={() => {
                    const current = server();
                    if (current) void controller.browseShares(current).then(reload).catch(fail);
                  }}
                >
                  Refresh
                </button>
              </Show>
            </div>
          </div>
        </div>
      </header>

      <Show when={props.route.kind === "network"}>
        <div class="catalogue__views" role="tablist" aria-label="Network views">
          <For each={VIEWS}>
            {(entry) => (
              <button
                type="button"
                role="tab"
                class="catalogue__view"
                data-testid={catalogueViewTestId(entry.view)}
                aria-selected={props.route.kind === "network" && props.route.view === entry.view}
                onClick={() => void controller.selectView(entry.view, props.route).then(reload).catch(fail)}
              >
                {entry.label}
              </button>
            )}
          </For>
        </div>
      </Show>

      <div class="catalogue__filter">
        <input
          type="search"
          data-testid={props.route.kind === "server" ? "catalogue-share-filter" : "catalogue-filter"}
          aria-label={props.route.kind === "server" ? "Filter shares" : "Filter network locations"}
          placeholder={props.route.kind === "server" ? "Filter shares…" : "Filter network…"}
          value={filterText()}
          onInput={(event) => typeFilter(event.currentTarget.value)}
          onBlur={(event) => commitFilter(event.currentTarget.value)}
          onKeyDown={(event) => {
            if (event.key !== "Enter") return;
            event.preventDefault();
            event.stopPropagation();
            commitFilter(event.currentTarget.value);
          }}
        />
      </div>

      <Show when={discoveryState().kind === "looking"}>
        <p class="catalogue__status" role="status">{discoveryState().text}</p>
      </Show>
      <Show when={discoveryState().kind === "partial"}>
        <div class="catalogue__notice catalogue__notice--attention" role="status">
          <svg viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true"><path d={phosphorPaths.warning} /></svg>
          <span>{discoveryState().text}</span>
          <button type="button" class="catalogue__tool" data-testid="catalogue-partial-details"
            onClick={() => setErrorsOpen((open) => !open)}>Details</button>
        </div>
        <Show when={errorsOpen()}>
          <ul class="catalogue__details" aria-label="Discovery errors">
            <For each={discoveryState().errors}>
              {(entry) => <li>{entry.service_type}: {entry.reason}</li>}
            </For>
          </ul>
        </Show>
      </Show>
      <Show when={discoveryState().kind === "unavailable"}>
        <p class="catalogue__notice catalogue__notice--attention" role="status">
          {discoveryState().text} {discoveryState().detail}
        </p>
      </Show>
      <Show when={projection()?.truncated}>
        <p class="catalogue__status" role="status">
          Only retained results are searched. Enter an address to reach a server that is not listed.
        </p>
      </Show>
      <Show when={error()}>{(text) => <p class="catalogue__error" role="alert">{text()}</p>}</Show>
      <Show when={notice()}>{(text) => <p class="catalogue__status" role="status">{text()}</p>}</Show>

      <Show when={props.route.kind !== "server"} fallback={
        <Show when={props.route.kind === "server"}>
          <>
              <Show when={shareView().error}>
                {(text) => (
                  <div class="catalogue__notice catalogue__notice--attention" role="alert">
                    <svg viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true"><path d={phosphorPaths.warning} /></svg>
                    <span>{text()}</span>
                    <button type="button" class="catalogue__tool" data-testid="catalogue-share-retry"
                      onClick={() => { const current = server(); if (current) void controller.browseShares(current).then(reload).catch(fail); }}>
                      Try again
                    </button>
                  </div>
                )}
              </Show>
              <Show when={shareView().pending}>
                <p class="catalogue__status" role="status">Loading shares… Known shares remain available.</p>
              </Show>
              <table class="catalogue__table">
                <thead>
                  <tr><th scope="col">Share</th><th scope="col">Status</th><th scope="col"><span class="visually-hidden">Actions</span></th></tr>
                </thead>
                <tbody>
                  <For each={serverShares()}>
                    {(share) => (
                      <tr
                        class="catalogue__row"
                        classList={{ "catalogue__row--cursor": cursor() === share.address }}
                        data-row-id={share.address}
                        data-share-address={share.address}
                        tabIndex={cursor() === share.address ? 0 : -1}
                        aria-label={shareRowAriaLabel(share)}
                        onFocus={() => setCursor(share.address)}
                        onDblClick={() => openShare(share)}
                      >
                        <td class="catalogue__share-name">{share.share}</td>
                        <td class="catalogue__state" data-tone={shareRowState(share).tone}>
                          <svg viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true"><path d={shareRowState(share).glyph} /></svg>
                          {shareRowState(share).text}
                        </td>
                        <td class="catalogue__actions">
                          <RowMenu id={share.address} label={share.share} items={shareMenuItems(share)} />
                        </td>
                      </tr>
                    )}
                  </For>
                </tbody>
              </table>
              <Show when={serverShares().length === 0 && !shareView().pending}>
                <p class="catalogue__status" role="status">
                  {shareView().filtered
                    ? "No shares match this filter."
                    : shareView().emptySuccess
                      ? "This server shared no folders. Enter a share name to connect."
                      : "No known shares. Enter a share name to connect."}
                </p>
              </Show>
              <p class="catalogue__footer">
                {serverShares().length} known {serverShares().length === 1 ? "share" : "shares"}
                {shareView().incomplete ? " · Browse incomplete" : ""}
              </p>
          </>
        </Show>
      }>
        <table class="catalogue__table">
          <thead>
            <tr>
              <th scope="col">Name</th>
              <th scope="col" class="catalogue__type">Type</th>
              <th scope="col">Status</th>
              <th scope="col"><span class="visually-hidden">Actions</span></th>
            </tr>
          </thead>
          <tbody>
            <For each={rows()}>
              {(row) => (
                <tr
                  class="catalogue__row"
                  classList={{ "catalogue__row--cursor": cursor() === row.id }}
                  data-row-id={row.id}
                  tabIndex={cursor() === row.id ? 0 : -1}
                  aria-label={catalogueRowAriaLabel(row)}
                  onFocus={() => setCursor(row.id)}
                  onDblClick={() => activate(row)}
                >
                  <td class="catalogue__name-cell">
                    <span class="catalogue__name">{row.label}</span>
                    <span class="catalogue__secondary">{catalogueRowSecondary(row)}</span>
                    <span class="catalogue__secondary catalogue__secondary--protocol">{catalogueTypeLabel(row)}</span>
                  </td>
                  <td class="catalogue__type">{catalogueTypeLabel(row)}</td>
                  <td class="catalogue__state" data-tone={catalogueRowState(row).tone}>
                    <svg viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true"><path d={catalogueRowState(row).glyph} /></svg>
                    {catalogueRowState(row).text}
                  </td>
                  <td class="catalogue__actions">
                    <RowMenu id={row.id} label={row.label} items={rowMenuItems(row)} />
                  </td>
                </tr>
              )}
            </For>
          </tbody>
        </table>

        <Show when={catalogueEmptyState({ rows: rows(), filter: routeFilter(), discovery: discoveryState() })}>
          {(state) => (
            <div class="catalogue__empty" data-testid="catalogue-empty" data-empty-kind={state().kind}>
              <p class="catalogue__empty-title">{state().title}</p>
              <p class="catalogue__empty-hint">{state().hint}</p>
              <div class="catalogue__empty-actions">
                <Show when={state().actions.includes("connect")}>
                  <button type="button" class="catalogue__tool" data-testid="catalogue-empty-connect"
                    onClick={() => props.onNetworkLocation(defaultSftpNetworkLocationDraft())}>
                    Connect to server…
                  </button>
                </Show>
                <Show when={state().actions.includes("refresh")}>
                  <button type="button" class="catalogue__tool" data-testid="catalogue-empty-refresh"
                    onClick={() => void controller.refreshDiscovery().then(reload).catch(fail)}>Refresh</button>
                </Show>
                <Show when={state().actions.includes("clear-filter")}>
                  <button type="button" class="catalogue__tool" data-testid="catalogue-clear-filter"
                    onClick={() => { setDraftFilter(""); commitFilter(""); }}>Clear filter</button>
                </Show>
              </div>
              <Show when={state().kind === "empty"}>
                <p class="catalogue__empty-hint">Some servers do not advertise themselves.</p>
              </Show>
            </div>
          )}
        </Show>

        <Show when={detailRow()}>
          {(row) => (
            <section class="catalogue__detail" data-testid="catalogue-detail" aria-label={`${row().label} details`}>
              <h3 class="catalogue__detail-title">
                {unsupportedRowDetail(row())?.title ?? row().label}
              </h3>
              <p class="catalogue__detail-address">{row().address}</p>
              <Show when={unsupportedRowDetail(row())?.reason ?? row().capabilities.reason}>
                {(reason) => <p class="catalogue__detail-reason">{reason()}</p>}
              </Show>
              <button type="button" class="catalogue__tool" data-testid="catalogue-copy-address"
                onClick={() => void copyAddress(row().address)}>Copy address</button>
            </section>
          )}
        </Show>

        <p class="catalogue__footer">
          {projection()?.matchedTotal ?? 0} {(projection()?.matchedTotal ?? 0) === 1 ? "location" : "locations"}
        </p>
      </Show>
      <Show when={busy()}>
        <p class="catalogue__status" role="status">Working…</p>
      </Show>
    </div>
  );
}
