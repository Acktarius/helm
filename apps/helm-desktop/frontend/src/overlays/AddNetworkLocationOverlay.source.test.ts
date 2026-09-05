import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const component = readFileSync(
  new URL("./AddNetworkLocationOverlay.tsx", import.meta.url),
  "utf8",
);
const locations = readFileSync(
  new URL("./LocationsOverlay.tsx", import.meta.url),
  "utf8",
);

function openingTag(element: "input" | "select", id: string): string {
  const start = component.indexOf(`<${element}`, component.indexOf(`id="${id}"`) - 120);
  const end = component.indexOf(">", component.indexOf(`id="${id}"`));
  expect(start, `${id} opening tag start`).toBeGreaterThanOrEqual(0);
  expect(end, `${id} opening tag end`).toBeGreaterThan(start);
  return component.slice(start, end + 1);
}

describe("AddNetworkLocationOverlay production structure", () => {
  it("uses one native dialog with a native type selector and only the selected fields", () => {
    expect(component.match(/<dialog\b/g)).toHaveLength(1);
    expect(component).toContain('aria-labelledby="add-network-location-title"');
    expect(component).toContain('id="add-network-location-title"');
    expect(component).toContain('<label for="network-location-type"');
    const typeSelector = openingTag("select", "network-location-type");
    expect(typeSelector).toContain("add-network-location-overlay__select");
    expect(typeSelector).toContain("shell-overlay__filter");
    expect(component).toContain('<option value="sftp">SFTP</option>');
    expect(component).toContain('<option value="smb">SMB</option>');
    expect(component).toContain('when={draft().type === "sftp"}');
    for (const field of [
      "network-location-nickname",
      "network-location-smb-nickname",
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

  it("matches every input and selector to an explicit label", () => {
    const ids = [
      "network-location-address",
      "network-location-type",
      "network-location-smb-nickname",
      "network-location-smb-host",
      "network-location-share",
      "network-location-smb-auto-reconnect",
      "network-location-nickname",
      "network-location-sftp-host",
      "network-location-port",
      "network-location-username",
      "network-location-remote-root",
      "network-location-auto-reconnect",
    ];
    for (const id of ids) {
      expect(component, `${id} must have a matching label`).toContain(
        `for="${id}"`,
      );
    }
  });

  it("exposes required state and concrete address or missing-field focus targets", () => {
    for (const id of [
      "network-location-smb-host",
      "network-location-share",
      "network-location-nickname",
      "network-location-sftp-host",
      "network-location-port",
      "network-location-username",
    ]) {
      const tag = openingTag("input", id);
      expect(tag, `${id} native required state`).toMatch(/\brequired\b/);
      expect(tag, `${id} announced required state`).toContain('aria-required="true"');
    }
    for (const target of [
      "addressInputRef",
      "nicknameInputRef",
      "sftpHostInputRef",
      "portInputRef",
      "usernameInputRef",
      "smbHostInputRef",
      "shareInputRef",
      "focusFirstMissingRequiredField()",
    ]) {
      expect(component).toContain(target);
    }
  });

  it("keeps validation and announcements live", () => {
    expect(component).toContain("Fill fields");
    expect(component).toContain('role="alert"');
    expect(component).toContain('class="add-network-location-overlay__announcement"');
    expect(component).toContain('aria-live="polite"');
    expect(component).toContain("Save SFTP connection");
    expect(component).not.toContain("Preview");
    expect(component).toContain("Copy command");
    expect(component).toContain(': "Open"');
    expect(component).not.toContain("Open in system file manager");
    expect(component).not.toContain("System file manager opened.");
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

  it("uses named layout hooks while reusing shell inputs, buttons, and actions", () => {
    for (const className of [
      "add-network-location-overlay__body",
      "add-network-location-overlay__address",
      "add-network-location-overlay__type-field",
      "add-network-location-overlay__select",
      "add-network-location-overlay__fields",
      "add-network-location-overlay__checkbox",
      "add-network-location-overlay__plan",
      "add-network-location-overlay__announcement",
      "add-network-location-overlay__actions",
    ]) {
      expect(component).toContain(className);
    }
    expect(component).toContain("shell-overlay__filter");
    expect(component).toContain("shell-overlay__btn");
    expect(component).toContain("shell-overlay__actions add-network-location-overlay__actions");
  });

  it("keeps the manual menu action after scrollable content and outside listboxes", () => {
    const bodyEnd = locations.indexOf('</div>\n      <div class="locations-menu__footer" hidden={serverView()}>');
    const button = locations.indexOf("<button", bodyEnd);
    const lastListbox = locations.lastIndexOf('role="listbox"');
    expect(bodyEnd).toBeGreaterThan(lastListbox);
    expect(button).toBeGreaterThan(bodyEnd);
    expect(locations.slice(button)).toContain("Connect to server");
  });
});
