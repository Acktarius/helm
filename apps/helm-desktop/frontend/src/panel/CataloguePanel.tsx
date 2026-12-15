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

import { ContextMenu } from "../context-menu/ContextMenu";
import { catalogueKeyAction, moveCatalogueKeyCursor, registerCatalogueKeys, type CatalogueKeyAction } from "./catalogueKeys";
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
import { editLocationDraft } from "../overlays/savedLocationDrafts";
import { providerGlyph } from "./paneLocations";
import {
  defaultSftpNetworkLocationDraft,
  type NetworkLocationDraft,
} from "../overlays/addNetworkLocation";
import {
  catalogueRowActions,
  readSavedRecord,
  catalogueRowAriaLabel,
  catalogueRowMenuTestId,
  catalogueRowSecondary,
  catalogueEmptyState,
  catalogueRowGlyph,
  catalogueRowState,
  catalogueTypeHeading,
  catalogueTypeLabel,
  catalogueTypeScheme,
  catalogueViewTestId,
  createCatalogueController,
  discoveryPresentation,
  type CatalogueControllerDeps,
  nearbyFooter,
  prefersSignInAction,
  resolveCatalogueCursor,
  shareRowAriaLabel,
  shareRowState,
  shareViewState,
  shouldAutoBrowseShares,
  unsupportedRowDetail,
  type CatalogueActivation,
  type CatalogueProjection,
} from "./cataloguePanel";
import { signInToSmbServer, type SmbSignInOutcome } from "./smbSignIn";

export interface CataloguePanelProps {
  /** The tab's typed route: `network` or `server`. */
  route: PaneRoute;
  side: PaneSide;
  /** Injectable reads, so a rendered-DOM test can script core's answers. */
  queryCore?: CatalogueControllerDeps["queryCore"];
  readOutcomes?: CatalogueControllerDeps["readOutcomes"];
  wait?: CatalogueControllerDeps["wait"];
  /** Injectable OS SMB sign-in trigger for rendered-DOM tests. */
  signInServer?: (host: string) => Promise<SmbSignInOutcome>;
  /** Bumped by `Event::LocationsChanged`; catalogue facts are re-read on it. */
  revision: number;
  commandGateway: CoreCommandGateway;
  /**
   * Re-read the shell's workspace snapshot.
   *
   * The gateway does not refetch it, so a route this pane changes itself is
   * invisible until something asks core again. Every catalogue-owned command
   * that moves the route goes through here — the same path the rest of the
   * shell uses after a command.
   */
  refreshWorkspace: () => Promise<unknown>;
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
  const [signingIn, setSigningIn] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  const [notice, setNotice] = createSignal<string | null>(null);
  const [draftFilter, setDraftFilter] = createSignal<string | null>(null);
  const [toolsOpen, setToolsOpen] = createSignal(false);
  /** The saved record a row asked to forget; nothing goes until confirmed. */
  const [forgetTarget, setForgetTarget] = createSignal<{ id: string; nickname: string; rowId: string } | null>(null);
  let forgetButton: HTMLButtonElement | undefined;

  async function signInCurrentServer(): Promise<void> {
    const host = serverHost();
    if (!host || signingIn()) return;
    setSigningIn(true);
    setError(null);
    setNotice(null);
    try {
      const outcome = await (props.signInServer ?? signInToSmbServer)(host);
      if (outcome === "authenticated") {
        const current = server();
        if (current) {
          await controller.browseShares(current);
          await reload();
        }
      } else if (outcome === "handed_off") {
        setNotice("Sign in using the OS window, then choose Try again.");
      }
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSigningIn(false);
    }
  }
  let root: HTMLDivElement | undefined;
  let returnFocusId: string | null = null;
  /**
   * The row that last held focus in this pane.
   *
   * `<For>` keys by reference and core hands back fresh row objects, so every
   * re-read rebuilds the row nodes and the browser drops focus to `<body>`.
   * That is the loss this repairs — and only that loss: focus sitting on a
   * live control inside the pane is never taken away from it.
   */
  let lastFocusedRowId: string | null = null;
  /** Hosts this pane already listed by itself; one ask per host. */
  const autoBrowsed = new Set<string>();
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
  // Compile-level only: CataloguePanel is only ever mounted for a
  // network/server route — the `main.tsx` dispatch routes Unavailable tabs
  // to `UnavailablePanel` (workspace-network-recovery task 5.1) before this
  // fallback, so an Unavailable route never reaches here in practice.
  const routeFilter = () =>
    props.route.kind === "file" || props.route.kind === "git_revision" || props.route.kind === "unavailable"
      ? ""
      : props.route.filter ?? "";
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
  /**
   * The footer line.
   *
   * On Nearby, a finished round is what the count is *about*, so the footer
   * names the round and counts servers; everywhere else it counts the rows
   * the view is showing.
   */
  function catalogueFooter(): string {
    if (props.route.kind === "network" && props.route.view === "nearby") {
      return nearbyFooter(rows(), discoveryState());
    }
    const matched = projection()?.matchedTotal ?? 0;
    return `${matched} ${matched === 1 ? "location" : "locations"}`;
  }

