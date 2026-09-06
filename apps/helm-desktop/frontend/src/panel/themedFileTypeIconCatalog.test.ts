import { beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));

/** A fresh module per test: the "one delivery per type per session" memo is
 *  module state, so it has to be re-created rather than reset by hand. */
async function freshCatalog() {
  vi.resetModules();
  return import("./fileTypeIconCatalog");
}

// Braces matter: `mockReset()` returns the mock, and an arrow that *returns*
// it hands vitest a value it treats as a per-test cleanup function — which it
// then calls, invoking `invoke()` with no arguments after every test.
beforeEach(() => {
  invoke.mockReset();
});

describe("themed file type catalog", () => {
  it("asks the shell for the exact requests at the configured size and returns what the theme answered", async () => {
    const catalog = await freshCatalog();
    invoke.mockResolvedValue([{ key: "rs", src: "data:image/svg+xml;base64,UlM=" }]);

    const art = await catalog.resolveThemed([
      { key: "rs", name: "main.rs" },
      { key: "png", name: "logo.png" },
    ]);

    expect(invoke).toHaveBeenCalledTimes(1);
    expect(invoke).toHaveBeenCalledWith("resolve_file_type_icons", {
      requests: [
        { key: "rs", name: "main.rs" },
        { key: "png", name: "logo.png" },
      ],
      sizePx: catalog.THEMED_ICON_REQUEST_PX,
    });
    // `png` was asked for and not answered — an ordinary "no themed icon for
    // this type", which must reach the caller as an absence, not an entry.
    expect(art).toEqual(new Map([["rs", "data:image/svg+xml;base64,UlM="]]));
  });

  it("asks at a size no smaller than the largest icon Helm can display, so a size change never re-asks", async () => {
    const catalog = await freshCatalog();
    const { ICON_SIZE_PX } = await import("../theme");
    expect(catalog.THEMED_ICON_REQUEST_PX).toBeGreaterThanOrEqual(
      Math.max(...Object.values(ICON_SIZE_PX)),
    );
  });

  it("serves two panes asking at the same moment from one ask, not two", async () => {
    // The first-ask race: both panes mount together and commonly list
    // overlapping types. Recording only the *settled* answer let each pane
    // start its own round trip for the same key.
    const catalog = await freshCatalog();
    let answer: (value: { key: string; src: string }[]) => void = () => {};
    invoke.mockReturnValueOnce(new Promise((resolve) => { answer = resolve; }));

    const left = catalog.resolveThemed([{ key: "rs", name: "main.rs" }]);
    const right = catalog.resolveThemed([{ key: "rs", name: "lib.rs" }]);
    answer([{ key: "rs", src: "data:image/svg+xml;base64,UlM=" }]);

    // Discriminating: both panes get the artwork, from a single ask.
    expect(await left).toEqual(new Map([["rs", "data:image/svg+xml;base64,UlM="]]));
    expect(await right).toEqual(new Map([["rs", "data:image/svg+xml;base64,UlM="]]));
    expect(invoke).toHaveBeenCalledTimes(1);
  });

  it("lets a second pane join an ask that then fails, without an error of its own", async () => {
    const catalog = await freshCatalog();
    let fail: (reason: Error) => void = () => {};
    invoke.mockReturnValueOnce(new Promise((_resolve, reject) => { fail = reject; }));

    const left = catalog.resolveThemed([{ key: "rs", name: "main.rs" }]);
    const right = catalog.resolveThemed([{ key: "rs", name: "lib.rs" }]);
    fail(new Error("no icon theme"));

    // The pane that asked hears the failure and falls back; the pane that
    // merely joined simply has no themed art, which is the same outcome.
    await expect(left).rejects.toThrow("no icon theme");
    expect(await right).toEqual(new Map());
    expect(invoke).toHaveBeenCalledTimes(1);
  });

  it("bounds what it remembers, so a tree of novel extensions cannot grow it forever", async () => {
    const catalog = await freshCatalog();
    invoke.mockImplementation((...call: unknown[]) => {
      const { requests } = call[1] as { requests: { key: string }[] };
      return Promise.resolve(
        requests.map(({ key }) => ({ key, src: `data:image/svg+xml;base64,${key}` })),
      );
    });
    // Ask for more distinct types than the memo may hold, in batches, then
    // ask again for the very first one.
    const total = 600;
    for (let offset = 0; offset < total; offset += 16) {
      const batch = [];
      for (let i = offset; i < Math.min(offset + 16, total); i += 1) {
        batch.push({ key: `ext${i}`, name: `file.ext${i}` });
      }
      await catalog.resolveThemed(batch);
    }
    const asksBefore = invoke.mock.calls.length;

    await catalog.resolveThemed([{ key: "ext0", name: "file.ext0" }]);

    // The oldest entry was evicted, so it is asked for again — the bound is
    // real. Discriminating against an unbounded memo, which would answer
    // from memory and add no call.
    expect(invoke.mock.calls.length).toBe(asksBefore + 1);
    // …and a recently-seen type is still remembered, so eviction is
    // oldest-first rather than a wholesale clear.
    await catalog.resolveThemed([{ key: `ext${total - 1}`, name: `file.ext${total - 1}` }]);
    expect(invoke.mock.calls.length).toBe(asksBefore + 1);
  });

  it("delivers each distinct type at most once per session, across panes", async () => {
    const catalog = await freshCatalog();
    invoke.mockResolvedValue([{ key: "rs", src: "data:image/png;base64,Rg==" }]);

    const first = await catalog.resolveThemed([{ key: "rs", name: "main.rs" }]);
    const second = await catalog.resolveThemed([{ key: "rs", name: "other.rs" }]);

    expect(invoke).toHaveBeenCalledTimes(1);
    expect(second).toEqual(first);
    expect(second).toEqual(new Map([["rs", "data:image/png;base64,Rg=="]]));
  });

  it("asks only for the types it has not already delivered", async () => {
    const catalog = await freshCatalog();
    invoke.mockResolvedValue([]);
    await catalog.resolveThemed([{ key: "rs", name: "main.rs" }]);
    invoke.mockClear();
    invoke.mockResolvedValue([{ key: "png", src: "data:image/png;base64,UA==" }]);

    const art = await catalog.resolveThemed([
      { key: "rs", name: "main.rs" },
      { key: "png", name: "logo.png" },
    ]);

    expect(invoke).toHaveBeenCalledWith("resolve_file_type_icons", {
      requests: [{ key: "png", name: "logo.png" }],
      sizePx: catalog.THEMED_ICON_REQUEST_PX,
    });
    expect(art).toEqual(new Map([["png", "data:image/png;base64,UA=="]]));
  });

  it("remembers an unavailable theme so it is asked once, and lets the caller fall back", async () => {
    const catalog = await freshCatalog();
    invoke.mockRejectedValue(new Error("themed icons are unavailable: no icon theme"));

    await expect(catalog.resolveThemed([{ key: "rs", name: "main.rs" }])).rejects.toThrow(
      "themed icons are unavailable",
    );
    invoke.mockClear();
    invoke.mockResolvedValue([{ key: "rs", src: "data:image/png;base64,Rg==" }]);
    await expect(catalog.resolveThemed([{ key: "rs", name: "main.rs" }])).resolves.toEqual(new Map());
    expect(invoke).not.toHaveBeenCalled();
  });

  it("still answers bundled artwork for every type the theme cannot supply", async () => {
    const catalog = await freshCatalog();
    expect(catalog.lookup("rs")).not.toBeNull();
    expect(catalog.lookup("unknown-extension")).toBeNull();
  });
});
