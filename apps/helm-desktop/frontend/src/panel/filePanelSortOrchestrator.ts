import type { AddressedOutcome, CoreCommandGateway } from "../coreCommandGateway";
import type { PaneChromeSnapshot, PaneSide, SortKey, WindowResult, WorkspaceSnapshot } from "../generated/api";
import { fetchPaneChrome, fetchPanelProjection, fetchPanelWindow, navigatePaneBreadcrumb, sortPaneByHeader, type CoreQuery } from "./paneChromeController";
import type { WindowRequest } from "./window";

export interface PanelProjection {
  tab: number;
  chrome: PaneChromeSnapshot;
  window: WindowResult;
}

interface FilePanelSortOrchestratorOptions {
  queryCore: CoreQuery;
  commandGateway: CoreCommandGateway;
  pane: () => PaneSide;
  tab: () => number;
  refreshWorkspace: () => Promise<WorkspaceSnapshot>;
  chrome?: () => PaneChromeSnapshot | null;
  window?: () => WindowResult | null;
  publish: (projection: PanelProjection, request: WindowRequest, chromeFresh: boolean) => void;
  publishChrome?: (tab: number, chrome: PaneChromeSnapshot) => boolean;
  fail: (message: string) => void;
  recordRoundtrip?: (milliseconds: number) => void;
  now?: () => number;
}

/** Sequenced production orchestrator for listing and pane-chrome work. */
export function createFilePanelSortOrchestrator(options: FilePanelSortOrchestratorOptions) {
  let sequence = 0;
  let windowSequence = 0;
  let capacitySequence = 0;
  let settledSequence = 0;
  let publishedSequence = 0;
  let capacityRefreshPending = false;
  const now = options.now ?? (() => performance.now());
  const current = (seq: number, tab: number) => seq === sequence && tab === options.tab();
  const runCapacityRefresh = async (seq: number): Promise<void> => {
    const fullSequence = sequence;
    const tab = options.tab();
    const started = now();
    try {
      const result = await fetchPaneChrome(options.queryCore, tab);
      options.recordRoundtrip?.(now() - started);
      if (
        seq === capacitySequence
        && fullSequence === sequence
        && settledSequence === sequence
        && publishedSequence === sequence
        && tab === options.tab()
        && result.tab === options.tab()
      ) {
        options.publishChrome?.(tab, result.chrome);
      }
    } catch {
      // Capacity is optional pane chrome; keep the current listing honest and visible.
    }
  };
  const fail = (seq: number, tab: number, error: unknown) => {
    if (current(seq, tab)) {
      settledSequence = seq;
      options.fail(error instanceof Error ? error.message : String(error));
    }
  };
  const failWindow = (seq: number, tab: number, error: unknown) => {
    if (seq === windowSequence && tab === options.tab()) {
      options.fail(error instanceof Error ? error.message : String(error));
    }
  };
  const publish = (seq: number, tab: number, request: WindowRequest, projection: PanelProjection, chromeFresh = true) => {
    if (!current(seq, tab) || projection.tab !== options.tab()) return;
    settledSequence = seq;
    if (chromeFresh) windowSequence += 1;
    options.publish(projection, request, chromeFresh);
    if (!chromeFresh) return;
    publishedSequence = seq;
    if (capacityRefreshPending) {
      capacityRefreshPending = false;
      void runCapacityRefresh(++capacitySequence);
    }
  };

  return {
    /** Initial/tab load: one chrome/window pair. */
    async initial(request: WindowRequest): Promise<void> {
      const seq = ++sequence;
      const tab = options.tab();
      const started = now();
      try {
        const projection = await fetchPanelProjection(options.queryCore, tab, request);
        options.recordRoundtrip?.(now() - started);
        publish(seq, tab, request, projection);
      } catch (error) { fail(seq, tab, error); }
    },

    /** Chrome-changing refresh (navigation, sorting). */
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
          options.publish({ tab: result.tab, chrome, window: result.window }, request, false);
        }
      } catch (error) { failWindow(seq, tab, error); }
    },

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

    /** Optional cached-capacity refresh: merge chrome without touching listing state. */
    async refreshChrome(): Promise<void> {
      const seq = ++capacitySequence;
      if (options.publishChrome == null) return;
      if (settledSequence !== sequence || publishedSequence !== sequence || capacityRefreshPending) {
        capacityRefreshPending = true;
        return;
      }
      await runCapacityRefresh(seq);
    },
  };
}
