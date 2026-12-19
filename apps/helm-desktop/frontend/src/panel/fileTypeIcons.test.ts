import { describe, expect, it, vi } from "vitest";
import { createFileTypeIcons, ICON_BATCH_SIZE, ICON_CACHE_LIMIT, ICON_WINDOW_LIMIT } from "./fileTypeIcons";

const file = (name: string) => ({ name, is_dir: false, is_symlink: false });
function harness() {
  const jobs = new Map<number, () => void>();
  let sequence = 0;
  let resolve!: (catalog: { lookup: (extension: string) => string | null }) => void;
  let reject!: (error: Error) => void;
  const pending = new Promise<{ lookup: (extension: string) => string | null }>((yes, no) => { resolve = yes; reject = no; });
  const load = vi.fn(() => pending);
  const lookup = vi.fn((extension: string) => extension === "unknown" ? null : `art:${extension}`);
  const publish = vi.fn();
  const icons = createFileTypeIcons({
    load, publish,
    schedule: (job) => { const id = ++sequence; jobs.set(id, job); return () => { jobs.delete(id); }; },
  });
  const tick = () => { const next = jobs.entries().next().value; if (next) { jobs.delete(next[0]); next[1](); } };
  const loaded = async () => { resolve({ lookup }); await pending; await Promise.resolve(); };
  return { icons, jobs, load, lookup, publish, tick, loaded, reject };
}

