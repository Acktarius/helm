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
  sftpNickname: "Build-SFTP",
  partialErrorService: "_workstation._tcp.local.",
  expectedDiscoveryCount: 2,
};

const observed = (): NetworkingAutorunObservation => ({
  lateArrival: true,
  eventQuery: true,
  menuLive: true,
  sftpPrefill: true,
  discoveryCount: fixture.expectedDiscoveryCount,
  smbHost: fixture.smbHost,
  smbLocationId: fixture.reachableLocationId,
  sftpHost: fixture.sftpHost,
  partialErrorService: fixture.partialErrorService,
  reachableAvailability: "Available",
  unavailableAvailability: "Unavailable",
  prefillNickname: fixture.sftpNickname,
  prefillHost: fixture.sftpHost,
  prefillPort: 22,
  prefillUsername: "",
});

describe("networking autorun verdict", () => {
  it("requires every late-worker, event-query, live-menu, and SFTP-prefill fact", () => {
    expect(networkingAutorunSucceeded(observed(), fixture)).toBe(true);

    for (const breakFact of [
      (value: NetworkingAutorunObservation) => { value.lateArrival = false; },
      (value: NetworkingAutorunObservation) => { value.eventQuery = false; },
      (value: NetworkingAutorunObservation) => { value.menuLive = false; },
      (value: NetworkingAutorunObservation) => { value.sftpPrefill = false; },
      (value: NetworkingAutorunObservation) => { value.discoveryCount = 1; },
      (value: NetworkingAutorunObservation) => { value.smbLocationId = null; },
      (value: NetworkingAutorunObservation) => { value.sftpHost = null; },
      (value: NetworkingAutorunObservation) => { value.partialErrorService = null; },
      (value: NetworkingAutorunObservation) => { value.reachableAvailability = "Unknown"; },
      (value: NetworkingAutorunObservation) => { value.unavailableAvailability = "Unknown"; },
      (value: NetworkingAutorunObservation) => { value.prefillNickname = null; },
      (value: NetworkingAutorunObservation) => { value.prefillHost = null; },
      (value: NetworkingAutorunObservation) => { value.prefillPort = null; },
      (value: NetworkingAutorunObservation) => { value.prefillUsername = "someone"; },
    ]) {
      const broken = observed();
      breakFact(broken);
      expect(networkingAutorunSucceeded(broken, fixture)).toBe(false);
    }
  });
});
