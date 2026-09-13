/** @vitest-environment jsdom */
/**
 * Rendered-DOM checks for the catalogue pane (task 5.2, review round 1).
 *
 * The rest of `src/panel` is deliberately DOM-free — the windowing contract is
 * arithmetic. These four claims are not: whether a rendered row actually
 * activates, whether a refused open actually puts its reason on screen,
 * whether the narrow layout leaves as many header cells as body cells, and
 * whether Escape actually closes the details panel. A source-text grep passes
 * all four while the pane is broken, which is how the first three shipped.
 */
import { afterEach, describe, expect, it } from "vitest";
import { render } from "solid-js/web";

import { CoreCommandGateway } from "../coreCommandGateway";
import type {
  CatalogueResult,
  CatalogueRow,
  Command,
  NetworkShares,
  OpenAttempt,
  PaneRoute,
  PaneSide,
  Query,
  QueryResult,
} from "../generated/api";
import { CataloguePanel } from "./CataloguePanel";

let dispose: (() => void) | undefined;
afterEach(() => {
  dispose?.();
  dispose = undefined;
  document.body.innerHTML = "";
});

function row(overrides: Partial<CatalogueRow> = {}): CatalogueRow {
  return {
    id: "ep:smb:atheneum.local",
    label: "atheneum.local",
    host: "atheneum.local",
    share: null,
    address: "smb://atheneum.local",
    protocol: "smb",
    observation: "found_nearby",
    observed_at_ms: null,
    saved_nicknames: [],
    mounts: [],
    capabilities: { browsable_server: true, connect_supported: false, disconnect_supported: false, reason: null },
    ...overrides,
  };
}

const windowOf = (rows: CatalogueRow[]): CatalogueResult => ({
  status: "window", view: "nearby", rows, offset: 0, generation: 1,
  retained_total: rows.length, matched_total: rows.length, truncated: false,
});

const shares = (): NetworkShares => ({
  browse_supported: true,
  browse_reason: null,
  truncated: false,
  servers: [{
    host: "atheneum.local", label: "atheneum.local", address: "smb://atheneum.local", truncated: false,
    browse: { request_id: 1, truncated: false, pending: false },
    shares: [{ host: "atheneum.local", share: "storage", address: "smb://atheneum.local/storage", mounts: [], saved_nicknames: [] }],
  }],
});

interface Mounted {
  host: HTMLElement;
  commands: Command[];
}

function mountPanel(options: {
  route: PaneRoute;
  side?: PaneSide;
  rows?: CatalogueRow[];
  outcomes?: OpenAttempt[];
}): Mounted {
  const commands: Command[] = [];
  const gateway = new CoreCommandGateway(async (command) => {
    commands.push(command);
    return null;
  });
  const queryCore = async (value: Query): Promise<QueryResult> => {
    if (typeof value !== "string" && "NetworkCatalogue" in value) {
      return { NetworkCatalogue: windowOf(options.rows ?? [row()]) };
    }
    if (typeof value !== "string" && "DiscoveryStatus" in value) {
      return { DiscoveryStatus: { status: { state: "idle" }, observations: [], round: 0, truncated: false, completion: null } };
    }
    if (value === "NetworkShares") return { NetworkShares: shares() };
    if (value === "OpenOutcomes") return { OpenOutcomes: options.outcomes ?? [] };
    throw new Error(`unexpected query ${JSON.stringify(value)}`);
  };

  const host = document.createElement("div");
  document.body.append(host);
  dispose = render(() => CataloguePanel({
    route: options.route,
    side: options.side ?? "right",
    revision: 0,
    commandGateway: gateway,
    queryCore,
    readOutcomes: async () => options.outcomes ?? [],
    wait: async () => undefined,
    onBack: () => undefined,
    onNetworkLocation: () => undefined,
    onChooseMount: () => undefined,
    onOpened: () => undefined,
    onOpenFailure: () => undefined,
  }), host);
  return { host, commands };
}

