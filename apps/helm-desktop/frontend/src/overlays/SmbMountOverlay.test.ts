import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const overlay = readFileSync(new URL("./SmbMountOverlay.tsx", import.meta.url), "utf8");
const locations = readFileSync(new URL("./LocationsOverlay.tsx", import.meta.url), "utf8");
const main = readFileSync(new URL("../main.tsx", import.meta.url), "utf8");
const styles = readFileSync(new URL("../styles/base.css", import.meta.url), "utf8");

describe("SMB mount assistance production overlay", () => {
  it("uses native shell modal chrome and focuses the required share field", () => {
    const shareStart = overlay.indexOf('data-testid="smb-mount-share"');
    const shareEnd = overlay.indexOf("/>", shareStart);
    const shareInput = overlay.slice(shareStart, shareEnd);
    expect(overlay).toContain('class="shell-overlay smb-mount-overlay"');
    expect(overlay).toContain("dialogRef?.showModal()");
    expect(overlay).toContain("createSmbMountActionGate");
    expect(overlay).toContain("actionGate.run(action, operation, success)");
    expect(overlay).toContain("actionGate.setShare(event.currentTarget.value)");
    expect(overlay).toContain("shareInputRef?.focus()");
    expect(overlay).toMatch(/data-testid="smb-mount-host"[\s\S]*readOnly/);
    expect(shareInput).toContain("required");
    expect(shareInput).toContain("disabled={busy()}");
    expect(overlay).toContain('aria-live="polite"');
    expect(overlay).toContain('role="alert"');
  });

  it("shows only core-owned plan text and the three explicit actions", () => {
    expect(overlay).toContain("current().url");
    expect(overlay).toContain("current().command");
    expect(overlay).toContain("Preview");
    expect(overlay).toContain("Copy command");
    expect(overlay).toContain("Open in system file manager");
    expect(overlay).not.toContain("Assistance preview ready.");
    expect(overlay).not.toMatch(/password|username|credential/i);
    expect(overlay).not.toMatch(/mounted/i);
  });

  it("is reached from the unmounted SMB location handoff and suppresses workspace chords", () => {
    expect(locations).toContain("props.onSmbAssist(outcome.host)");
    expect(main).toContain('import { SmbMountOverlay } from "./overlays/SmbMountOverlay"');
    expect(main).toContain("onSmbAssist={(host) =>");
    expect(main).toContain("<SmbMountOverlay");
    expect(main).toContain("smbMountOpen: smbMountHost() != null");
  });

  it("adds only a small token-based layout layer over shared controls", () => {
    expect(styles).toContain(".smb-mount-overlay__form");
    expect(styles).toContain(".smb-mount-overlay__value");
    const smbStyles = styles.slice(styles.indexOf(".smb-mount-overlay"));
    expect(smbStyles).toContain("var(--font-mono)");
    expect(smbStyles).toContain("var(--surface-sunken)");
  });
});