describe("deferred file type icons", () => {
  it("skips system type work in SVG sets and resumes it on a live switch", async () => {
    const h = harness();
    const rows = [file("one.pdf"), file("two.zip")];
    h.icons.setWindow("same", rows, undefined, false);
    expect(h.jobs.size).toBe(0);
    h.icons.setWindow("same", rows, undefined, true);
    h.tick();
    await h.loaded();
    h.tick();
    expect(h.lookup.mock.calls.flat()).toEqual(["pdf", "zip"]);
    h.icons.setWindow("same", rows, undefined, false);
    expect(h.publish).toHaveBeenLastCalledWith(new Map());
  });

  it("starts with generic icons, defers loading, and coalesces duplicate suffixes", async () => {
    const h = harness();
    h.icons.setWindow("one", [file("a.rs"), file("b.RS"), file("c.png"), file("README"), { ...file("dir.rs"), is_dir: true }, { ...file("link.rs"), is_symlink: true }]);
    expect(h.load).not.toHaveBeenCalled();
    expect(h.lookup).not.toHaveBeenCalled();
    expect(h.publish).toHaveBeenLastCalledWith(new Map());
    expect(h.jobs.size).toBe(1);
    h.tick();
    expect(h.load).toHaveBeenCalledTimes(1);
    await h.loaded();
    h.tick();
    expect(h.lookup.mock.calls.flat()).toEqual(["rs", "png", "/name/README", "/directory"]);
    expect(h.publish).toHaveBeenLastCalledWith(new Map([["rs", "art:rs"], ["png", "art:png"], ["/name/README", "art:/name/README"], ["/directory", "art:/directory"]]));
  });

  it("keeps navigation independent of a pending catalog, discarding obsolete delivery", async () => {
    const h = harness();
    h.icons.setWindow("old", [file("old.rs")]);
    h.tick();
    const navigate = vi.fn(() => h.icons.setWindow("new", [file("new.png")]));
    navigate();
    expect(navigate).toHaveBeenCalledTimes(1);
    expect(h.lookup).not.toHaveBeenCalled();
    expect(h.jobs.size).toBe(0);
    await h.loaded();
    h.tick();
    expect(h.lookup.mock.calls.flat()).toEqual(["png"]);
    expect(h.publish).toHaveBeenLastCalledWith(new Map([["png", "art:png"]]));
    expect(h.load).toHaveBeenCalledTimes(1);
  });

  it("bounds pending jobs, per-turn lookups, windows and retained cache while scrolling", async () => {
    const h = harness();
    const rows = Array.from({ length: ICON_WINDOW_LIMIT * 3 }, (_, i) => file(`file.type${i}`));
    h.icons.setWindow("one", rows);
    h.tick();
    await h.loaded();
    while (h.jobs.size) {
      const before = h.lookup.mock.calls.length;
      expect(h.jobs.size).toBe(1);
      h.tick();
      expect(h.lookup.mock.calls.length - before).toBeLessThanOrEqual(ICON_BATCH_SIZE);
    }
    expect(h.lookup).toHaveBeenCalledTimes(ICON_WINDOW_LIMIT);
    expect(h.publish.mock.lastCall![0].size).toBe(ICON_WINDOW_LIMIT);
    // The last cache-sized set is retained; the entry immediately before it is evicted.
    const cachedBefore = h.lookup.mock.calls.length;
    h.icons.setWindow("cached", rows.slice(ICON_WINDOW_LIMIT - ICON_CACHE_LIMIT, ICON_WINDOW_LIMIT));
    while (h.jobs.size) h.tick();
    expect(h.lookup.mock.calls.length).toBe(cachedBefore);
    expect(ICON_CACHE_LIMIT).toBeLessThan(ICON_WINDOW_LIMIT);
    const before = h.lookup.mock.calls.length;
    h.icons.setWindow("two", [rows[ICON_WINDOW_LIMIT - ICON_CACHE_LIMIT - 1]!, rows[ICON_WINDOW_LIMIT - 1]!]);
    while (h.jobs.size) h.tick();
    expect(h.lookup.mock.calls.length - before).toBe(1);
  });

  it("does not restart work on cursor-only projection updates", async () => {
    const h = harness();
    h.icons.setWindow("same", [file("a.rs")]);
    h.tick();
    await h.loaded();
    h.tick();
    const publications = h.publish.mock.calls.length;
    for (let i = 0; i < 100; i++) h.icons.setWindow("same", [file("a.rs")]);
    expect(h.lookup).toHaveBeenCalledTimes(1);
    expect(h.jobs.size).toBe(0);
    expect(h.publish).toHaveBeenCalledTimes(publications);
  });

  it("cancels scheduled callbacks and ignores a late callback after navigation", async () => {
    const h = harness();
    h.icons.setWindow("old", [file("a.rs")]);
    const stale = [...h.jobs.values()][0]!;
    h.icons.setWindow("new", [file("a.png")]);
    stale();
    expect(h.load).not.toHaveBeenCalled();
    expect(h.jobs.size).toBe(1);
    h.tick();
    await h.loaded();
    h.tick();
    expect(h.lookup.mock.calls.flat()).toEqual(["png"]);
  });

  it.each([false, true])("disposal stops queued and pending deliveries (loading: %s)", async (loading) => {
    const h = harness();
    h.icons.setWindow("one", [file("a.rs")]);
    if (loading) h.tick();
    h.icons.dispose();
    const publications = h.publish.mock.calls.length;
    await h.loaded();
    h.tick();
    h.icons.setWindow("late", [file("a.png")]);
    expect(h.jobs.size).toBe(0);
    expect(h.lookup).not.toHaveBeenCalled();
    expect(h.publish).toHaveBeenCalledTimes(publications);
  });

  it("leaves unknown types generic and a failed catalog never retries", async () => {
    const h = harness();
    h.icons.setWindow("one", [file("a.unknown")]);
    h.tick();
    await h.loaded();
    h.tick();
    expect(h.publish).toHaveBeenLastCalledWith(new Map());
    const failed = harness();
    failed.icons.setWindow("one", [file("a.rs")]);
    failed.tick();
    failed.reject(new Error("unavailable"));
    await Promise.resolve();
    await Promise.resolve();
    failed.icons.setWindow("two", [file("b.png")]);
    failed.tick();
    expect(failed.load).toHaveBeenCalledTimes(1);
    expect(failed.lookup).not.toHaveBeenCalled();
    expect(failed.jobs.size).toBe(0);
    expect(failed.publish).toHaveBeenLastCalledWith(new Map());
  });
});