/** Let the panel's queued reads and effects settle. */
async function settle(): Promise<void> {
  for (let turn = 0; turn < 12; turn += 1) await Promise.resolve();
  await new Promise((resolve) => { setTimeout(resolve, 0); });
  for (let turn = 0; turn < 12; turn += 1) await Promise.resolve();
}

const networkRoute: PaneRoute = { kind: "network", view: "nearby", filter: "", cursor: null };

describe("a rendered row actually activates", () => {
  it("drills a server row into its Server route on double-click, for the row's own pane", async () => {
    const panel = mountPanel({ route: networkRoute, side: "left" });
    await settle();

    const target = panel.host.querySelector<HTMLElement>('[data-row-id="ep:smb:atheneum.local"]');
    expect(target).not.toBeNull();
    target!.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
    await settle();

    expect(panel.commands).toContainEqual({
      NavigateRoute: { pane: "left", route: { kind: "server", host: "atheneum.local", filter: "", cursor: null } },
    });
  });

  it("does the same on Enter, with the cursor on that row", async () => {
    const panel = mountPanel({ route: networkRoute, side: "right" });
    await settle();

    const target = panel.host.querySelector<HTMLElement>('[data-row-id="ep:smb:atheneum.local"]');
    target!.dispatchEvent(new FocusEvent("focus", { bubbles: true }));
    target!.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    await settle();

    expect(panel.commands).toContainEqual({
      NavigateRoute: { pane: "right", route: { kind: "server", host: "atheneum.local", filter: "", cursor: null } },
    });
  });
});

describe("a refused share open reaches the screen", () => {
  it("shows the operating system's own reason instead of reporting success", async () => {
    const panel = mountPanel({
      route: { kind: "server", host: "atheneum.local", filter: "", cursor: null },
      outcomes: [{ host: "atheneum.local", share: "storage", pane: "right", tab: 1, navigated: false, error: "Sign-in was cancelled." }],
    });
    await settle();

    const share = panel.host.querySelector<HTMLElement>('[data-row-id="smb://atheneum.local/storage"]');
    expect(share).not.toBeNull();
    share!.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
    await settle();

    expect(panel.host.querySelector('[role="alert"]')?.textContent).toContain("Sign-in was cancelled.");
  });
});

describe("the narrow layout stays a table", () => {
  it("leaves exactly as many visible header cells as body cells in each row", async () => {
    const panel = mountPanel({ route: networkRoute });
    await settle();

    const hidden = new Set(
      [...panel.host.querySelectorAll<HTMLElement>(".catalogue__table th, .catalogue__table td")]
        .filter((cell) => cell.classList.contains("catalogue__type"))
        .map((cell) => cell.tagName),
    );
    // The narrow rule hides `.catalogue__type`; if the header cell does not
    // carry the class, the columns fall out of step by exactly one.
    expect([...hidden].sort()).toEqual(["TD", "TH"]);

    const headerCells = panel.host.querySelectorAll(".catalogue__table thead th").length;
    const bodyCells = panel.host.querySelectorAll(".catalogue__table tbody tr")[0]?.children.length ?? 0;
    expect(bodyCells).toBe(headerCells);
  });
});

describe("Escape closes what it opened", () => {
  it("closes the row details panel", async () => {
    const unsupported = row({
      id: "ep:external:files.example.test:443",
      label: "files.example.test",
      protocol: "external",
      address: "webdav://files.example.test:443",
      capabilities: {
        browsable_server: false, connect_supported: false, disconnect_supported: false,
        reason: "Use external client; Helm does not open this service",
      },
    });
    const panel = mountPanel({ route: networkRoute, rows: [unsupported] });
    await settle();

    const target = panel.host.querySelector<HTMLElement>(`[data-row-id="${unsupported.id}"]`);
    target!.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
    await settle();
    expect(panel.host.querySelector('[data-testid="catalogue-detail"]')).not.toBeNull();

    panel.host.querySelector(".catalogue")!.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await settle();
    expect(panel.host.querySelector('[data-testid="catalogue-detail"]')).toBeNull();
  });
});
