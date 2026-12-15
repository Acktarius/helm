/** @vitest-environment jsdom */
import { render } from "solid-js/web";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { query } from "../api";
import { applyReviewedSync, execute, executeComparisonControl } from "../coreCommandGateway";
import type { Event as CoreEvent } from "../generated/api";
import { ComparisonOverlay } from "./ComparisonOverlay";
import { shellOverlayForCommand } from "./routing";

vi.mock("../api", () => ({ query: vi.fn() }));
vi.mock("../coreCommandGateway", () => ({ execute: vi.fn(), applyReviewedSync: vi.fn(), executeComparisonControl: vi.fn() }));

const events = vi.hoisted(() => ({ notify: (_event: { payload: CoreEvent }) => {} }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (_channel, callback) => { events.notify = callback; return () => {}; }),
}));

beforeEach(() => {
  vi.mocked(executeComparisonControl).mockResolvedValue(null);
  HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  HTMLDialogElement.prototype.close = function () { this.open = false; this.dispatchEvent(new Event("close")); };
});

let dispose: (() => void) | undefined;
afterEach(() => {
  dispose?.();
  document.body.replaceChildren();
  vi.resetAllMocks();
});

function mount(kind: "diff" | "sync", onClose = () => {}) {
  const host = document.createElement("div");
  document.body.append(host);
  dispose = render(() => ComparisonOverlay({ kind, onClose }), host);
  const button = (label: string) =>
    [...host.querySelectorAll("button")].find((node) => node.textContent === label);
  return { host, button };
}

it("routes file comparison to aligned rows, jumps to a hunk and retries a failed hex window", async () => {
  expect(shellOverlayForCommand("compare.files")).toBe("diff");
  const text = {
    session: 11, left: "/before", right: "/after", status: "ready", mode: "text",
    bytes_read: [10, 10], total_rows: 100, next_hunk: 47,
    window: { kind: "text", rows: [{ left: { number: 1, text: "old line" }, right: { number: 2, text: "new line" }, hunk: 0 }] },
  };
  vi.mocked(query).mockResolvedValue({ DiffWindow: text } as never);
  const { host, button } = mount("diff");
  await vi.waitFor(() => expect(host.textContent).toContain("new line"));
  expect(host.textContent).toContain("old line");
  button("Next change")!.click();
  await vi.waitFor(() => expect(query).toHaveBeenLastCalledWith({ DiffWindow: { offset: 47, len: 32 } }));

  vi.mocked(query).mockResolvedValueOnce({ DiffWindow: {
    ...text, mode: "binary", window: null, error: { reason: "Read interrupted" },
  } } as never);
  events.notify({ payload: { DiffChanged: { session: 11 } } });
  await vi.waitFor(() => expect(host.textContent).toContain("Read interrupted"));
  vi.mocked(query).mockResolvedValue({ DiffWindow: {
    ...text, mode: "binary", window: { kind: "binary", rows: [{ offset: 32, left: [0, 255], right: [0, 16], different_offsets: [33] }] },
  } } as never);
  button("Retry window")!.click();
  await vi.waitFor(() => expect(host.textContent).toContain("ff"));
  expect(host.textContent).toContain("10");
});

