import { beforeEach, describe, expect, it, vi } from "vitest";
import type { NetworkServer, NetworkShare, NetworkShares } from "../generated/api";
const command = vi.fn();
const query = vi.fn();
vi.mock("../api", () => ({ query: (...args: unknown[]) => query(...args) }));
vi.mock("../coreCommandGateway", () => ({ execute: (...args: unknown[]) => command(...args) }));
import { createNetworkBrowser, filterNetworkShares, shareSetupDraft, nextShareBrowseRequestId } from "./networkShares";
const storage: NetworkShare = { host: "atheneum", share: "Storage", address: "smb://atheneum/Storage", mounts: [{ location_id: "mount-a", disconnect_supported: true }, { location_id: "mount-b", disconnect_supported: false, disconnect_reason: "Managed by administrator" }], saved_nicknames: ["Work", "Home"] };
const server: NetworkServer = { host: "atheneum", label: "Atheneum", address: "smb://atheneum", shares: [storage, { ...storage, share: "Public", address: "smb://atheneum/Public", mounts: [], saved_nicknames: [] }], truncated: false, browse: { request_id: 90, truncated: false } };
const snapshot: NetworkShares = { servers: [server], browse_supported: true, truncated: false };
function deferred() { let resolve!: (value?: unknown) => void; const promise = new Promise((r) => { resolve = r; }); return { resolve, promise }; }
beforeEach(() => { command.mockReset().mockResolvedValue(null); query.mockReset().mockResolvedValue({ NetworkShares: snapshot }); });
describe("Places network browser", () => {
  it("reads cached servers without browsing and preserves mounted and sibling shares", async () => {
    const publish = vi.fn(); const browser = createNetworkBrowser(publish);
    await browser.refresh();
    expect(query).toHaveBeenCalledWith("NetworkShares"); expect(command).not.toHaveBeenCalled();
    expect(publish.mock.lastCall?.[0].snapshot.servers[0].shares).toEqual(server.shares);
    expect(filterNetworkShares(server, "PUBLIC")).toEqual([server.shares[1]]);
    expect(filterNetworkShares(server, "work")).toEqual([storage]);
  });
  it("allocates browse ids above cached state across browser instances", () => {
    const first = nextShareBrowseRequestId(server); const second = nextShareBrowseRequestId(server);
    expect(first).toBeGreaterThan(server.browse!.request_id); expect(second).toBeGreaterThan(first);
  });
  it("keeps known shares while pending and surfaces cached browse errors after completion", async () => {
    const pending = deferred(); command.mockReturnValueOnce(pending.promise);
    const publish = vi.fn(); const browser = createNetworkBrowser(publish); await browser.refresh();
    const work = browser.browse(server); await browser.browse(server);
    expect(command).toHaveBeenCalledTimes(1);
    expect(command.mock.calls[0]![0]).toBe("locations.browse_shares");
    expect(publish.mock.lastCall?.[0].snapshot).toEqual(snapshot);
    expect(publish.mock.lastCall?.[0].browsing).toBe(server.host);
    query.mockResolvedValue({ NetworkShares: { ...snapshot, servers: [{ ...server, browse: { request_id: command.mock.calls[0]![1].request_id, error: "Authentication required", truncated: false } }] } });
    pending.resolve(); await work;
    expect(publish.mock.lastCall?.[0].snapshot.servers[0].browse.error).toBe("Authentication required");
    expect(publish.mock.lastCall?.[0].browsing).toBeNull();
  });
  it("abandons late browse results when back or close invalidates the view", async () => {
    const pending = deferred(); command.mockReturnValueOnce(pending.promise);
    const publish = vi.fn(); const browser = createNetworkBrowser(publish); await browser.refresh();
    const work = browser.browse(server); browser.abandon(); const count = publish.mock.calls.length;
    pending.resolve(); await work; expect(publish).toHaveBeenCalledTimes(count);
    browser.dispose(); await browser.refresh(); expect(publish).toHaveBeenCalledTimes(count);
  });
  it("opens and disconnects exact mounts and connects an unsaved sibling into the invoking pane", async () => {
    const browser = createNetworkBrowser(vi.fn());
    await browser.act(storage, "open", "right", "mount-a");
    expect(command).toHaveBeenLastCalledWith("locations.open", { id: "mount-a", pane: "right" });
    await browser.act(storage, "disconnect", "right", "mount-a");
    expect(command).toHaveBeenLastCalledWith("locations.disconnect", { id: "mount-a" });
    await browser.act(server.shares[1]!, "connect", "left");
    expect(command).toHaveBeenLastCalledWith("locations.open_smb_assist", { host: "atheneum", share: "Public", pane: "left" });
    await expect(browser.act(storage, "disconnect", "right", "mount-b")).rejects.toThrow("Managed by administrator");
    await expect(browser.act(storage, "open", "right")).rejects.toThrow("Choose a mount");
  });
  it("blocks duplicate commands and ignores navigation completion after dismissal", async () => {
    const pending = deferred(); command.mockReturnValueOnce(pending.promise);
    const browser = createNetworkBrowser(vi.fn());
    const work = browser.act(storage, "open", "right", "mount-a");
    expect(await browser.act(storage, "open", "right", "mount-a")).toBe(false);
    browser.abandon(); pending.resolve(); expect(await work).toBe(false); expect(command).toHaveBeenCalledTimes(1);
  });
  it("hands off explicit save/edit intent with the exact selected nickname", () => {
    expect(shareSetupDraft(storage, "save")).toMatchObject({ type: "smb", host: "atheneum", share: "Storage", intent: "save" });
    expect(shareSetupDraft(storage, "edit", "Home")).toMatchObject({ intent: "edit", savedNickname: "Home", nickname: "Home" });
    expect(() => shareSetupDraft(storage, "edit", "missing")).toThrow();
  });
});

