/** Bridge and verdict for `HELM_UI_AUTORUN=networking`. */
import { invoke } from "@tauri-apps/api/core";

import type {
  ConnectionInfo,
  LocationAvailability,
  WorkspaceSnapshot,
} from "./generated/api";

interface NetworkingAdvisoryState {
  commandCount: number;
  activeSide: WorkspaceSnapshot["active_side"];
  left: { activeTab: number; tabs: Array<{ tab: number; path: string }> };
  right: { activeTab: number; tabs: Array<{ tab: number; path: string }> };
  connections: Array<{ nickname: string; locationId: string; connected: boolean }>;
}

/** Keep only the state an inert discovery row is forbidden to change. */
export function captureNetworkingAdvisoryState(
  commandCount: number,
  workspace: WorkspaceSnapshot,
  connections: readonly ConnectionInfo[],
): NetworkingAdvisoryState {
  const pane = (value: WorkspaceSnapshot["left"]) => ({
    activeTab: value.active_tab,
    tabs: value.tabs.map(({ tab, path }) => ({ tab, path })),
  });
  return {
    commandCount,
    activeSide: workspace.active_side,
    left: pane(workspace.left),
    right: pane(workspace.right),
    connections: connections.map(({ nickname, location_id, connected }) => ({
      nickname,
      locationId: location_id,
      connected,
    })),
  };
}

export function networkingAdvisoryStateUnchanged(
  before: NetworkingAdvisoryState,
  after: NetworkingAdvisoryState,
): boolean {
  return JSON.stringify(before) === JSON.stringify(after);
}

export interface NetworkingAutorunFixture {
  reachableLabel: string;
  reachableRoot: string;
  reachableLocationId: string;
  unavailableLabel: string;
  smbHost: string;
  sftpHost: string;
  sftpNickname: string;
  extraServiceType: string;
  extraHost: string;
  deviceLabel: string;
  deviceInfoServiceType: string;
  wsdServiceType: string;
  wsdHost: string;
  partialErrorService: string;
  expectedDiscoveryCount: number;
}

export interface NetworkingAutorunObservation {
  lateArrival: boolean;
  eventQuery: boolean;
  menuLive: boolean;
  mdnsExtra: boolean;
  wsComputer: boolean;
  deviceLabel: boolean;
  deviceInfoAbsent: boolean;
  advisoryInert: boolean;
  partialError: boolean;
  sftpPrefill: boolean;
  discoveryCount: number;
  smbHost: string | null;
  smbLocationId: string | null;
  sftpHost: string | null;
  partialErrorService: string | null;
  reachableAvailability: LocationAvailability | null;
  unavailableAvailability: LocationAvailability | null;
  prefillNickname: string | null;
  prefillHost: string | null;
  prefillPort: number | null;
  prefillUsername: string | null;
}

export function networkingAutorunSucceeded(
  observed: NetworkingAutorunObservation,
  fixture: NetworkingAutorunFixture,
): boolean {
  return (
    observed.lateArrival &&
    observed.eventQuery &&
    observed.menuLive &&
    observed.mdnsExtra &&
    observed.wsComputer &&
    observed.deviceLabel &&
    observed.deviceInfoAbsent &&
    observed.advisoryInert &&
    observed.partialError &&
    observed.sftpPrefill &&
    observed.discoveryCount === fixture.expectedDiscoveryCount &&
    observed.smbHost === fixture.smbHost &&
    observed.smbLocationId === fixture.reachableLocationId &&
    observed.sftpHost === fixture.sftpHost &&
    observed.partialErrorService === fixture.partialErrorService &&
    observed.reachableAvailability === "Available" &&
    observed.unavailableAvailability === "Unavailable" &&
    observed.prefillNickname === fixture.sftpNickname &&
    observed.prefillHost === fixture.sftpHost &&
    observed.prefillPort === 22 &&
    observed.prefillUsername === ""
  );
}

export async function networkingAutorunRequested(): Promise<boolean> {
  try {
    return await invoke<boolean>("networking_autorun_requested");
  } catch {
    return false;
  }
}

export async function loadNetworkingAutorunFixture(): Promise<NetworkingAutorunFixture> {
  return invoke<NetworkingAutorunFixture>("networking_autorun_fixture");
}

/** Release the socket-free acceptance probe after the real overlay is ready. */
export async function releaseNetworkingDiscovery(): Promise<void> {
  await invoke("release_networking_discovery");
}

export async function reportNetworkingResult(
  observed: NetworkingAutorunObservation,
  fixture: NetworkingAutorunFixture,
): Promise<void> {
  await invoke("report_networking_result", {
    result: {
      ok: networkingAutorunSucceeded(observed, fixture),
      ...observed,
    },
  }).catch((error: unknown) => {
    console.error("could not deliver networking autorun result", error);
  });
}