  const detailRow = createMemo(() => rows().find((row) => row.id === detailId()) ?? null);

  /**
   * Resolve the replacement DOM row by core id, never by a stale node.
   *
   * A scan rather than a selector: a row id is core's canonical endpoint
   * string (`ep:smb:host/share`), and building a selector out of it would make
   * focus restoration depend on escaping rules instead of on the id.
   */
  function focusRowById(id: string | null): void {
    if (id == null) return;
    const rows = root?.querySelectorAll<HTMLElement>("[data-row-id]") ?? [];
    for (const candidate of rows) {
      if (candidate.dataset.rowId === id) {
        candidate.focus();
        return;
      }
    }
  }

  function fail(err: unknown): void {
    if (alive) setError(err instanceof Error ? err.message : String(err));
  }

  /**
   * Make a route this pane just changed visible.
   *
   * `CoreCommandGateway.dispatch` does not refetch the shell's `Workspace`, so
   * without this the pane keeps rendering the route object it was last handed
   * and the two-tab control, the committed filter and the server drill-in look
   * like they did nothing.
   */
  function routeChanged(): Promise<unknown> {
    return props.refreshWorkspace().catch(fail);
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
      restoreLostRowFocus();
    } else if (route.kind === "server") {
      await controller.readShares().then((snapshot) => alive && setShares(snapshot)).catch(fail);
      // A server nobody has listed yet is listed now, with the current
      // sign-in; the user should not have to find a button for it (NW9).
      if (alive && !autoBrowsed.has(route.host) && shouldAutoBrowseShares(route.host, shares())) {
        autoBrowsed.add(route.host);
        const target = server() ?? {
          host: route.host, label: route.host, address: `smb://${route.host}`, shares: [], truncated: false,
        };
        await controller.browseShares(target).catch(fail);
        await controller.readShares().then((snapshot) => alive && setShares(snapshot)).catch(fail);
      }
      if (alive && cursor() == null) setCursor(serverShares()[0]?.address ?? null);
      restoreLostRowFocus();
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

  /**
   * Put focus back on the endpoint it was on, when re-rendering took it away.
   *
   * The guard is what keeps this honest: it acts only when focus actually fell
   * out of the document body, so pressing Refresh (which focuses the button)
   * leaves the button focused.
   */
  function restoreLostRowFocus(): void {
    const id = lastFocusedRowId;
    if (id == null) return;
    const active = document.activeElement;
    if (active != null && active !== document.body) return;
    queueMicrotask(() => {
      if (!alive) return;
      const current = document.activeElement;
      if (current != null && current !== document.body) return;
      focusRowById(id);
    });
  }

  /** One filter control, placed on whichever header line owns this route. */
  function filterField() {
    return (
      <div class="catalogue__filter">
        <Show when={!filterText()}>
          <svg class="catalogue__filter-icon" viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true">
            <path d={phosphorPaths.magnifyingGlass} />
          </svg>
        </Show>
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
    );
  }

  function commitFilter(value: string): void {
    setDraftFilter(value);
    void controller.commitFilter(value, props.route).then(routeChanged).catch(fail);
  }

  function closeMenu(): void {
    const id = returnFocusId;
    setMenuId(null);
    focusRowById(id);
  }

  function openMenu(id: string): void {
    returnFocusId = id;
    setMenuId(id);
  }

  async function runActivation(outcome: CatalogueActivation, row: CatalogueRow): Promise<void> {
    if (outcome.kind === "opened") props.onOpened();
    else if (outcome.kind === "navigated") await routeChanged();
    else if (outcome.kind === "choose-mount") props.onChooseMount(props.side, row, outcome.candidates);
    else if (outcome.kind === "connect-setup") {
      // A row backed by exactly one saved connection opens with that
      // connection's own user, port and folder (review 2026-11-19, NW2).
      const saved = row.saved_nicknames.length === 1 ? row.saved_nicknames[0] : undefined;
      props.onNetworkLocation({
        ...defaultSftpNetworkLocationDraft(),
        ...(row.protocol === "ftp" || row.protocol === "ftps" || row.protocol === "webdav"
          ? { type: row.protocol, unencrypted: row.protocol === "ftp" || row.address.startsWith("dav://"),
              port: row.protocol === "webdav" ? (row.address.startsWith("dav://") ? 80 : 443) : 21 }
          : {}),
        host: row.host,
        ...(saved ? { savedNickname: saved } : {}),
      });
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

  /** The one saved record behind a row, read fresh so its id is current. */
  async function savedRecord(row: CatalogueRow) {
    return readSavedRecord(row.saved_nicknames[0] ?? "", props.queryCore);
  }

  /** Save a server that is not saved yet, through the shared connect form. */
  function saveDraft(row: CatalogueRow): NetworkLocationDraft {
    return row.protocol === "smb"
      ? { type: "smb", intent: "save", host: row.host, share: row.share ?? "" }
      : { ...defaultSftpNetworkLocationDraft(), intent: "save", host: row.host };
  }

  function confirmForget(): void {
    const target = forgetTarget();
    if (target == null || busy()) return;
    setBusy(true);
    setError(null);
    void props.commandGateway.execute("connections.forget", { id: target.id })
      .then(async () => {
        if (!alive) return;
        setForgetTarget(null);
        setNotice(`Forgot "${target.nickname}".`);
        await reload();
        focusList();
      })
      .catch(fail)
      .finally(() => alive && setBusy(false));
  }

  function cancelForget(): void {
    const rowId = forgetTarget()?.rowId ?? null;
    setForgetTarget(null);
    focusRowById(rowId);
  }

  /** Connect, Edit, Forget and Save on the row itself (review 2026-11-19, NW6). */
  function savedActionItems(row: CatalogueRow): MenuItem[] {
    return catalogueRowActions(row).map((action): MenuItem => {
      if (action === "connect") {
        return { id: "connect", label: "Connect…", run: () => { setMenuId(null); activate(row); } };
      }
      if (action === "save") {
        return { id: "save", label: "Save…", run: () => { setMenuId(null); props.onNetworkLocation(saveDraft(row)); } };
      }
      if (action === "edit") {
        return { id: "edit", label: "Edit…", run: () => {
          setMenuId(null);
          void savedRecord(row).then((record) => props.onNetworkLocation(editLocationDraft(record))).catch(fail);
        } };
      }
      return { id: "forget", label: "Forget…", run: () => {
        setMenuId(null);
        void savedRecord(row).then((record) => {
          if (!alive) return;
          setForgetTarget({ id: record.id, nickname: record.nickname, rowId: row.id });
          queueMicrotask(() => forgetButton?.focus());
        }).catch(fail);
      } };
    });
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
      items.push({
        id: "browse",
        label: "Browse server",
        run: () => {
          closeMenu();
          void controller.browseServer(row.host).then(routeChanged).catch(fail);
        },
      });
    }
    // Connect leads; changing or removing the saved entry comes last.
    const own = savedActionItems(row);
    items.push(...own.filter((item) => item.id === "connect"));
    items.push({
      id: "details",
      label: "Details",
      run: () => { setMenuId(null); setDetailId(row.id); },
    });
    items.push({ id: "copy", label: "Copy address", run: () => void copyAddress(row.address) });
    items.push(...own.filter((item) => item.id !== "connect"));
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

  const cursorIds = (): string[] =>
    props.route.kind === "server"
      ? serverShares().map((share) => share.address)
      : rows().map((row) => row.id);

  /** Focus the cursor row, or the list itself when it has no rows. */
  function focusList(): void {
    const id = cursor() ?? cursorIds()[0] ?? null;
    if (id == null) { root?.focus(); return; }
    if (cursor() == null) setCursor(id);
    queueMicrotask(() => focusRowById(id));
  }

  /**
   * One list action, from a key pressed inside the list or handed over by
   * the shell while this pane is active (review 2026-11-19, NW3).
   */
  function runKeyAction(action: CatalogueKeyAction): void {
    if (action === "back") {
      if (props.route.kind === "server") props.onBack();
      return;
    }
    if (action === "activate") {
      const id = cursor() ?? cursorIds()[0] ?? null;
      if (props.route.kind === "server") {
        const share = serverShares().find((item) => item.address === id);
        if (share) openShare(share);
      } else {
        const row = rows().find((item) => item.id === id);
        if (row) activate(row);
      }
      return;
    }
    const next = moveCatalogueKeyCursor(cursorIds(), cursor(), action);
    if (next == null) { root?.focus(); return; }
    setCursor(next);
    queueMicrotask(() => focusRowById(next));
    if (props.route.kind !== "server") void controller.setCursor(next).catch(fail);
  }

  onCleanup(registerCatalogueKeys(props.side, { run: runKeyAction, focus: focusList }));

  function onKeyDown(event: KeyboardEvent): void {
    if (event.target instanceof HTMLInputElement) return;
    if (event.target instanceof HTMLButtonElement
      && event.target.classList.contains("catalogue__menu-trigger")
      && (event.key === "Enter" || event.key === " ")) {
      // Preserve the button's native click without forwarding a row action.
      event.stopPropagation();
      return;
    }
    if (event.target instanceof HTMLButtonElement && event.key === "Enter") {
      // Enter on a button presses that button; it never opens the cursor row.
      event.stopPropagation();
      return;
    }
    if (event.key === "Escape" && menuId() != null) {
      event.preventDefault(); event.stopPropagation(); closeMenu(); return;
    }
    if (event.key === "Escape" && forgetTarget() != null) {
      event.preventDefault(); event.stopPropagation(); cancelForget(); return;
    }
    if (event.key === "Escape" && detailId() != null) {
      event.preventDefault(); event.stopPropagation(); setDetailId(null); return;
    }
    if (event.key === "Escape" && errorsOpen()) {
      event.preventDefault(); event.stopPropagation(); setErrorsOpen(false); return;
    }
    const action = catalogueKeyAction(event);
    if (action != null) {
      event.preventDefault(); event.stopPropagation(); runKeyAction(action); return;
    }
    if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) {
      event.preventDefault(); event.stopPropagation();
      const id = cursor();
      if (id != null) openMenu(id);
    }
  }

  function RowMenu(menuProps: { id: string; label: string; items: MenuItem[] }) {
    let trigger!: HTMLButtonElement;
    return (
      <>
        <button
          type="button"
          class="catalogue__menu-trigger"
          ref={trigger}
          data-testid={catalogueRowMenuTestId(menuProps.id)}
          aria-label={`Actions for ${menuProps.label}`}
          aria-haspopup="menu"
          aria-expanded={menuId() === menuProps.id}
          onClick={() => (menuId() === menuProps.id ? closeMenu() : openMenu(menuProps.id))}
        >
          <span aria-hidden="true">⋯</span>
        </button>
        <Show when={menuId() === menuProps.id}>
          <ContextMenu
            anchor={{ x: trigger.getBoundingClientRect().left, y: trigger.getBoundingClientRect().bottom }}
            origin={trigger.closest<HTMLElement>("tr") ?? trigger}
            scope={{ name: menuProps.label, count: 1 }}
            scopeCaption={menuProps.label}
            entries={menuProps.items.map((item) => ({
              kind: "command" as const,
              id: item.id,
              title: item.label,
              shortcut: "",
              testId: `${catalogueRowMenuTestId(menuProps.id)}-${item.id}`,
              ...(item.disabled ? { disabledReason: item.reason ?? "Unavailable" } : {}),
            }))}
            onActivate={(id) => menuProps.items.find((item) => item.id === id)?.run()}
            onDismiss={() => setMenuId(null)}
          />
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
      tabIndex={-1}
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
          {/* Wide panes dissolve this group into the header line (`display:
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
                  class="catalogue__icon-tool"
                  data-testid="catalogue-refresh"
                  aria-label="Refresh"
                  title="Refresh"
                  disabled={discoveryState().kind === "looking"}
                  onClick={() => void controller.refreshDiscovery().then(reload).catch(fail)}
                >
                  <svg viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true">
                    <path d={phosphorPaths.arrowClockwise} />
                  </svg>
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
            </div>
          </div>
          <Show when={props.route.kind === "network"}>
            <button
              type="button"
              class="catalogue__tool"
              data-testid="catalogue-connect"
              onClick={() => props.onNetworkLocation(defaultSftpNetworkLocationDraft())}
            >
              Connect to server…
            </button>
            {filterField()}
          </Show>
        </div>
      </header>

      {/* N03's host header block: who this server is, and the three controls
          that act on its share list, on one line. */}
      <Show when={props.route.kind === "server" ? props.route : null}>
        {(route) => (
          <section class="catalogue__host" data-testid="catalogue-host">
            <span class="catalogue__host-main">
              <svg class="catalogue__host-icon" viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true">
                <path d={phosphorPaths.provNetwork} />
              </svg>
              {/* The reference writes the host and its protocol on one line. */}
              <span class="catalogue__host-line">
                <span class="catalogue__host-name">{route().host}</span>
                <span class="catalogue__host-tag">SMB</span>
              </span>
            </span>
            <span class="catalogue__host-tools">
              <button
                type="button"
                class="catalogue__icon-tool"
                data-testid="catalogue-share-refresh"
                aria-label="Refresh shares"
                title={shareView().retryReason ?? "Refresh shares"}
                disabled={!shareView().retryEnabled}
                onClick={() => {
                  const current = server();
                  if (current) void controller.browseShares(current).then(reload).catch(fail);
                }}
              >
                <svg viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true">
                  <path d={phosphorPaths.arrowClockwise} />
                </svg>
              </button>
              <button
                type="button"
                class="catalogue__tool"
                data-testid="catalogue-server-signin"
                disabled={signingIn()}
                onClick={() => void signInCurrentServer()}
              >
                {signingIn() ? "Signing in…" : "Sign in…"}
              </button>
              <button
                type="button"
                class="catalogue__tool"
                data-testid="catalogue-manual-share"
                onClick={() => props.onNetworkLocation({
                  type: "smb", host: route().host, share: "", intent: "connect", focusField: "share",
                })}
              >
                Enter share…
              </button>
              {filterField()}
            </span>
          </section>
        )}
      </Show>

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
                onClick={() => void controller.selectView(entry.view, props.route).then(routeChanged).catch(fail)}
              >
                {entry.label}
              </button>
            )}
          </For>
        </div>
      </Show>

      {/* Discovery is a Network-route fact; a Server route shows only its own
          browse failure, so the two never stack into two attention bars. */}
      <Show when={props.route.kind === "network"}>
        <Show when={discoveryState().kind === "looking"}>
          <p class="catalogue__status" role="status">{discoveryState().text}</p>
        </Show>
        <Show when={discoveryState().kind === "partial"}>
          <div class="catalogue__notice catalogue__notice--attention" role="status">
            <svg viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true"><path d={phosphorPaths.warning} /></svg>
            <span class="catalogue__notice-text">{discoveryState().text}</span>
            <button type="button" class="catalogue__link" data-testid="catalogue-partial-details"
              onClick={() => setErrorsOpen((open) => !open)}>Details</button>
            <button type="button" class="catalogue__tool" data-testid="catalogue-partial-retry"
              onClick={() => void controller.refreshDiscovery().then(reload).catch(fail)}>Retry</button>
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
                {(text) => {
                  const promoteSignIn = () => prefersSignInAction(text());
                  return (
                    <div class="catalogue__notice catalogue__notice--attention" role="alert">
                      <svg viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true"><path d={phosphorPaths.warning} /></svg>
                      <span>{text()}</span>
                      <button
                        type="button"
                        class="catalogue__tool"
                        classList={{ "catalogue__tool--primary": promoteSignIn() }}
                        data-testid="catalogue-error-signin"
                        disabled={signingIn()}
                        onClick={() => void signInCurrentServer()}
                      >
                        {signingIn() ? "Signing in…" : "Sign in…"}
                      </button>
                      <button
                        type="button"
                        class="catalogue__tool"
                        classList={{ "catalogue__tool--primary": !promoteSignIn() }}
                        data-testid="catalogue-share-retry"
                        onClick={() => { const current = server(); if (current) void controller.browseShares(current).then(reload).catch(fail); }}
                      >
                        Try again
                      </button>
                      <button type="button" class="catalogue__tool" data-testid="catalogue-error-manual-share"
                        onClick={() => props.onNetworkLocation({
                          type: "smb", host: serverHost() ?? "", share: "", intent: "connect", focusField: "share",
                        })}>
                        Enter share…
                      </button>
                    </div>
                  );
                }}
              </Show>
              <Show when={shareView().pending}>
                <p class="catalogue__status" role="status">Loading shares… Known shares remain available.</p>
              </Show>
              <Show when={shareView().incomplete}>
                <h3 class="catalogue__known-heading">Known shares</h3>
              </Show>
              <table class="catalogue__table catalogue__table--shares">
                <thead>
                  <tr>
                    <th scope="col" class="catalogue__share-name">Share</th>
                    <th scope="col" class="catalogue__state">Status</th>
                    <th scope="col" class="catalogue__actions"><span class="visually-hidden">Actions</span></th>
                  </tr>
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
                        onFocus={() => { lastFocusedRowId = share.address; setCursor(share.address); }}
                        onDblClick={() => openShare(share)}
                        onContextMenu={(event) => { event.preventDefault(); setCursor(share.address); openMenu(share.address); }}
                      >
                        <td class="catalogue__share-name">
                          <svg class="catalogue__row-glyph" viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true">
                            <path d={phosphorPaths.dir} />
                          </svg>
                          {share.share}
                        </td>
                        <td class="catalogue__state" data-tone={shareRowState(share).tone}>
                          <span class="catalogue__state-inner">
                            <span class="catalogue__status-dot" aria-hidden="true" />
                            {shareRowState(share).text}
                          </span>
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
              {/* A complete listing counts shares; an incomplete one says the
                  rows are only the ones already known (N03 vs N22). */}
              <Show when={shareView().incomplete}>
                <p class="catalogue__status">
                  These are previously known locations, not a complete server listing.
                </p>
              </Show>
              <p class="catalogue__footer">
                {shareView().incomplete
                  ? `${serverShares().length} known ${serverShares().length === 1 ? "share" : "shares"} · Browse incomplete`
                  : `${serverShares().length} ${serverShares().length === 1 ? "share" : "shares"}`}
              </p>
          </>
        </Show>
      }>
        <table class="catalogue__table">
          <thead>
            <tr>
              <th scope="col" class="catalogue__name-cell">Name</th>
              <th scope="col" class="catalogue__type">
                {catalogueTypeHeading(props.route.kind === "network" ? props.route.view : "saved_connected")}
              </th>
              <th scope="col" class="catalogue__state">Status</th>
              <th scope="col" class="catalogue__actions"><span class="visually-hidden">Actions</span></th>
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
                  onFocus={() => {
                    lastFocusedRowId = row.id;
                    setCursor(row.id);
                    // An endpoint Helm cannot reach explains itself where it
                    // stands; anything else keeps the panel closed.
                    setDetailId(unsupportedRowDetail(row) == null ? null : row.id);
                  }}
                  onDblClick={() => activate(row)}
                  onContextMenu={(event) => { event.preventDefault(); setCursor(row.id); openMenu(row.id); }}
                >
                  <td class="catalogue__name-cell">
                    <svg class="catalogue__row-glyph" viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true">
                      <For each={providerGlyph(catalogueRowGlyph(row)).paths}>{(path) => <path d={path} />}</For>
                    </svg>
                    <span class="catalogue__name-stack">
                      <span class="catalogue__name">{row.label}</span>
                      <span class="catalogue__secondary">{catalogueRowSecondary(row)}</span>
                      <span class="catalogue__secondary catalogue__secondary--protocol">{catalogueTypeLabel(row)}</span>
                    </span>
                  </td>
                  <td class="catalogue__type" title={catalogueTypeScheme(row)}>{catalogueTypeLabel(row)}</td>
                  <td class="catalogue__state" data-tone={catalogueRowState(row).tone}>
                    <span class="catalogue__state-inner">
                      <span class="catalogue__status-dot" aria-hidden="true" />
                      {catalogueRowState(row).text}
                    </span>
                  </td>
                  <td class="catalogue__actions">
                    <RowMenu id={row.id} label={row.label} items={rowMenuItems(row)} />
                  </td>
                </tr>
              )}
            </For>
          </tbody>
        </table>

        <Show when={props.route.kind === "network" && props.route.view === "saved_connected"}>
          <button
            type="button"
            class="catalogue__browse-nearby"
            data-testid="catalogue-browse-nearby"
            onClick={() => void controller.selectView("nearby", props.route).then(routeChanged).catch(fail)}
          >
            <svg viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true">
              <circle cx="128" cy="128" r="104" fill="none" stroke="currentColor" stroke-width="16" />
              <path d={phosphorPaths.plus} transform="translate(51.2 51.2) scale(.6)" />
            </svg>
            Browse nearby servers
          </button>
        </Show>

        <Show when={catalogueEmptyState({ rows: rows(), filter: routeFilter(), discovery: discoveryState() })}>
          {(state) => (
            <div class="catalogue__empty catalogue__empty--centred" data-testid="catalogue-empty" data-empty-kind={state().kind}>
              {/* Three machines and the links between them — the reference's
                  own figure, drawn from role tokens rather than an image. */}
              <svg class="catalogue__empty-art" viewBox="0 0 96 64" aria-hidden="true" fill="none">
                <path d="M48 20 V32 M20 32 V40 M76 32 V40 M20 32 H76" stroke="currentColor" stroke-width="2" />
                <rect x="34" y="4" width="28" height="18" rx="3" stroke="currentColor" stroke-width="2" />
                <rect x="6" y="40" width="28" height="18" rx="3" stroke="currentColor" stroke-width="2" />
                <rect x="62" y="40" width="28" height="18" rx="3" stroke="currentColor" stroke-width="2" />
              </svg>
              <p class="catalogue__empty-title">{state().title}</p>
              <p class="catalogue__empty-hint">{state().hint}</p>
              <div class="catalogue__empty-actions">
                <Show when={state().actions.includes("connect")}>
                  <button type="button" class="catalogue__tool catalogue__tool--primary" data-testid="catalogue-empty-connect"
                    onClick={() => props.onNetworkLocation(defaultSftpNetworkLocationDraft())}>
                    <svg viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true">
                      <path d={phosphorPaths.monitor} />
                    </svg>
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
              <p class="catalogue__detail-label">Endpoint</p>
              <p class="catalogue__detail-address">{row().address}</p>
              <Show when={unsupportedRowDetail(row())?.reason ?? row().capabilities.reason}>
                {(reason) => <p class="catalogue__detail-reason">{reason()}</p>}
              </Show>
              <button type="button" class="catalogue__tool catalogue__tool--primary" data-testid="catalogue-copy-address"
                onClick={() => void copyAddress(row().address)}>
                <svg viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true">
                  <path d={phosphorPaths.copy} />
                </svg>
                Copy address
              </button>
            </section>
          )}
        </Show>

        <Show when={forgetTarget()}>
          {(target) => (
            <section class="catalogue__detail" role="alertdialog" data-testid="catalogue-forget"
              aria-label={`Forget ${target().nickname}`}>
              <h3 class="catalogue__detail-title">Forget "{target().nickname}"?</h3>
              <p class="catalogue__detail-reason">
                Only the saved entry is removed. Files on the server and an open connection are not touched.
              </p>
              <div class="catalogue__empty-actions">
                <button type="button" ref={forgetButton} class="catalogue__tool catalogue__tool--primary"
                  data-testid="catalogue-forget-confirm" disabled={busy()} onClick={confirmForget}>Forget</button>
                <button type="button" class="catalogue__tool" data-testid="catalogue-forget-cancel"
                  onClick={cancelForget}>Cancel</button>
              </div>
            </section>
          )}
        </Show>

        <p class="catalogue__footer">{catalogueFooter()}</p>
      </Show>
      <Show when={busy()}>
        <p class="catalogue__status" role="status">Working…</p>
      </Show>
    </div>
  );
}
