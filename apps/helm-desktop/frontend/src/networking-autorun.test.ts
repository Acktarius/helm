import { describe, expect, it } from "vitest";

import {
  networkingAutorunSucceeded,
  type NetworkingAutorunFixture,
  type NetworkingAutorunObservation,
} from "./networking-autorun";

const fixture: NetworkingAutorunFixture = {
  reachableLabel: "Office-NAS mounted",
  reachableRoot: "/fixture/office-nas",
  reachableLocationId: "loc:/fixture/office-nas",
  unavailableLabel: "Offline NAS",
  smbHost: "office-nas.local.",
  sftpHost: "sftp-fixture.local.",
  partialErrorService: "_workstation._tcp.local.",
  expectedDiscoveryCount: 2,
};

const observed = (): NetworkingAutorunObservation => ({
  discoveryCount: fixture.expectedDiscoveryCount,
  smbHost: fixture.smbHost,
  smbLocationId: fixture.reachableLocationId,
  sftpHost: fixture.sftpHost,
  partialErrorService: fixture.partialErrorService,
  reachableAvailability: "Available",
  unavailableAvailability: "Unavailable",
  actionCommand: "locations.open",
  beforePath: "/fixture",
  actionPath: fixture.reachableRoot,
});

describe("networking autorun verdict", () => {
  it("requires every command-cache-query, availability, and action fact", () => {
    expect(networkingAutorunSucceeded(observed(), fixture)).toBe(true);

    for (const breakFact of [
      (value: NetworkingAutorunObservation) => { value.discoveryCount = 1; },
      (value: NetworkingAutorunObservation) => { value.smbLocationId = null; },
      (value: NetworkingAutorunObservation) => { value.sftpHost = null; },
      (value: NetworkingAutorunObservation) => { value.partialErrorService = null; },
      (value: NetworkingAutorunObservation) => { value.reachableAvailability = "Unknown"; },
      (value: NetworkingAutorunObservation) => { value.unavailableAvailability = "Unknown"; },
      (value: NetworkingAutorunObservation) => { value.actionCommand = null; },
      (value: NetworkingAutorunObservation) => { value.actionPath = value.beforePath; },
    ]) {
      const broken = observed();
      breakFact(broken);
      expect(networkingAutorunSucceeded(broken, fixture)).toBe(false);
    }
  });
});
