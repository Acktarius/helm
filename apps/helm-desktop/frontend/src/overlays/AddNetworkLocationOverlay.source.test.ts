import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
const component = readFileSync(new URL("./AddNetworkLocationOverlay.tsx", import.meta.url), "utf8");
describe("Connect to server production structure", () => {
  it("uses a native dialog and automatic address entry with explicit protocol", () => {
    expect(component.match(/<dialog\b/g)).toHaveLength(1);
    expect(component).toContain("Connect to server");
    expect(component).toContain("Server or address");
    expect(component).toContain("smb://atheneum");
    expect(component).toContain("sftp://user@host");
    expect(component).not.toContain("Fill fields");
    expect(component).toContain('id="network-location-type"');
    expect(component).toContain('onInput={(event) =>');
  });
  it("labels fields, keeps advanced options and exposes explicit independent save choices", () => {
    for (const id of ["network-location-address", "network-location-type", "network-location-share", "network-location-username", "network-location-port", "network-location-remote-root", "network-location-nickname", "network-location-save-location", "network-location-auto-reconnect", "network-location-password", "network-location-store-password"]) {
      expect(component).toContain(`id="${id}"`);
      expect(component).toContain(`for="${id}"`);
    }
    expect(component).toContain("<summary>Advanced</summary>");
    expect(component).toContain("Save this location");
    expect(component).toContain("Save password in keychain");
    expect(component).toContain("!snap().saveLocation");
    expect(component).toContain("browseShares()");
  });
  it("preserves native dismissal, address/share/auth focus and live errors", () => {
    for (const text of ["dialogRef?.showModal()", "addressInputRef?.focus()", 'initialDraft.focusField === "share"', "shareInputRef?.focus()", "passwordInputRef?.focus()", "closeShellDialog(dialogRef)", "onClose={props.onClose}", "event.stopPropagation()", 'role="alert"', 'aria-live="polite"']) expect(component).toContain(text);
    expect(component).toContain('snap().hostKeyPrompt?.kind === "untrusted"');
    expect(component).toMatch(/Connection\s+refused/);
    expect(component).toContain('initialDraft.host !== ""');
    expect(component).toContain('initialDraft.username === ""');
  });
});


it("disables share browsing while the address is invalid", () => {
  const control = component.slice(component.indexOf('data-testid="network-location-browse"'));
  expect(control.slice(0, control.indexOf("onClick="))).toContain("snap().addressError");
});
