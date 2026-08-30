import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const source = (relative: string) =>
  readFileSync(new URL(relative, import.meta.url), "utf8");

describe("networking desktop autorun wiring", () => {
  it("registers and runs a dedicated networking request/report route", () => {
    const main = source("./main.tsx");
    const shell = source("../../src/lib.rs");
    const acceptance = source("../../src/acceptance.rs");

    expect(main).toContain("networkingAutorunRequested");
    expect(main).toContain("runNetworkingAutorun");
    expect(main).toContain("reportNetworkingResult");
    expect(main).toContain("onBase: (items) =>");
    expect(main).not.toContain("onBase: () => {}");
    expect(shell).toContain("networking_autorun_requested");
    expect(shell).toContain("report_networking_result");
    expect(acceptance).toContain('value == "networking"');
  });
});
