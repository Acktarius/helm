/**
 * The virtualized file panel.
 *
 * Ported from `spikes/r9-webview-fps`, which proved this shape against a
 * synthetic 100k fixture; the fixture is replaced by real `Query::ListWindow`
 * calls. The arithmetic lives in {@link ./window} as pure functions so the
 * property that matters — bounded transfer — is tested without a DOM.
 *
 * Three things this component deliberately does not do:
 *
 * - **decide what a row means.** `is_dir`, `selected`, `is_hidden` all arrive
 *   decided; the panel picks a CSS class.
 * - **track a cursor.** `cursor_index` comes from core on every window. A
 *   locally-held index is correct until a sort reorders the view underneath
 *   it, after which it silently points at a different file — the aliasing
 *   hazard ADR-0011 records for `EntryId`s.
 * - **sort or filter.** Both are commands; the panel only renders the result.
 */
import { createEffect, createSignal, For, Index, on, onCleanup, onMount, Show } from "solid-js";

import { query } from "../api";
import type { CoreCommandGateway } from "../coreCommandGateway";
import { recordRoundtrip, registerPanel } from "../instrument";
import type { PaneSide, Row, WorkspaceSnapshot } from "../generated/api";
import { createFilePanelSortOrchestrator } from "./filePanelSortOrchestrator";
import { createStatusController, filterMatchStatus } from "./quickFilter";
import { registerQuickFilter } from "./quickFilterFocus";
import { panelEmptyCopy, panelState, panelStatus } from "./panelState";
import { paneBreadcrumbTestId, paneLocationRetryTestId, paneLocationTestId, paneRowsTestId, paneSortTestId } from "./paneTestIds";
import type { LocationStripItem } from "./paneLocations";
import { providerGlyph, providerPresentation } from "./paneLocations";
import { paneSortHeaders } from "./sortHeaders";
import { createTabBoundPanelProjection } from "./tabBoundPanelProjection";
import type { PointerModifiers } from "./pointerRoute";
import { registerPageRows } from "./viewports";
import { activeRowOptionId, virtualOptionMetadata } from "./virtualListAccessibility";
import {
  needsRefetch,
  pageRowCount,
  placeRows,
  scrollTopToRevealCursor,
  windowFor,
} from "./window";

/** Row height in CSS pixels — must match the `--row-height` token. */
const ROW_HEIGHT = 22;

/**
 * Format a byte count for the size column.
 *
 * Directories always render as "—", never as a number. See FINDING-1 in this
 * change's `findings.md`: `Row.size` documents a directory as `0` until
 * `select.toggle_size` computes a recursive size, but `LocalProvider` passes
 * the provider's raw metadata through, which on ext4 is the 4096-byte inode
 * size. The wire carries no flag distinguishing the two, so a frontend cannot
 * tell a *computed* directory size from an inode size — and "4.0 KB" beside
 * every folder reads as content size to a user deciding what to copy.
 *
 * Showing nothing is the only honest option until the contract can say which
 * it is. This is deliberately not worked around by guessing (e.g. treating
 * 4096 as "probably an inode"), because that would be the frontend inventing
 * a semantic the API declined to provide.
 */
