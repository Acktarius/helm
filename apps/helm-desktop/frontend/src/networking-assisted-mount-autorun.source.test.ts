import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

describe("networking assisted-mount acceptance oracle", () => {
  it("drives discovered SMB through the explicit unified-dialog fields", () => {
    const main = readFileSync(new URL("./main.tsx", import.meta.url), "utf8");
    const autorun = main.slice(
      main.indexOf("async function runNetworkingAutorun"),
      main.indexOf("async function runConnectionsAutorun"),
    );

    expect(autorun).toContain("modalInputs.includes(assistedAddress)");
    expect(autorun).toContain("modalInputs.includes(assistedNickname)");
    expect(autorun).toContain("modalInputs.includes(assistedHost)");
    expect(autorun).toContain("modalInputs.includes(assistedShare)");
    expect(autorun).toContain("modalInputs.includes(assistedAutoReconnect)");
    expect(autorun).toContain('assistedType?.value === "smb"');
    expect(autorun).toContain("assistedHost.required");
    expect(autorun).toContain("!assistedHost.readOnly");
    expect(autorun).toContain("assistedShare.required");
    expect(autorun).toContain("assistedShare.value === assistedSmbShare");
    expect(autorun).toContain('[data-testid="add-network-location-overlay"]');
    expect(autorun).toContain('[data-testid="network-location-smb-nickname"]');
    expect(autorun).toContain('[data-testid="network-location-auto-reconnect"]');
    expect(autorun).toContain('[data-testid="network-location-smb-open"]');
    expect(autorun).not.toContain('[data-testid="network-location-smb-preview"]');
  });

  it("drives discovered SFTP through the same typed dialog", () => {
    const main = readFileSync(new URL("./main.tsx", import.meta.url), "utf8");
    const autorun = main.slice(
      main.indexOf("async function runNetworkingAutorun"),
      main.indexOf("async function runConnectionsAutorun"),
    );

    const sftpRoute = autorun.slice(autorun.indexOf("sftpRow.click()"));
    expect(sftpRoute).toContain('sftpType?.value === "sftp"');
    expect(sftpRoute).toContain('[data-testid="network-location-nickname"]');
    expect(sftpRoute).toContain('[data-testid="network-location-host"]');
    expect(sftpRoute).toContain('[data-testid="network-location-port"]');
    expect(sftpRoute).toContain('[data-testid="network-location-username"]');
    expect(sftpRoute).toContain("networkLocationDraft() != null");
    expect(sftpRoute).not.toContain('[data-testid="connections-overlay"]');
    expect(sftpRoute).not.toContain('[data-testid="smb-mount-overlay"]');
  });
});
