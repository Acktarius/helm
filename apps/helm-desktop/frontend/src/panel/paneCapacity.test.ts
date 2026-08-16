import { describe, expect, it } from "vitest";
import { paneCapacityPresentation, runPaneCapacityHydration } from "./paneCapacity";

const GIB = 1024 ** 3;

describe("paneCapacityPresentation", () => {
  it("formats binary used and free copy for wide and narrow panes", () => {
    const total = 200 * GIB;
    const available = 75 * GIB;
    const used = (total - available) / GIB;
    const free = available / GIB;

    expect(paneCapacityPresentation({ total_bytes: total, available_bytes: available })).toEqual({
      state: "known",
      totalBytes: total,
      availableBytes: available,
      usedBytes: total - available,
      usedRatio: (total - available) / total,
      usedCopy: `${used} GiB used`,
      freeCopy: `${free} GiB free`,
      wideCopy: `${used} GiB used · ${free} GiB free`,
      narrowCopy: `${free} GiB free`,
      meterText: `${used} GiB used, ${free} GiB free, ${total / GIB} GiB total`,
    });
  });

  it("clamps used space without clamping the raw free value", () => {
    const total = 8 * GIB;
    const available = total + 2 * GIB;

    expect(paneCapacityPresentation({ total_bytes: total, available_bytes: available })).toMatchObject({
      usedBytes: 0,
      availableBytes: available,
      usedRatio: 0,
      usedCopy: "0 B used",
      freeCopy: `${available / GIB} GiB free`,
      wideCopy: `0 B used · ${available / GIB} GiB free`,
      narrowCopy: `${available / GIB} GiB free`,
    });
  });

  it("keeps a known zero pair truthful without a determinate meter", () => {
    expect(paneCapacityPresentation({ total_bytes: 0, available_bytes: 0 })).toEqual({
      state: "known",
      totalBytes: 0,
      availableBytes: 0,
      usedBytes: 0,
      usedRatio: null,
      usedCopy: "0 B used",
      freeCopy: "0 B free",
      wideCopy: "0 B used · 0 B free",
      narrowCopy: "0 B free",
      meterText: null,
    });
  });

  it("reports unavailable capacity without fabricating values", () => {
    expect(paneCapacityPresentation(null)).toEqual({
      state: "unavailable",
      totalBytes: null,
      availableBytes: null,
      usedBytes: null,
      usedRatio: null,
      usedCopy: null,
      freeCopy: null,
      wideCopy: "Space unavailable",
      narrowCopy: "Space unavailable",
      meterText: null,
    });
  });

  it("distinguishes pending space from settled unavailable space while known capacity wins", () => {
    expect(paneCapacityPresentation(null, true)).toMatchObject({
      state: "pending",
      wideCopy: "Checking space…",
      narrowCopy: "Checking space…",
      usedRatio: null,
    });
    expect(paneCapacityPresentation(null, false)).toMatchObject({
      state: "unavailable",
      wideCopy: "Space unavailable",
      narrowCopy: "Space unavailable",
      usedRatio: null,
    });
    expect(
      paneCapacityPresentation({ total_bytes: 200 * GIB, available_bytes: 75 * GIB }, true),
    ).toMatchObject({ state: "known", freeCopy: "75 GiB free" });
  });

  it("settles once after successful startup hydration", async () => {
    let resolveHydration: (() => void) | undefined;
    const hydration = new Promise<void>((resolve) => {
      resolveHydration = resolve;
    });
    const events: string[] = [];

    const run = runPaneCapacityHydration({
      hydrate: () => {
        events.push("hydrate");
        return hydration;
      },
      settle: () => events.push("settle"),
      reportFailure: () => events.push("report"),
    });

    expect(events).toEqual(["hydrate"]);
    resolveHydration!();
    await run;
    expect(events).toEqual(["hydrate", "settle"]);
  });

  it("reports a rejected startup hydration and still settles once", async () => {
    const failure = new Error("worker unavailable");
    const events: unknown[] = [];

    await runPaneCapacityHydration({
      hydrate: () => Promise.reject(failure),
      settle: () => events.push("settle"),
      reportFailure: (error) => events.push(error),
    });

    expect(events).toEqual([failure, "settle"]);
  });
});
