/** @vitest-environment jsdom */
import { createComponent } from "solid-js";
import { render } from "solid-js/web";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { SvnChangeRow, SvnServerCheckState } from "../generated/api";
import { SvnChangesOverlay } from "./SvnChangesOverlay";

const { query, dispatch } = vi.hoisted(() => ({ query: vi.fn(), dispatch: vi.fn() }));
vi.mock("../api", () => ({ query }));
vi.mock("../coreCommandGateway", () => ({ coreCommands: { dispatch } }));

let dispose: (() => void) | undefined;

beforeEach(() => {
  query.mockReset();
  dispatch.mockReset().mockResolvedValue(null);
  Object.defineProperty(HTMLDialogElement.prototype, "showModal", { configurable: true, value: () => {} });
});

afterEach(() => {
  dispose?.();
  document.body.replaceChildren();
});

const pageSize = 25;
const fixture = { root: "C:/working-copy", url: "file:///repo/trunk", range: [7, 9], total: pageSize + 1 };

function row(path: string, changes: Partial<SvnChangeRow> = {}): SvnChangeRow {
  return {
    path, content: "normal", properties: "none", tree_conflicted: false, switched: false,
    external: false, external_root: null, local_lock: false, out_of_date: null,
    server_lock_owner: null, can_jump: true, ...changes,
  };
}

function ready(rows: SvnChangeRow[], generation: number, server: SvnServerCheckState = "NotRun",
  refreshing = false, error: string | null = null) {
  return { SvnChanges: { Ready: {
    working_copy_root: fixture.root, repository_url: fixture.url, revision_range: fixture.range,
    generation, total: fixture.total, rows, partial: true, server_check: server, refreshing, error,
  } } };
}

function mount() {
  dispose = render(() => createComponent(SvnChangesOverlay, { onClose: () => {}, onJump: () => {} }), document.body);
}

function button(name: string) {
  const found = [...document.querySelectorAll("button")].find(node => node.textContent === name);
  expect(found).toBeDefined();
  return found!;
}

it("renders SVN headers, independent status columns and markers from an explicit server check", async () => {
  const property = row("property.txt", { properties: "modified" });
  const external = row("external", { content: "external", external: true });
  const modifiedExternal = row("file-external", { content: "modified", external: true });
  const changed = row("external/nested.txt", {
    content: "modified", properties: "conflicted", external_root: fixture.root + "/external",
    tree_conflicted: true, switched: true, local_lock: true,
  });
  const rows = [property, external, modifiedExternal, changed];
  const checkedAt = Date.UTC(2026, 11, 3, 11) / 1000;
  const owner = "repo-user";
  query.mockResolvedValueOnce(ready(rows, 1))
    .mockResolvedValueOnce(ready(rows, 0, "Running", true))
    .mockResolvedValueOnce(ready([property, external, { ...changed, out_of_date: true, server_lock_owner: owner }],
      2, { Done: { checked_at: checkedAt } }))
    .mockResolvedValueOnce(ready(rows, 3, { AuthenticationFailed: "credentials required" }));
  mount();
  await vi.waitFor(() => button(changed.path));
  const body = () => document.body.textContent ?? "";
  expect(body()).toContain(fixture.root);
  expect(body()).toContain(fixture.url);
  expect(body()).toContain(fixture.range.join("–"));
  expect(body()).toMatch(/partial coverage/i);
  const cells = (path: string) => [...button(path).closest("tr")!.querySelectorAll("td")].map(cell => cell.textContent);
  expect(cells(property.path).slice(0, 2)).toEqual([" ", "M"]);
  expect(cells(external.path)[0]).toBe("X");
  expect(cells(modifiedExternal.path)[0]).toBe("M");
  expect(cells(modifiedExternal.path)[2]).toContain("X");
  expect(cells(changed.path).slice(0, 2)).toEqual(["M", "C"]);
  expect(cells(changed.path)[2]).toMatch(/tree conflict.*switched.*K/);
  expect(cells(changed.path)[2]).toContain(changed.external_root);
  expect(dispatch).not.toHaveBeenCalled();
  button("Check server").click();
  await vi.waitFor(() => expect(body()).toMatch(/Checking server/));
  expect(dispatch).toHaveBeenCalledWith("CheckSvnServer");
  await vi.waitFor(() => expect(body()).toContain(new Date(checkedAt * 1000).toISOString()));
  expect(cells(changed.path)[2]).toContain("*");
  expect(cells(changed.path)[2]).toContain(owner);
  button("Check server").click();
  await vi.waitFor(() => expect(body()).toMatch(/authentication failed.*credentials required/i));
});

it("keeps the displayed page inactive during delayed paging and jumps from the new generation", async () => {
  const first = row("first");
  const next = row("next");
  const delivered = ready([next], 8);
  let deliver!: (answer: typeof delivered) => void;
  query.mockResolvedValueOnce(ready([first], 7))
    .mockImplementationOnce(() => new Promise(resolve => { deliver = resolve; }));
  dispatch.mockImplementation(() => new Promise(() => {}));
  mount();
  await vi.waitFor(() => button(first.path));
  button("Next").click();
  expect(button(first.path).disabled).toBe(true);
  button(first.path).click();
  expect(dispatch).not.toHaveBeenCalled();
  deliver(delivered);
  await vi.waitFor(() => button(next.path).click());
  expect(dispatch).toHaveBeenCalledWith({
    JumpSvnChange: { generation: delivered.SvnChanges.Ready.generation, index: pageSize },
  });
});

it("announces refresh and scan errors with stale rows and keeps unavailable rows inactive", async () => {
  const old = row("old");
  const missing = row("missing", { content: "missing", can_jump: false });
  query.mockResolvedValueOnce(ready([old], 1))
    .mockResolvedValueOnce(ready([old], 0, "NotRun", true))
    .mockResolvedValueOnce(ready([old], 2, "NotRun", false, "timed out"))
    .mockResolvedValueOnce(ready([missing], 3));
  mount();
  await vi.waitFor(() => button(old.path));
  button("Refresh").click();
  expect(dispatch).toHaveBeenCalledWith("RefreshSvnChanges");
  await vi.waitFor(() => expect(document.querySelector('[role="status"]')?.textContent).toMatch(/Refreshing/));
  expect(button(old.path).disabled).toBe(true);
  await vi.waitFor(() => expect(document.querySelector('[role="alert"]')?.textContent).toContain("timed out"));
  expect(button(old.path).disabled).toBe(true);
  button("Refresh").click();
  await vi.waitFor(() => expect(button(missing.path).disabled).toBe(true));
});
