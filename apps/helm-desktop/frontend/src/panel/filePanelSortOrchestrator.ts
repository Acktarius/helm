import type { AddressedOutcome, CoreCommandGateway } from "../coreCommandGateway";
import type { PaneChromeSnapshot, PaneSide, SortKey, WindowResult, WorkspaceSnapshot } from "../generated/api";
import { activatePaneLocation, fetchLocationStrip, fetchPanelProjection, fetchPanelWindow, navigatePaneBreadcrumb, sortPaneByHeader, type CoreQuery } from "./paneChromeController";
import type { LocationStripItem } from "./paneLocations";
import type { WindowRequest } from "./window";

export interface PanelProjection {
  tab: number;
  chrome: PaneChromeSnapshot;
  window: WindowResult;
  locations: LocationStripItem[];
}

interface FilePanelSortOrchestratorOptions {
  queryCore: CoreQuery;
  commandGateway: CoreCommandGateway;
  pane: () => PaneSide;
  tab: () => number;
  refreshWorkspace: () => Promise<WorkspaceSnapshot>;
  locations?: () => LocationStripItem[];
  chrome?: () => PaneChromeSnapshot | null;
  window?: () => WindowResult | null;
  publish: (projection: PanelProjection, request: WindowRequest, chromeFresh: boolean) => void;
  publishLocations?: (locations: LocationStripItem[]) => void;
  locationMutated?: (commandId: "locations.open" | "connections.connect") => void;
  fail: (message: string) => void;
  failLocations: (message: string) => void;
  recordRoundtrip?: (milliseconds: number) => void;
  now?: () => number;
}

/** Sequenced production orchestrator with independent listing and registry work lanes. */
export function createFilePanelSortOrchestrator(options: FilePanelSortOrchestratorOptions) {
  let sequence = 0;
  let windowSequence = 0;
  let locationSequence = 0;
  const now = options.now ?? (() => performance.now());
  const current = (seq: number, tab: number) => seq === sequence && tab === options.tab();
  const fail = (seq: number, tab: number, error: unknown) => {
    if (current(seq, tab)) options.fail(error instanceof Error ? error.message : String(error));
  };
  const failWindow = (seq: number, tab: number, error: unknown) => {
    if (seq === windowSequence && tab === options.tab()) {
      options.fail(error instanceof Error ? error.message : String(error));
    }
  };
  const publish = (seq: number, tab: number, request: WindowRequest, projection: Omit<PanelProjection, "locations">, chromeFresh = true) => {
    if (!current(seq, tab) || projection.tab !== options.tab()) return;
    if (chromeFresh) windowSequence += 1;
    options.publish({ ...projection, locations: options.locations?.() ?? [] }, request, chromeFresh);
  };

  async function refreshLocations(expectedTab = options.tab()): Promise<void> {
    const seq = ++locationSequence;
    try {
      const locations = await fetchLocationStrip(options.queryCore);
      if (seq === locationSequence && expectedTab === options.tab()) options.publishLocations?.(locations);
    } catch (error) {
      if (seq === locationSequence && expectedTab === options.tab()) {
        options.failLocations(error instanceof Error ? error.message : String(error));
      }
    }
  }

  return {
    /** Initial/tab load: one chrome/window pair and one low-frequency registry load. */
    async initial(request: WindowRequest): Promise<void> {
      const seq = ++sequence;
      const tab = options.tab();
      const locationSeq = ++locationSequence;
      const started = now();
      const projectionWork = fetchPanelProjection(options.queryCore, tab, request);
      const locationWork = fetchLocationStrip(options.queryCore);
      try {
        const projection = await projectionWork;
        options.recordRoundtrip?.(now() - started);
        publish(seq, tab, request, projection);
      } catch (error) { fail(seq, tab, error); }
      try {
        const locations = await locationWork;
        if (tab === options.tab() && locationSeq === locationSequence) options.publishLocations?.(locations);
      } catch (error) {
        if (tab === options.tab() && locationSeq === locationSequence) options.failLocations(error instanceof Error ? error.message : String(error));
      }
    },

    /** Chrome-changing refresh (navigation, sorting), never registry work. */
    async fetch(request: WindowRequest): Promise<void> {
      const seq = ++sequence;
      const tab = options.tab();
      const started = now();
      try {
        const projection = await fetchPanelProjection(options.queryCore, tab, request);
        options.recordRoundtrip?.(now() - started);
        publish(seq, tab, request, projection);
      } catch (error) { fail(seq, tab, error); }
    },

    /** Scroll/total-stream refresh: exactly one ListWindow query. */
    async fetchWindow(request: WindowRequest): Promise<void> {
      const seq = ++windowSequence;
      const tab = options.tab();
      const started = now();
      try {
        const result = await fetchPanelWindow(options.queryCore, tab, request);
        options.recordRoundtrip?.(now() - started);
        const chrome = options.chrome?.();
        if (seq === windowSequence && tab === options.tab() && result.tab === options.tab() && chrome != null) {
          options.publish({ tab: result.tab, chrome, window: result.window, locations: options.locations?.() ?? [] }, request, false);
        }
      } catch (error) { failWindow(seq, tab, error); }
    },

    refreshLocations,

    async activate(key: SortKey, request: WindowRequest): Promise<void> {
      const seq = ++sequence;
      const tab = options.tab();
      try {
        await sortPaneByHeader(options.commandGateway, {
          pane: options.pane(), tab, refreshWorkspace: options.refreshWorkspace,
          refetch: () => fetchPanelProjection(options.queryCore, tab, request),
          publish: (projection) => publish(seq, tab, request, projection),
        }, key);
      } catch (error) { fail(seq, tab, error); }
    },

    async filter(pattern: string, request: WindowRequest): Promise<AddressedOutcome | "failed"> {
      const seq = ++sequence;
      const tab = options.tab();
      const filterRequest = { offset: 0, len: request.len };
      try {
        return await options.commandGateway.addressed({
          pane: options.pane(),
          tab,
          mutation: { SetFilter: { pattern } },
          refreshWorkspace: options.refreshWorkspace,
          refetch: () => fetchPanelProjection(options.queryCore, tab, filterRequest),
          publish: (projection) => publish(seq, tab, filterRequest, projection),
        });
      } catch (error) {
        fail(seq, tab, error);
        return "failed";
      }
    },

    async navigate(target: string, request: WindowRequest): Promise<void> {
      const seq = ++sequence;
      const tab = options.tab();
      try {
        await navigatePaneBreadcrumb(options.commandGateway, {
          pane: options.pane(), tab, refreshWorkspace: options.refreshWorkspace,
          refetch: () => fetchPanelProjection(options.queryCore, tab, request),
          publish: (projection) => publish(seq, tab, request, projection),
        }, target);
      } catch (error) { fail(seq, tab, error); }
    },

    async activateLocation(item: LocationStripItem, request: WindowRequest): Promise<void> {
      if (item.action === "none") return;
      const seq = ++sequence;
      const tab = options.tab();
      const pane = options.pane();
      try {
        const outcome = await activatePaneLocation(options.commandGateway, {
          pane, tab, refreshWorkspace: options.refreshWorkspace,
          refetch: () => fetchPanelProjection(options.queryCore, tab, request),
          publish: (projection) => publish(seq, tab, request, projection),
        }, pane, item);
        if (outcome === "published") {
          const commandId = item.action === "open" ? "locations.open" : "connections.connect";
          if (options.locationMutated) options.locationMutated(commandId);
          else await refreshLocations(options.tab());
        }
      } catch (error) { fail(seq, tab, error); }
    },
  };
}
