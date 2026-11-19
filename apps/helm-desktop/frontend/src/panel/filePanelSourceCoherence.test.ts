import { expect, it } from "vitest";
import { CoreCommandGateway } from "../coreCommandGateway";
import type { PaneChromeSnapshot, QueryResult, WindowResult } from "../generated/api";
import { fetchPanelProjection } from "./paneChromeController";
import { createFilePanelSortOrchestrator, type PanelProjection } from "./filePanelSortOrchestrator";

const chrome = (source_id: number) => ({ source_id, path: `/folder-${source_id}`, breadcrumbs: [], provider_kind: "Virtual", provider_label: "Fixture", sort_key: "Name", sort_direction: "Asc" } as PaneChromeSnapshot);
const window = (source_id: number) => ({ source_id, complete: true, rows: [], total: 0, generation: 1, cursor_index: 0, enumeration_phase: "Complete", listing_error: null } as WindowResult);

it("phase5 navigation cannot pair a new source window with an old breadcrumb", async () => {
  let resolveChrome!: (value: QueryResult) => void;
  const publications: PanelProjection[] = [];
  const orchestrator = createFilePanelSortOrchestrator({
    queryCore: async q => typeof q !== "string" && "PaneChrome" in q
      ? new Promise(resolve => { resolveChrome = resolve; }) : { Window: window(2) },
    commandGateway: new CoreCommandGateway(async () => null), pane: () => "left", tab: () => 1,
    refreshWorkspace: async () => { throw new Error("unexpected workspace query"); },
    chrome: () => chrome(1), window: () => window(1),
    publish: p => publications.push(p), fail: e => { throw new Error(e); },
  });
  const pending = orchestrator.fetchWindow({ offset: 0, len: 20 });
  await Promise.resolve(); await Promise.resolve();
  expect(publications).toEqual([]);
  resolveChrome({ PaneChrome: chrome(2) });
  await pending;
  expect(publications).toHaveLength(1);
  expect(publications[0]!.chrome.path).toBe("/folder-2");
  expect(publications[0]!.window.source_id).toBe(2);
});

it("phase5 full projection retries when navigation lands between the two queries", async () => {
  let chromeReads = 0;
  const p = await fetchPanelProjection(async q => typeof q !== "string" && "PaneChrome" in q
    ? { PaneChrome: chrome(++chromeReads === 1 ? 1 : 2) } : { Window: window(2) }, 1, { offset: 0, len: 20 });
  expect(p.chrome.path).toBe("/folder-2");
  expect(chromeReads).toBe(2);
});

it("phase5 same-source streaming keeps the single window query", async () => {
  let queries = 0;
  const publications: PanelProjection[] = [];
  const orchestrator = createFilePanelSortOrchestrator({
    queryCore: async () => { queries++; return { Window: window(1) }; },
    commandGateway: new CoreCommandGateway(async () => null), pane: () => "left", tab: () => 1,
    refreshWorkspace: async () => { throw new Error("unexpected workspace query"); },
    chrome: () => chrome(1), window: () => window(1), publish: p => publications.push(p), fail: e => { throw new Error(e); },
  });
  await orchestrator.fetchWindow({ offset: 0, len: 20 });
  expect(queries).toBe(1); expect(publications).toHaveLength(1);
});

it("phase5 continually changing sources have a bounded retry budget", async () => {
  let reads = 0;
  await expect(fetchPanelProjection(async q => {
    reads++;
    return typeof q !== "string" && "PaneChrome" in q ? { PaneChrome: chrome(1) } : { Window: window(2) };
  }, 1, { offset: 0, len: 20 })).rejects.toThrow("Folder changed");
  expect(reads).toBe(6);
});
