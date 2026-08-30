import { beforeEach, describe, expect, it, vi } from "vitest";

import type {
  ConnectionInfo,
  DiscoveredLocationCandidate,
  DiscoveredLocations,
  LocationInfo,
} from "../generated/api";

const queryMock = vi.fn();
const executeMock = vi.fn();
vi.mock("../api", () => ({
  query: (...args: unknown[]) => queryMock(...args),
}));
vi.mock("../coreCommandGateway", () => ({
  execute: (...args: unknown[]) => executeMock(...args),
}));

const subject = await import("./locations") as unknown as Record<string, unknown>;

function requiredFunction<T extends (...args: never[]) => unknown>(name: string): T | null {
  const candidate = subject[name];
  expect(candidate, `${name} must be exported`).toBeTypeOf("function");
  return typeof candidate === "function" ? candidate as T : null;
}

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((accept) => {
    resolve = accept;
  });
  return { promise, resolve };
}

const location = (overrides: Partial<LocationInfo> = {}): LocationInfo => ({
  availability: "Available",
  id: "local-root",
  kind: "Local",
  label: "Local disk",
  root: "/",
  ...overrides,
});

const connection = (overrides: Partial<ConnectionInfo> = {}): ConnectionInfo => ({
  auto_reconnect: false,
  availability: "Unknown",
  connected: false,
  credential_present: false,
  host: "saved.test",
  kind: "sftp",
  location_id: "saved-box",
  nickname: "Saved box",
  port: 22,
  remote_root: null,
  username: "me",
  ...overrides,
});

const candidate = (
  overrides: Partial<DiscoveredLocationCandidate> = {},
): DiscoveredLocationCandidate => ({
  hint: "Connect with SFTP",
  host: "build-box.local.",
  instance_name: "Build Box",
  kind: "sftp",
  location_id: null,
  port: 2222,
  service_type: "_sftp-ssh._tcp.local.",
  ...overrides,
});

beforeEach(() => {
  queryMock.mockReset();
  executeMock.mockReset();
  executeMock.mockResolvedValue(null);
});

describe("locations discovery loading", () => {
  it("publishes mounted and saved rows before deferred discovery resolves", async () => {
    const loadLocationMenuFlow = requiredFunction<(
      sink: {
        onBase: (items: unknown[]) => void;
        onDiscoveryState: (state: string) => void;
        onDiscovered: (snapshot: DiscoveredLocations) => void;
      },
    ) => Promise<void>>("loadLocationMenuFlow");
    if (!loadLocationMenuFlow) return;

    const discovery = deferred<null>();
    const mounted = [location()];
    const saved = [connection()];
    const snapshot: DiscoveredLocations = { candidates: [candidate()], errors: [] };
    queryMock
      .mockResolvedValueOnce({ Locations: mounted })
      .mockResolvedValueOnce({ Connections: saved });
    executeMock
      .mockResolvedValueOnce(null)
      .mockReturnValueOnce(discovery.promise);
    const published: Array<{ kind: string; value: unknown }> = [];

    const loading = loadLocationMenuFlow({
      onBase: (items) => published.push({ kind: "base", value: items }),
      onDiscoveryState: (state) => published.push({ kind: "state", value: state }),
      onDiscovered: (value) => published.push({ kind: "discovered", value }),
    });
    await vi.waitFor(() => {
      expect(executeMock).toHaveBeenCalledWith("locations.discover", {});
    });

    expect(executeMock).toHaveBeenNthCalledWith(1, "locations.list", { refresh: false });
    expect(executeMock).toHaveBeenNthCalledWith(2, "locations.discover", {});
    expect(published.map((entry) => entry.kind)).toEqual(["base", "state"]);
    expect((published[0]!.value as Array<{ label: string }>).map((item) => item.label)).toEqual([
      ...mounted.map((item) => item.label),
      ...saved.map((item) => item.nickname),
    ]);
    expect(queryMock).not.toHaveBeenCalledWith("DiscoveredLocations");

    discovery.resolve(null);
    queryMock.mockResolvedValueOnce({ DiscoveredLocations: snapshot });
    await loading;

    expect(queryMock).toHaveBeenLastCalledWith("DiscoveredLocations");
    expect(published.at(-1)).toEqual({ kind: "discovered", value: snapshot });
  });
});