function formatSize(row: Row): string {
  if (row.is_dir) {
    return "—";
  }
  return formatBytes(row.size);
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let value = bytes / 1024;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value < 10 ? value.toFixed(1) : Math.round(value)} ${units[unit]}`;
}

/** Format provider mtime from the generated Row DTO; absent metadata stays honest. */
function formatModified(mtime: number | null | undefined): string {
  if (mtime == null) return "—";
  return new Intl.DateTimeFormat(undefined, {
    dateStyle: "short",
    timeStyle: "short",
  }).format(new Date(mtime * 1000));
}

function roleClass(row: Row): string {
  if (row.is_symlink) return "row--symlink";
  if (row.is_dir) return "row--dir";
  return "row--file";
}

/**
 * The row's leading glyph: folder, link arrow, or file, matching the order
 * `roleClass` decides (a symlinked directory gets the arrow, not the
 * folder). Colour comes from the same role tokens as the name, via
 * `currentColor`, so a selected row recolours its icon with its text.
 */
function EntryIcon(props: { row: Row }) {
  return (
    <svg
      class="row__icon"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      stroke-width="1.3"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      {props.row.is_symlink ? (
        <>
          <path d="M9.5 3.5 12.5 6.5 9.5 9.5" />
          <path d="M12.5 6.5H8a4 4 0 0 0-4 4v2" />
        </>
      ) : props.row.is_dir ? (
        <path d="M2 5.2v6.2a1.1 1.1 0 0 0 1.1 1.1h9.8a1.1 1.1 0 0 0 1.1-1.1V6a1.1 1.1 0 0 0-1.1-1.1H8L6.6 3.5H3.1A1.1 1.1 0 0 0 2 4.6Z" />
      ) : (
        <>
          <path d="M4.2 1.8h4.4l3.2 3.2v8.2a1 1 0 0 1-1 1H5.2a1 1 0 0 1-1-1V2.8a1 1 0 0 1 1-1Z" />
          <path d="M8.6 1.8V5h3.2" />
        </>
      )}
    </svg>
  );
}

/**
 * The empty-state icon for a directory whose enumeration is complete with
 * zero entries — an open folder, following {@link EntryIcon}'s inline-SVG
 * idiom (no icon library, no emoji). Reuses the directory glyph's own path
 * so "this folder is empty" reads as the same folder shape a user already
 * recognizes from the row list.
 */
function EmptyDirectoryIcon() {
  return (
    <svg
      class="empty-state__icon"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      stroke-width="1"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <path d="M2 5.2v6.2a1.1 1.1 0 0 0 1.1 1.1h9.8a1.1 1.1 0 0 0 1.1-1.1V6a1.1 1.1 0 0 0-1.1-1.1H8L6.6 3.5H3.1A1.1 1.1 0 0 0 2 4.6Z" />
    </svg>
  );
}

export interface FilePanelProps {
  /** Which tab's rows to show — opaque, per ADR-0010. */
  tab: number;
  /** Entry count for this tab, so the scroller can be sized before any fetch. */
  total: number;
  /** Bumped by the owner to force a bounded window re-read after listing invalidation. */
  revision?: number;
  /** Bumped only after a location/connection registry mutation. */
  locationRevision?: number;
  /** Owning pane side — drives the stable `data-testid` on the row scroller. */
  side: PaneSide;
  /** Notify the shell after a successful inline open/connect registry action. */
  onLocationMutation?: (commandId: "locations.open" | "connections.connect") => void;
  /** Workspace-wide exclusive product-command gateway. */
  commandGateway: CoreCommandGateway;
  /** Refresh and publish Workspace so addressed activation can be confirmed. */
  refreshWorkspace: () => Promise<WorkspaceSnapshot>;
  /** Single click on a row: forward its position and native selection modifiers. */
  onRowClick: (index: number, modifiers: PointerModifiers) => void;
  /** Double-click on a row: cursor there, then `nav.enter`. */
  onRowActivate: (index: number) => void;
}

export function FilePanel(props: FilePanelProps) {
  const projectionState = createTabBoundPanelProjection(() => props.tab);
  const window_ = projectionState.window;
  const chrome = projectionState.chrome;
  const [locations, setLocations] = createSignal<LocationStripItem[]>([]);
  const held = projectionState.held;
  const [failure, setFailure] = createSignal<string | null>(null);
  const [registryFailure, setRegistryFailure] = createSignal<string | null>(null);
  const draft = projectionState.draft;
  const [statusMessage, setStatusMessage] = createSignal("");
  const [announcementCount, setAnnouncementCount] = createSignal(0);

  let scroller: HTMLDivElement | undefined;
  let filterInput: HTMLInputElement | undefined;
  const status = createStatusController(setStatusMessage);
  // The acceptance run needs a scroller to drive and a row count to check.
  // Registration is a no-op unless the run turned instrumentation on.
  const publish = () => registerPanel(() => scroller, () => rows().length);

  function currentViewport() {
    return {
      heightPx: scroller?.clientHeight ?? 0,
      scrollTopPx: scroller?.scrollTop ?? 0,
      rowHeightPx: ROW_HEIGHT,
    };
  }

  const sortOrchestrator = createFilePanelSortOrchestrator({
    queryCore: query,
    commandGateway: props.commandGateway,
    pane: () => props.side,
    tab: () => props.tab,
    refreshWorkspace: props.refreshWorkspace,
    locations,
    chrome,
    window: window_,
    publishLocations: (next) => { setLocations(next); setRegistryFailure(null); },
    locationMutated: props.onLocationMutation,
    publish: (projection, request, chromeFresh) => {
      projectionState.publish(projection.tab, projection.chrome, projection.window, request, chromeFresh);
      setLocations(projection.locations);
      setFailure(null);
    },
    fail: setFailure,
    failLocations: setRegistryFailure,
    recordRoundtrip,
  });

  async function fetchWindow(force = false) {
    const viewport = currentViewport();
    if (!force && !needsRefetch(viewport, listingTotal(), held())) return;
    await sortOrchestrator.fetchWindow(windowFor(viewport, listingTotal()));
  }

  // A tab load owns the one low-frequency registry projection. Listing
  // invalidations and streaming totals use only the bounded window hot path.
  createEffect(on(() => props.tab, () =>
    void sortOrchestrator.initial(windowFor(currentViewport(), props.total))));
  createEffect(on(() => [props.revision, props.total], () => void fetchWindow(true), { defer: true }));
  createEffect(on(() => props.locationRevision, () => void sortOrchestrator.refreshLocations(), { defer: true }));

  // Keep the core-reported cursor on screen. Adjust scrollTop only when the
  // cursor leaves the viewport; then fetch if the held window no longer covers.
  createEffect(
    on(
      () => window_()?.cursor_index,
      (cursorIndex) => {
        if (cursorIndex == null || scroller == null) {
          return;
        }
        const viewport = currentViewport();
        const next = scrollTopToRevealCursor(cursorIndex, viewport, listingTotal());
        if (next !== viewport.scrollTopPx) {
          scroller.scrollTop = next;
          void fetchWindow();
        }
      },
    ),
  );

  const rows = () => window_()?.rows ?? [];
  // Workspace total is only a bootstrap size. The first bounded response
  // replaces it for every rendered and requested listing decision.
  const listingTotal = () => window_()?.total ?? props.total;
  const placed = () => placeRows(rows(), held()?.offset ?? 0, window_()?.cursor_index);
  const state = () => panelState(failure(), window_());
  createEffect(() => {
    const changed = status.publish(panelStatus(state(), filterMatchStatus(chrome()?.filter ?? null, window_())));
    if (changed) {
      setAnnouncementCount(status.workCount());
    }
  });
  onMount(() => {
    publish();
    // The chord resolver asks for this pane's page size on every
    // PgUp/PgDn — see `panel/viewports.ts` for why a registry and not a
    // signal.
    onCleanup(registerPageRows(props.side, () => pageRowCount(currentViewport())));
    onCleanup(registerQuickFilter(props.side, () => filterInput));
  });

  const failureMessage = () => {
    const s = state();
    return s.kind === "failed" ? s.message : null;
  };
  const listingBusy = () => ["loading", "streaming", "slow"].includes(state().kind);
  const emptyCopy = () => panelEmptyCopy(chrome()?.filter ?? null);
  const paneLabel = () => `${props.side === "left" ? "Left" : "Right"} pane`;
  const headers = () => {
    const snapshot = chrome();
    return snapshot == null ? [] : paneSortHeaders(snapshot);
  };

  async function sortByHeader(key: "Name" | "Size" | "Mtime") {
    const request = held() ?? windowFor(currentViewport(), listingTotal());
    await sortOrchestrator.activate(key, request);
  }

  async function applyFilter(pattern: string) {
    const request = held() ?? windowFor(currentViewport(), listingTotal());
    return sortOrchestrator.filter(pattern, request);
  }

  async function clearFilter(event: KeyboardEvent) {
    if (event.key !== "Escape") return;
    event.preventDefault();
    event.stopPropagation();
    projectionState.editDraft("");
    const outcome = await applyFilter("");
    if (outcome === "published") scroller?.focus();
  }

  async function navigateBreadcrumb(target: string) {
    const request = held() ?? windowFor(currentViewport(), listingTotal());
    await sortOrchestrator.navigate(target, request);
  }

  async function activateLocation(item: LocationStripItem) {
    const request = held() ?? windowFor(currentViewport(), listingTotal());
    await sortOrchestrator.activateLocation(item, request);
  }

  return (
    <div class="panel">
      <Show when={chrome()}>
        {(snapshot) => {
          const provider = () => providerPresentation(snapshot().provider_kind, snapshot().provider_label);
          return <div class="panel__chrome">
            <div class="panel__provider" data-testid={`pane-${props.side}-provider`}>
              <svg class="panel__provider-icon" data-icon={provider().icon} viewBox="0 0 16 16" fill="none" aria-hidden="true">
                <For each={providerGlyph(snapshot().provider_kind).paths}>{(path) => <path d={path} />}</For>
              </svg>
              <span>{provider().label}</span>
            </div>
            <nav class="panel__breadcrumbs" aria-label={`${paneLabel()} location`} data-testid={`pane-${props.side}-breadcrumbs`}>
              <For each={snapshot().breadcrumbs}>{(crumb, index) =>
                <>
                  {/* No separator right after the root crumb: "/home" reads as
                      one path segment, "/ /home" does not. */}
                  <Show when={index() > 1}>
                    <span class="panel__breadcrumb-separator" aria-hidden="true">/</span>
                  </Show>
                  <button type="button" data-testid={paneBreadcrumbTestId(props.side, index())} data-target={crumb.target}
                    aria-current={index() === snapshot().breadcrumbs.length - 1 ? "location" : undefined}
                    onClick={() => void navigateBreadcrumb(crumb.target)}>{crumb.label}</button>
                </>
              }</For>
            </nav>
          </div>;
        }}
      </Show>
      <div class="panel__locations" role="group" aria-label={`${paneLabel()} locations`} data-testid={`pane-${props.side}-locations`}>
        <For each={locations()}>{(item) =>
          <button type="button" data-testid={paneLocationTestId(props.side, item.locationId)}
            data-location-kind={item.action === "open" ? item.kind : undefined}
            data-location-root={item.action === "open" ? item.root : undefined}
            disabled={item.action === "none"} aria-label={`${item.label}: ${item.availabilityCopy}; ${item.actionCopy}`}
            onClick={() => void activateLocation(item)}>
            <svg class="panel__location-icon" viewBox="0 0 16 16" aria-hidden="true"><path d="M2 4h5l1 2h6v7H2z" /></svg>
            <span>{item.label}</span><span>{item.availabilityCopy}</span><span>{item.actionCopy}</span>
          </button>
        }</For>
      </div>
      <Show when={registryFailure()}>
        {(message) => <p class="panel__error panel__locations-error" role="alert" data-testid={`pane-${props.side}-locations-error`}>
          Unable to refresh {paneLabel()} locations: {message()}. Listing remains available.
          <button type="button" data-testid={paneLocationRetryTestId(props.side)} aria-label={`Retry ${paneLabel()} locations`}
            onClick={() => void sortOrchestrator.refreshLocations()}>Retry</button>
        </p>}
      </Show>
      <div class="panel__filter">
        <label for={`pane-${props.side}-quick-filter`}>{paneLabel()} quick filter</label>
        <input
          id={`pane-${props.side}-quick-filter`}
          ref={filterInput}
          type="search"
          data-testid={`pane-${props.side}-quick-filter`}
          value={draft()}
          aria-label={`${paneLabel()} quick filter`}
          onInput={(event) => {
            projectionState.editDraft(event.currentTarget.value);
            void applyFilter(event.currentTarget.value);
          }}
          onKeyDown={(event) => void clearFilter(event)}
        />
      </div>
      <p
        class="panel__status"
        classList={{
          "panel__status--streaming": state().kind === "streaming",
          "panel__status--slow": state().kind === "slow",
        }}
        data-testid={`pane-${props.side}-status`}
        data-announcement-count={announcementCount()}
        role="status"
        aria-live="polite"
        aria-atomic="true"
      >{statusMessage()}</p>
      <div class="panel__sort" role="group" aria-label={`${paneLabel()} sort controls`}>
        <For each={headers()}>
          {(header) => (
            <button
              type="button"
              class="panel__sort-button"
              data-testid={paneSortTestId(props.side, header.key)}
              aria-label={header.accessibleName}
              aria-pressed={header.pressed}
              onClick={() => void sortByHeader(header.key)}
            >
              <span>{header.visibleLabel}</span>
              <span class="panel__sort-direction" aria-hidden="true">{header.visibleIndicator}</span>
            </button>
          )}
        </For>
      </div>
      <Show when={failureMessage()}>
        {(message) => <p class="panel__error" role="alert" data-testid={`pane-${props.side}-listing-error`}>{message()}</p>}
      </Show>
      {/* The scroller stays mounted in every state — `fetchWindow` reads its
          `clientHeight` to size the first request, so it must exist before
          any row has ever landed, not only once there is content to scroll. */}
      <div
        class="panel__scroller"
        data-testid={paneRowsTestId(props.side)}
        role="listbox"
        aria-label={`${paneLabel()} files`}
        aria-busy={listingBusy()}
        aria-multiselectable="true"
        aria-activedescendant={activeRowOptionId(props.side, placed())}
        ref={scroller}
        onScroll={() => void fetchWindow()}
        tabindex="0"
      >
        <Show
          when={state().kind === "empty"}
          fallback={
            /* Full-height spacer: the scrollbar reflects the whole directory
               while only a window of rows exists in the DOM. */
            <div class="panel__spacer" style={{ height: `${listingTotal() * ROW_HEIGHT}px` }}>
              <div
                class="panel__rows"
                style={{ transform: `translateY(${(held()?.offset ?? 0) * ROW_HEIGHT}px)` }}
              >
                {/* `<Index>`, not `<For>`: row identity is positional here,
                    so the DOM nodes survive a re-fetch and only their
                    contents update. With `<For>` every window response
                    re-created every row (new object identities), and the
                    hover indicator visibly blinked on each cursor move. */}
                <Index each={placed()}>
                  {(entry) => (
                    <div
                      class={`row ${roleClass(entry().row)}`}
                      role="option"
                      id={virtualOptionMetadata(props.side, entry(), listingTotal()).id}
                      aria-selected={entry().row.selected}
                      aria-posinset={virtualOptionMetadata(props.side, entry(), listingTotal()).posInSet}
                      aria-setsize={virtualOptionMetadata(props.side, entry(), listingTotal()).setSize}
                      classList={{
                        "row--selected": entry().row.selected,
                        "row--cursor": entry().isCursor,
                        "row--hidden": entry().row.is_hidden,
                      }}
                      style={{ height: `${ROW_HEIGHT}px` }}
                      onClick={(event) =>
                        props.onRowClick(entry().index, {
                          ctrl: event.ctrlKey,
                          shift: event.shiftKey,
                        })
                      }
                      onDblClick={() => props.onRowActivate(entry().index)}
                    >
                      <span class="row__name-cell">
                        <EntryIcon row={entry().row} />
                        <span class="row__name">{entry().row.name}</span>
                      </span>
                      <span class="row__size">{formatSize(entry().row)}</span>
                      <span class="row__modified">{formatModified(entry().row.mtime)}</span>
                    </div>
                  )}
                </Index>
              </div>
            </div>
          }
        >
          {/* Empty directory, enumeration complete: the shared empty-state
              pattern (icon, one-line title, one-line hint) rather than a
              bare zero-row listing — the panel's own long-standing comment
              about a partial listing being indistinguishable from an empty
              one is what this state resolves, now that it renders `complete`
              instead of only reasoning about it in a comment. */}
          <div class="empty-state">
            <EmptyDirectoryIcon />
            <p class="empty-state__title">{emptyCopy().title}</p>
            <p class="empty-state__hint">{emptyCopy().hint}</p>
          </div>
        </Show>
      </div>
    </div>
  );
}
