import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const component = readFileSync(
  new URL("./AddNetworkLocationOverlay.tsx", import.meta.url),
  "utf8",
);
const main = readFileSync(new URL("../main.tsx", import.meta.url), "utf8");
const autorun = main.slice(
  main.indexOf("async function runNetworkingAutorun"),
  main.indexOf("async function runConnectionsAutorun"),
);

function smbFieldsForm(): string {
  const start = component.indexOf("fallback={");
  const end = component.indexOf("}\n        >", start);
  expect(start).toBeGreaterThanOrEqual(0);
  expect(end).toBeGreaterThan(start);
  return component.slice(start, end);
}

function buttonByTestId(testId: string): string {
  const marker = `data-testid="${testId}"`;
  const markerAt = component.indexOf(marker);
  expect(markerAt, testId).toBeGreaterThanOrEqual(0);
  const start = component.lastIndexOf("<button", markerAt);
  const end = component.indexOf("</button>", markerAt);
  expect(start).toBeGreaterThanOrEqual(0);
  expect(end).toBeGreaterThan(start);
  return component.slice(start, end + "</button>".length);
}

describe("Add network location SMB Open overlay", () => {
  it("drops Preview and uses Open as the primary SMB action", () => {
    expect(component).not.toContain("network-location-smb-preview");
    expect(component).not.toContain("previewSmb");
    expect(component).not.toContain(': "Preview"');
    expect(component).not.toContain("Open in system file manager");
    expect(component).not.toContain("System file manager opened.");

    const open = buttonByTestId("network-location-smb-open");
    expect(open).toContain("shell-overlay__btn--primary");
    expect(open).toContain(': "Open"');
    expect(open).not.toContain("plan() == null");
    expect(smbFieldsForm()).toContain("openSmb");
  });

  it("shows SMB nickname and connect-at-startup without credential inputs", () => {
    const smb = smbFieldsForm();
    expect(smb).toContain('data-testid="network-location-smb-nickname"');
    expect(smb).toContain('data-testid="network-location-host"');
    expect(smb).toContain('data-testid="network-location-share"');
    expect(smb).toContain('data-testid="network-location-auto-reconnect"');
    expect(smb).toContain("Connect at startup");
    expect(smb).not.toContain('type="password"');
    expect(component).not.toContain("controller.connect");
  });

  it("keeps Copy command, keyboard trapping, and live alerts", () => {
    expect(buttonByTestId("network-location-smb-copy")).toContain("Copy command");
    expect(buttonByTestId("network-location-smb-copy")).toContain(
      "plan() == null",
    );
    expect(component).toContain('role="alert"');
    expect(component).toContain('aria-live="polite"');
    expect(component).toContain("event.stopPropagation()");
    expect(component).toContain("dialogRef?.showModal()");
    expect(component).toContain("closeShellDialog(dialogRef)");
    expect(component).toContain("onClose={props.onClose}");
  });
});

describe("networking assisted-mount autorun Open selectors", () => {
  it("drives discovered SMB through Open and nickname fields, not Preview", () => {
    expect(autorun).toContain('[data-testid="add-network-location-overlay"]');
    expect(autorun).toContain('[data-testid="network-location-smb-open"]');
    expect(autorun).toContain('[data-testid="network-location-smb-nickname"]');
    expect(autorun).toContain('[data-testid="network-location-auto-reconnect"]');
    expect(autorun).not.toContain('[data-testid="network-location-smb-preview"]');
    expect(autorun).not.toContain("System file manager opened.");
  });
});