describe("discovered sections and filtering", () => {
  it("keeps successful candidates beside partial errors and sorts Discovered last", () => {
    const toDiscoveredLocationItems = requiredFunction<(values: DiscoveredLocationCandidate[]) => unknown[]>(
      "toDiscoveredLocationItems",
    );
    const groupLocationItems = requiredFunction<(values: unknown[]) => Array<{ title: string; items: unknown[] }>>(
      "groupLocationItems",
    );
    if (!toDiscoveredLocationItems || !groupLocationItems) return;

    const snapshot: DiscoveredLocations = {
      candidates: [
        candidate(),
        candidate({
          host: "nas.local.",
          instance_name: "Office NAS",
          kind: "smb",
          location_id: "network-nas",
          port: 445,
          service_type: "_smb._tcp.local.",
        }),
      ],
      errors: [{ service_type: "_smb._tcp.local.", reason: "browse refused" }],
    };
    const discovered = toDiscoveredLocationItems(snapshot.candidates);
    const sections = groupLocationItems([
      ...discovered,
      {
        action: "open",
        actionCopy: "Open",
        availability: "Available",
        availabilityCopy: "Available",
        availableBytes: null,
        capacityCopy: "Space unknown",
        kind: "System",
        label: "Home",
        locationId: "home",
        locationIdForOpen: "home",
        root: "/home/me",
        totalBytes: null,
        usedRatio: null,
      },
    ]);

    expect(discovered).toHaveLength(snapshot.candidates.length);
    expect(snapshot.errors).toEqual([
      { service_type: "_smb._tcp.local.", reason: "browse refused" },
    ]);
    expect(sections.map((section) => section.title)).toEqual(["System", "Discovered"]);
    expect(sections.at(-1)?.items).toEqual(discovered);
  });

  it("matches candidate label, host, service type, and decimal port", () => {
    const toDiscoveredLocationItems = requiredFunction<(values: DiscoveredLocationCandidate[]) => unknown[]>(
      "toDiscoveredLocationItems",
    );
    const filterLocationItems = requiredFunction<(values: unknown[], needle: string) => unknown[]>(
      "filterLocationItems",
    );
    if (!toDiscoveredLocationItems || !filterLocationItems) return;

    const fixtures = [
      candidate(),
      candidate({
        host: "archive.lan.",
        instance_name: "Records Vault",
        kind: "smb",
        port: 1445,
        service_type: "_smb._tcp.local.",
      }),
    ];
    const items = toDiscoveredLocationItems(fixtures);

    for (const needle of ["records vault", "ARCHIVE.LAN", "_SMB._TCP", String(fixtures[1]!.port)]) {
      expect(filterLocationItems(items, needle)).toEqual([items[1]]);
    }
    expect(filterLocationItems(items, String(fixtures[0]!.port))).toEqual([items[0]]);
  });
});

