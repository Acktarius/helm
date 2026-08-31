import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

describe("networking assisted-mount acceptance oracle", () => {
  it("requires exactly the readonly host and required share inputs", () => {
    const main = readFileSync(new URL("./main.tsx", import.meta.url), "utf8");
    const autorun = main.slice(
      main.indexOf("async function runNetworkingAutorun"),
      main.indexOf("async function runConnectionsAutorun"),
    );

    expect(autorun).toContain("modalInputs.length === 2");
    expect(autorun).toContain("modalInputs.includes(assistedHost)");
    expect(autorun).toContain("modalInputs.includes(assistedShare)");
    expect(autorun).toContain("assistedHost.readOnly");
    expect(autorun).toContain("assistedShare.required");
    expect(autorun).toContain("assistedShare.value === assistedSmbShare");
  });
});
