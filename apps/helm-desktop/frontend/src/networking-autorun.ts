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
  partialErrorService: string;
  expectedDiscoveryCount: number;
}

export interface NetworkingAutorunObservation {
  discoveryCount: number;
  smbHost: string | null;
  smbLocationId: string | null;
  sftpHost: string | null;
  partialErrorService: string | null;
  reachableAvailability: LocationAvailability | null;
  unavailableAvailability: LocationAvailability | null;
  actionCommand: "locations.open" | null;
  beforePath: string;
  actionPath: string;
}

export function networkingAutorunSucceeded(
  observed: NetworkingAutorunObservation,
  fixture: NetworkingAutorunFixture,
): boolean {
  return (
    observed.discoveryCount === fixture.expectedDiscoveryCount &&
    observed.smbHost === fixture.smbHost &&
    observed.smbLocationId === fixture.reachableLocationId &&
    observed.sftpHost === fixture.sftpHost &&
    observed.partialErrorService === fixture.partialErrorService &&
    observed.reachableAvailability === "Available" &&
    observed.unavailableAvailability === "Unavailable" &&
    observed.actionCommand === "locations.open" &&
    observed.actionPath === fixture.reachableRoot &&
    observed.actionPath !== observed.beforePath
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