describe("discovered candidate activation", () => {
  it("returns only a secret-free SFTP form prefill", async () => {
    const toDiscoveredLocationItems = requiredFunction<(values: DiscoveredLocationCandidate[]) => unknown[]>(
      "toDiscoveredLocationItems",
    );
    const activateLocationItem = requiredFunction<(item: unknown, pane: "left" | "right") => Promise<unknown>>(
      "activateLocationItem",
    );
    if (!toDiscoveredLocationItems || !activateLocationItem) return;

    const fixture = candidate();
    const [item] = toDiscoveredLocationItems([fixture]);
    const outcome = await activateLocationItem(item, "right") as {
      kind: string;
      prefill: Record<string, unknown>;
    };

    expect(outcome).toEqual({
      kind: "connection-prefill",
      prefill: {
        auto_reconnect: false,
        host: fixture.host,
        kind: "sftp",
        nickname: fixture.instance_name,
        port: fixture.port,
        remote_root: "/",
        username: "",
      },
    });
    expect(outcome.prefill).not.toHaveProperty("password");
    expect(executeMock).not.toHaveBeenCalled();
  });

  it("opens correlated SMB in the target pane", async () => {
    const toDiscoveredLocationItems = requiredFunction<(values: DiscoveredLocationCandidate[]) => unknown[]>(
      "toDiscoveredLocationItems",
    );
    const activateLocationItem = requiredFunction<(item: unknown, pane: "left" | "right") => Promise<unknown>>(
      "activateLocationItem",
    );
    if (!toDiscoveredLocationItems || !activateLocationItem) return;

    const smb = candidate({ kind: "smb", location_id: "network-share", port: 445 });
    const [item] = toDiscoveredLocationItems([smb]);

    await expect(activateLocationItem(item, "left")).resolves.toEqual({
      commandId: "locations.open",
      kind: "command",
    });
    expect(executeMock).toHaveBeenCalledWith("locations.open", {
      id: smb.location_id,
      pane: "left",
    });
  });

  it("keeps unmounted SMB inert and labels it Mount with OS", async () => {
    const toDiscoveredLocationItems = requiredFunction<(values: DiscoveredLocationCandidate[]) => unknown[]>(
      "toDiscoveredLocationItems",
    );
    const activateLocationItem = requiredFunction<(item: unknown, pane: "left" | "right") => Promise<unknown>>(
      "activateLocationItem",
    );
    if (!toDiscoveredLocationItems || !activateLocationItem) return;

    const [item] = toDiscoveredLocationItems([
      candidate({ kind: "smb", location_id: null, port: 445 }),
    ]) as Array<{ actionCopy: string }>;
    expect(item).toBeDefined();
    if (!item) return;

    expect(item.actionCopy).toBe("Mount with OS");
    await expect(activateLocationItem(item, "right")).resolves.toBeNull();
    expect(executeMock).not.toHaveBeenCalled();
  });
});

describe("locations overlay keyboard boundary", () => {
  it("stops Escape and cancels without navigating", () => {
    const handleLocationsOverlayKey = requiredFunction<(
      event: { key: string; preventDefault: () => void; stopPropagation: () => void },
      actions: Record<string, () => void>,
    ) => void>("handleLocationsOverlayKey");
    if (!handleLocationsOverlayKey) return;
    const event = { key: "Escape", preventDefault: vi.fn(), stopPropagation: vi.fn() };
    const actions = { cancel: vi.fn(), confirm: vi.fn(), moveDown: vi.fn(), moveUp: vi.fn() };

    handleLocationsOverlayKey(event, actions);

    expect(event.stopPropagation).toHaveBeenCalledOnce();
    expect(event.preventDefault).toHaveBeenCalledOnce();
    expect(actions.cancel).toHaveBeenCalledOnce();
    expect(actions.confirm).not.toHaveBeenCalled();
    expect(actions.moveDown).not.toHaveBeenCalled();
    expect(actions.moveUp).not.toHaveBeenCalled();
  });

  it("stops an ordinary input key without preventing text entry", () => {
    const handleLocationsOverlayKey = requiredFunction<(
      event: { key: string; preventDefault: () => void; stopPropagation: () => void },
      actions: Record<string, () => void>,
    ) => void>("handleLocationsOverlayKey");
    if (!handleLocationsOverlayKey) return;
    const event = { key: "x", preventDefault: vi.fn(), stopPropagation: vi.fn() };
    const actions = { cancel: vi.fn(), confirm: vi.fn(), moveDown: vi.fn(), moveUp: vi.fn() };

    handleLocationsOverlayKey(event, actions);

    expect(event.stopPropagation).toHaveBeenCalledOnce();
    expect(event.preventDefault).not.toHaveBeenCalled();
    expect(Object.values(actions).every((action) => action.mock.calls.length === 0)).toBe(true);
  });
});

describe("discovered accessible copy", () => {
  it("names a row with its instance, endpoint, service, and honest action", () => {
    const toDiscoveredLocationItems = requiredFunction<(values: DiscoveredLocationCandidate[]) => unknown[]>(
      "toDiscoveredLocationItems",
    );
    const locationMenuItemAriaLabel = requiredFunction<(item: unknown) => string>(
      "locationMenuItemAriaLabel",
    );
    if (!toDiscoveredLocationItems || !locationMenuItemAriaLabel) return;
    const fixture = candidate({ kind: "smb", location_id: null, port: 445 });
    const [item] = toDiscoveredLocationItems([fixture]);

    const label = locationMenuItemAriaLabel(item);

    for (const text of [fixture.instance_name, fixture.host, fixture.service_type, String(fixture.port), "Mount with OS"]) {
      expect(label).toContain(text);
    }
  });
});
