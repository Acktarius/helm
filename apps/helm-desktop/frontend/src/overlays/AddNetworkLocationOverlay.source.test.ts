import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const component = readFileSync(
  new URL("./AddNetworkLocationOverlay.tsx", import.meta.url),
  "utf8",
);

describe("AddNetworkLocationOverlay production structure", () => {
  it("uses one native dialog with a native type selector and only the selected fields", () => {
    expect(component).toContain("<dialog");
    expect(component).toContain('aria-label="Add network location"');
    expect(component).toContain("<select");
    expect(component).toContain('<option value="sftp">SFTP</option>');
    expect(component).toContain('<option value="smb">SMB</option>');
    expect(component).toContain('when={draft().type === "sftp"}');
    for (const field of [
      "network-location-nickname",
      "network-location-host",
      "network-location-port",
      "network-location-username",
      "network-location-remote-root",
      "network-location-auto-reconnect",
      "network-location-share",
    ]) {
      expect(component).toContain(`data-testid="${field}"`);
    }
    expect(component).not.toContain('type="password"');
    expect(component).not.toContain("controller.connect");
  });

  it("labels the optional address shortcut and keeps validation live", () => {
    expect(component).toContain('data-testid="network-location-address"');
    expect(component).toContain('<label for="network-location-address">');
    expect(component).toContain("Fill fields");
    expect(component).toContain('role="alert"');
    expect(component).toContain('aria-live="polite"');
    expect(component).toContain("Save SFTP connection");
    expect(component).toContain("Preview");
    expect(component).toContain("Copy command");
    expect(component).toContain("Open in system file manager");
    expect(component).not.toMatch(/share (?:was )?mounted/i);
  });

  it("keeps keyboard focus and dismissal inside shared modal behavior", () => {
    expect(component).toContain("dialogRef?.showModal()");
    expect(component).toContain("focusFirstMissingRequiredField()");
    expect(component).toContain("addressInputRef?.focus()");
    expect(component).toContain("event.stopPropagation()");
    expect(component).toContain("closeShellDialog(dialogRef)");
    expect(component).toContain("onClose={props.onClose}");
  });
});