it("invalidates a reviewed sync preview on selection changes and applies only the newly reviewed digest", async () => {
  expect(shellOverlayForCommand("sync.start")).toBe("sync");
  expect(shellOverlayForCommand("sync.apply")).toBeNull();
  const scan = {
    session: 21, left: "/left", right: "/right", status: "ready", observed_entries: [2, 0],
    bytes_read: [0, 0], unreadable: 0, offset: 0, total_rows: 2, plan_status: "idle", completed_jobs: 0,
    rows: ["a.txt", "b.txt"].map(relative_path => ({ relative_path, classification: "left_only", action: "copy_left_to_right" })),
  };
  const preview = (plan_digest: string) => ({ ...scan, plan_status: "previewed", preview: {
    plan_digest, copy_count: 2, overwrite_count: 0, delete_count: 2, permanent_delete_count: 1,
    create_directories: 0, known_bytes: 12, skipped_unreadable: 0, deletions_blocked: false,
  } });
  vi.mocked(query).mockResolvedValue({ SyncWindow: scan } as never);
  const { host, button } = mount("sync");
  await vi.waitFor(() => expect(button("a.txt")).toBeDefined());
  expect(button("Approve and apply")).toBeUndefined();
  vi.mocked(query).mockResolvedValue({ SyncWindow: preview("first") } as never);
  button("Preview plan")!.click();
  await vi.waitFor(() => expect(button("Approve and apply")?.disabled).toBe(false));
  expect(host.textContent).toContain("Permanently delete 1");
  expect(host.textContent).toContain("Move to Trash 1");
  button("b.txt")!.click();
  expect(button("Approve and apply")).toBeUndefined();
  const edited = { ...scan, rows: [scan.rows[0], { ...scan.rows[1], action: "skip" }] };
  vi.mocked(query).mockResolvedValue({ SyncWindow: edited } as never);
  const action = [...host.querySelectorAll("select")].find((select) => select.closest("label")?.textContent?.includes("Override b.txt"))!;
  action.value = "skip";
  action.dispatchEvent(new Event("change", { bubbles: true }));
  await vi.waitFor(() => expect(executeComparisonControl).toHaveBeenLastCalledWith(21, "sync.set_action", { relative_path: "b.txt", action: "skip" }));
  await vi.waitFor(() => expect(action.value).toBe("skip"));
  const reviewed = preview("reviewed");
  vi.mocked(query).mockResolvedValue({ SyncWindow: { ...reviewed, rows: edited.rows, preview: { ...reviewed.preview, copy_count: 1 } } } as never);
  button("Preview plan")!.click();
  await vi.waitFor(() => expect(button("Approve and apply")?.disabled).toBe(false));
  button("Approve and apply")!.click();
  await vi.waitFor(() => expect(applyReviewedSync).toHaveBeenLastCalledWith(21, "reviewed"));
});

it("restarts diff options on the displayed session", async () => {
  vi.mocked(execute).mockResolvedValue(null);
  vi.mocked(query).mockResolvedValue({ DiffWindow: {
    session: 12, left: "/bad\uFFFD.txt", right: "/other.txt", status: "ready", mode: "text",
    bytes_read: [4, 5], total_rows: 0, window: { kind: "text", rows: [] },
  } } as never);
  const { host } = mount("diff");
  await vi.waitFor(() => expect(host.textContent).toContain("/bad\uFFFD.txt"));
  const ignoreCase = [...host.querySelectorAll("label")]
    .find((label) => label.textContent?.includes("Ignore case"))!.querySelector("input")!;
  ignoreCase.click();
  await vi.waitFor(() => expect(execute).toHaveBeenLastCalledWith("compare.files", {
    session: 12, ignore_whitespace: false, ignore_case: true, text_limit_bytes: undefined,
  }));
});


it("cancels a live comparison on Escape and does not act on a replacement session", async () => {
  const inFlight = { session: 30, left: "/left", right: "/right", status: "comparing",
    bytes_read: [2, 3], window_pending: false };
  vi.mocked(query).mockResolvedValue({ DiffWindow: inFlight } as never);
  const close = vi.fn();
  const first = mount("diff", close);
  const dialog = first.host.querySelector("dialog")!;
  await vi.waitFor(() => expect(dialog.textContent).toContain("bytes read"));
  expect(document.activeElement?.tagName).toBe("H2");
  dialog.dispatchEvent(new Event("cancel", { cancelable: true }));
  expect(executeComparisonControl).toHaveBeenCalledWith(30, "compare.cancel");
  expect(close).toHaveBeenCalledOnce();
  dispose?.();

  vi.mocked(executeComparisonControl).mockClear();
  const replacement = mount("diff", close);
  await vi.waitFor(() => expect(replacement.host.textContent).toContain("bytes read"));
  vi.mocked(query).mockResolvedValue({ DiffWindow: { ...inFlight, session: 31 } } as never);
  events.notify({ payload: { DiffChanged: { session: 31 } } });
  await vi.waitFor(() => expect(replacement.host.textContent).toContain("comparison was replaced"));
  replacement.button("Close")!.click();
  expect(executeComparisonControl).not.toHaveBeenCalled();
});

it("names Git comparison sides by their labels (git-quick-view-diff)", async () => {
  expect(shellOverlayForCommand("git.file_history")).toBe("git-history");
  vi.mocked(query).mockResolvedValue({ DiffWindow: {
    session: 3, left: "/repo/a.txt", right: "/repo/a.txt", status: "ready", mode: "text",
    bytes_read: [4, 4], total_rows: 1, labels: ["Staged: a.txt", "On disk: a.txt"],
    window: { kind: "text", rows: [{ left: { number: 1, text: "old" }, right: { number: 1, text: "new" }, hunk: 0 }] },
  } } as never);
  const { host } = mount("diff");
  await vi.waitFor(() => expect(host.querySelector('[data-testid="comparison-roots"]')?.textContent).toBe("Staged: a.txtOn disk: a.txt"));
});
