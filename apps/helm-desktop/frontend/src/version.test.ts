import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import { HELM_VERSION } from "./version";

const read = (path: string) => readFileSync(path, "utf8");

it("shows the version the installer and the command-line tools carry", () => {
  expect(JSON.parse(read("../tauri.conf.json")).version).toBe(HELM_VERSION);
  for (const app of ["helm-cli", "helm-tui", "helm-desktop"]) {
    expect(read(`../../${app}/Cargo.toml`), app).toMatch(new RegExp(`^version = "${HELM_VERSION}"`, "m"));
  }
  expect(read("src/overlays/SettingsOverlay.tsx")).toContain("Helm {HELM_VERSION}");
});