it("restores focus to the same share after rows are replaced, or the filter when removed", async () => {
  const { restoreNetworkShareFocus } = await import("./networkShares");
  const other = { focus: vi.fn() }; const replacement = { focus: vi.fn() }; const filter = { focus: vi.fn() };
  const root = {
    querySelectorAll: () => [
      { dataset: { shareAddress: "smb://other/Public" }, querySelector: () => other },
      { dataset: { shareAddress: storage.address }, querySelector: () => replacement },
    ],
    querySelector: () => filter,
  } as unknown as HTMLElement;
  restoreNetworkShareFocus(root, storage.address);
  expect(replacement.focus).toHaveBeenCalledOnce(); expect(other.focus).not.toHaveBeenCalled();
  restoreNetworkShareFocus(root, "smb://missing/share"); expect(filter.focus).toHaveBeenCalledOnce();
});

it("keeps the newer cached read and ignores a failed command after a server change", async () => {
  const first = deferred(); query.mockReturnValueOnce(first.promise);
  const publish = vi.fn(); const browser = createNetworkBrowser(publish);
  const older = browser.refresh(); await browser.refresh();
  first.resolve({ NetworkShares: { ...snapshot, servers: [] } }); await older;
  expect(publish.mock.lastCall?.[0].snapshot.servers).toEqual([server]);
  let reject!: (reason: Error) => void;
  command.mockReturnValueOnce(new Promise((_resolve, fail) => { reject = fail; }));
  const work = browser.browse(server); browser.abandon(); const count = publish.mock.calls.length;
  reject(new Error("old host failed")); await work; expect(publish).toHaveBeenCalledTimes(count);
});

it("reattaches a reopened server view to its pending bounded browse without a second command", async () => {
  const pending = deferred(); command.mockReturnValueOnce(pending.promise);
  const publish = vi.fn(); const browser = createNetworkBrowser(publish); await browser.refresh();
  const oldView = browser.browse(server); browser.abandon(); const reopened = browser.browse(server);
  expect(publish.mock.lastCall?.[0].browsing).toBe(server.host);
  pending.resolve(); await Promise.all([oldView, reopened]);
  expect(command).toHaveBeenCalledTimes(1);
  expect(publish.mock.lastCall?.[0].snapshot).toEqual(snapshot);
  expect(publish.mock.lastCall?.[0].browsing).toBeNull();
});
