/** Bridge and verdict for `HELM_UI_AUTORUN=networking`. */
import { invoke } from "@tauri-apps/api/core";

import type { LocationAvailability } from "./generated/api";

export interface NetworkingAutorunFixture {
  reachableLabel: string;
  reachableRoot: string;
  reachableLocationId: string;
  unavailableLabel: string;
  smbHost: string;
  sftpHost: string;
  sftpNickname: string;
  partialErrorService: string;
  expectedDiscoveryCount: number;
}

export interface NetworkingAutorunObservation {
  lateArrival: boolean;
  eventQuery: boolean;
  menuLive: boolean;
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
