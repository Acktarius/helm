import { beforeEach, expect, it, vi } from "vitest";
import type { FolderOpenContext, FolderSearchRow, FolderSearchWindow } from "../generated/api";
const read = vi.fn();
const open = vi.fn();
vi.mock("../api", () => ({ query: (...args: unknown[]) => read(...args) }));
vi.mock("../coreCommandGateway", () => ({ execute: vi.fn() }));
vi.mock("./hotlist", () => ({ openFolder: (...args: unknown[]) => open(...args) }));
const { FolderPickerController, folderDisplayPath, isExplicitFolderPath } = await import("./folderPicker");
const context: FolderOpenContext = {
  source: { pane: "right", tab: 17, route_generation: 3 },
  other: { pane: "left", tab: 2, route_generation: 8 },
};
function row(id: string): FolderSearchRow {
  return { id, favorite_id: id, name: "src", path: `/${id}/src`, target: { kind: "local", segments: [] },
    availability: { kind: "ready" }, existing_tabs: [], recent: false };
}
function page(rows: FolderSearchRow[], revision = "r1"): { FolderSearch: FolderSearchWindow } {
  return { FolderSearch: { rows, revision, store_revision: "store1", text: "", source: "all", offset: 0,
    more: false, total: rows.length, quick_keys: [{ slot: 3, id: "fixed", name: "Fixed assignment" }] } };
}
function deferred<T>() { let resolve!: (value: T) => void; const promise = new Promise<T>(r => { resolve = r; }); return { promise, resolve }; }
beforeEach(() => { read.mockReset(); open.mockReset(); });

it("ignores an old search reply after a new query and never copies a full collection", async () => {
  const old = deferred<ReturnType<typeof page>>();
  read.mockReturnValueOnce(old.promise).mockResolvedValueOnce(page([row("new")]));
  const controller = new FolderPickerController(context, () => {});
  const slow = controller.search("old", "all");
  await controller.search("new", "favorites");
  old.resolve(page([row("old")])); await slow;
  expect(controller.snapshot().page?.rows.map(row => row.id)).toEqual(["new"]);
  expect(read.mock.calls[1]?.[0].FolderSearch.query).toMatchObject({ text: "new", source: "favorites", len: 50 });
});
it("preserves deliberate selection during refresh and refuses Enter when that ID disappears", async () => {
  read.mockResolvedValueOnce(page([row("a"), row("b")])).mockResolvedValueOnce(page([row("b"), row("a")]))
    .mockResolvedValueOnce(page([row("a")]));
  const controller = new FolderPickerController(context, () => {});
  await controller.search("", "all"); controller.select("b"); await controller.refresh();
  expect(controller.selected()?.id).toBe("b");
  await controller.refresh();
  expect(controller.snapshot()).toMatchObject({ selectedId: null, selectionMissing: true });
  await controller.activate(); expect(open).not.toHaveBeenCalled();
  controller.move(1); expect(controller.selected()?.id).toBe("a");
});
it("coalesces repeated activation and retains the inactive source capture", async () => {
  read.mockResolvedValueOnce(page([row("b")]));
  const pending = deferred<{ intent: string; status: "opened" }>(); open.mockReturnValueOnce(pending.promise);
  const controller = new FolderPickerController(context, () => {});
  await controller.search("", "all");
  const first = controller.activate("other_new_tab");
  expect(await controller.activate("new_tab")).toBeNull();
  expect(open).toHaveBeenCalledTimes(1);
  expect(open.mock.calls[0]?.[0]).toMatchObject({ context, mode: "other_new_tab", destination: { favorite_id: "b" } });
  pending.resolve({ intent: "accepted", status: "opened" }); await first;
});
it("uses a fixed favorite ID for a quick key even after filtering changes row positions", async () => {
  read.mockResolvedValueOnce(page([row("unrelated")])); open.mockResolvedValue({ status: "opened", intent: "slot" });
  const controller = new FolderPickerController(context, () => {});
  await controller.search("unrelated", "all"); await controller.activateSlot(3);
  expect(open.mock.calls[0]?.[0].destination.favorite_id).toBe("fixed");
});
it("switches only exact Open tabs results while a favorite with existing tabs still opens here", async () => {
  const tab = { pane: "left" as const, tab: 72, route_generation: 6 };
  const favorite = { ...row("saved"), existing_tabs: [tab] };
  read.mockResolvedValueOnce(page([favorite])).mockResolvedValueOnce(page([{ ...favorite, switch_tab: tab }]));
  open.mockResolvedValue({ status: "opened", intent: "switch" });
  const controller = new FolderPickerController(context, () => {});
  await controller.search("", "favorites"); await controller.activate();
  expect(open.mock.calls[0]?.[0].mode).toBe("current");
  await controller.search("", "open_tabs"); await controller.activate();
  expect(open.mock.calls[1]?.[0]).toMatchObject({ mode: "switch_tab", existing_tab: tab });
});
it("dismissal aborts the exact open and suppresses a late success callback", async () => {
  read.mockResolvedValueOnce(page([row("a")])); const pending = deferred<{ status: "opened"; intent: string }>();
  open.mockReturnValue(pending.promise);
  const controller = new FolderPickerController(context, () => {}); await controller.search("", "all");
  const opening = controller.activate(); controller.dispose();
  expect((open.mock.calls[0]?.[1] as AbortSignal).aborted).toBe(true);
  pending.resolve({ status: "opened", intent: "late" }); expect(await opening).toBeNull();
});
it("routes only explicit address prefixes to Rust path resolution", () => {
  for (const text of ["/home", "~/docs", "../src", "./src", "C:\\src", "\\\\host\\share", "sftp://host/folder"])
    expect(isExplicitFolderPath(text)).toBe(true);
  for (const text of ["src", "two words", "client-a src", ""]) expect(isExplicitFolderPath(text)).toBe(false);
});
it("keeps distinguishing parents in long duplicate-name display paths", () => {
  const prefix = "/a/very/long/workspace/root/with/a/fixture/prefix/that/fills/the/row/";
  expect(folderDisplayPath(prefix + "client-a/src")).toContain("client-a/src");
  expect(folderDisplayPath(prefix + "client-b/src")).toContain("client-b/src");
  expect(folderDisplayPath("/short/src")).toBe("/short/src");
});
it("retries a refused remote intent with its original mode and target, then clears recovery on a new query", async () => {
  read.mockResolvedValue(page([row("a"), row("b")]));
  open.mockImplementationOnce(async (_args, _signal, progress) => {
    progress({ intent: "first", status: "failed", connection_attempt: 42 });
    throw new Error("Sign in required");
  }).mockResolvedValueOnce({ intent: "retry", status: "opened" });
  const controller = new FolderPickerController(context, () => {});
  await controller.search("", "favorites"); await controller.activate("other_new_tab");
  expect(controller.snapshot().progress?.connection_attempt).toBe(42);
  await controller.retry();
  expect(open.mock.calls[1]?.[0]).toMatchObject({ context, mode: "other_new_tab", destination: { favorite_id: "a" } });
  await controller.search("different", "favorites");
  expect(controller.snapshot().progress).toBeNull();
  expect(await controller.retry()).toBeNull();
});
