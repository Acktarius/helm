import { readFileSync } from "node:fs";

import { describe, expect, it } from "vitest";

const component = readFileSync(
  new URL("./ConnectionsOverlay.tsx", import.meta.url),
  "utf8",
);

describe("ConnectionsOverlay SMB row chrome", () => {
  it("renders kind-specific subtitle and hides the Helm credential badge for SMB", () => {
    expect(component).toContain("connectionRowSubtitle(entry)");
    expect(component).not.toContain(
      "{entry.kind} · {entry.username}@{entry.host}:{entry.port}",
    );
    expect(component).toContain("showsCredentialBadge(entry)");
    expect(component).not.toContain("Show when={entry.credential_present}");
  });
});

it("offers Disconnect for connected SMB rows separately from delete", () => {
  expect(component).toContain('<Show when={entry.connected}>');
  expect(component).not.toContain('entry.connected && entry.kind !== "smb"');
  expect(component).toContain("onDisconnect(entry.nickname)");
  expect(component).toContain("controller.setDeleteConfirm(entry.nickname)");
});
