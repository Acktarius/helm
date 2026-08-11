import type { CoreCommandGateway } from "../coreCommandGateway";
import type { PaneSide, SortKey, WorkspaceSnapshot } from "../generated/api";
import { fetchPanelProjection, sortPaneByHeader, type CoreQuery } from "./paneChromeController";
import type { WindowRequest } from "./window";

export interface PanelProjection {
  tab: number;
  chrome: Awaited<ReturnType<typeof fetchPanelProjection>>["chrome"];
  window: Awaited<ReturnType<typeof fetchPanelProjection>>["window"];
}

interface FilePanelSortOrchestratorOptions {
  queryCore: CoreQuery;
  commandGateway: CoreCommandGateway;
  pane: () => PaneSide;
  tab: () => number;
  refreshWorkspace: () => Promise<WorkspaceSnapshot>;
  publish: (projection: PanelProjection, request: WindowRequest) => void;
  fail: (message: string) => void;
  recordRoundtrip?: (milliseconds: number) => void;
  now?: () => number;
}

/**
 * Owns FilePanel's sequenced projection requests and its complete sort action.
 * Keeping both paths behind one sequence is what prevents an older fetch or an
 * addressed action for a former tab from publishing over the current panel.
 */
export function createFilePanelSortOrchestrator(options: FilePanelSortOrchestratorOptions) {
  let sequence = 0;
  const now = options.now ?? (() => performance.now());

  const current = (seq: number, tab: number) => seq === sequence && tab === options.tab();
  const publish = (seq: number, tab: number, request: WindowRequest, projection: PanelProjection) => {
    if (!current(seq, tab) || projection.tab !== options.tab()) return;
    options.publish(projection, request);
  };
  const fail = (seq: number, tab: number, error: unknown) => {
    if (current(seq, tab)) options.fail(error instanceof Error ? error.message : String(error));
  };

  return {
    async fetch(request: WindowRequest): Promise<void> {
      const seq = ++sequence;
      const tab = options.tab();
      const started = now();
      try {
        const projection = await fetchPanelProjection(options.queryCore, tab, request);
        options.recordRoundtrip?.(now() - started);
        publish(seq, tab, request, projection);
      } catch (error) {
        fail(seq, tab, error);
      }
    },

    async activate(key: SortKey, request: WindowRequest): Promise<void> {
      const seq = ++sequence;
      const tab = options.tab();
      try {
        await sortPaneByHeader(options.commandGateway, {
          pane: options.pane(),
          tab,
          refreshWorkspace: options.refreshWorkspace,
          refetch: () => fetchPanelProjection(options.queryCore, tab, request),
          publish: (projection) => publish(seq, tab, request, { tab, chrome: projection.chrome, window: projection.window }),
        }, key);
      } catch (error) {
        fail(seq, tab, error);
      }
    },
  };
}
