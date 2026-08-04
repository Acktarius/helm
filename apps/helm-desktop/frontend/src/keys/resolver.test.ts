import { beforeEach, describe, expect, it, vi } from "vitest";

import type { ChordResolution } from "../generated/api";

// The boundary is mocked, not the logic: what is under test is the sequence
// state machine — when a chord is accumulated, when it is cleared, and what
// gets dispatched — which is the only key-handling the frontend is allowed to
// have. Resolution itself belongs to core and is tested there.
const queryMock = vi.fn();
const executeMock = vi.fn();
vi.mock("../api", () => ({
  query: (...args: unknown[]) => queryMock(...args),
  execute: (...args: unknown[]) => executeMock(...args),
}));

const { ChordResolver } = await import("./resolver");

function resolves(resolution: ChordResolution) {
  queryMock.mockResolvedValueOnce({ ChordResolution: resolution });
}

function press(key: string, mods: Record<string, boolean> = {}) {
  return { key, ctrlKey: false, altKey: false, shiftKey: false, ...mods };
}

beforeEach(() => {
  queryMock.mockReset();
  executeMock.mockReset();
  executeMock.mockResolvedValue(undefined);
});

describe("feeding chords to core", () => {
  it("dispatches the command core resolved", async () => {
    resolves({ Command: { id: "nav.parent", args: {} } });
    const resolver = new ChordResolver();

    const outcome = await resolver.feed(press("Backspace"));

    expect(queryMock).toHaveBeenCalledWith({ ResolveChord: { sequence: ["Backspace"] } });
    expect(executeMock).toHaveBeenCalledWith("nav.parent", {});
    expect(outcome).toEqual({ kind: "executed", id: "nav.parent" });
    expect(resolver.sequence).toEqual([]);
  });

  /**
   * The multi-key case core exists to support. The frontend holds the
   * *sequence*, never a keymap — and it holds it only because core said
   * "Pending".
   */
  it("accumulates a pending prefix and resolves it on the next key", async () => {
    const resolver = new ChordResolver();

    resolves("Pending");
    const first = await resolver.feed(press("k", { ctrlKey: true }));
    expect(first).toEqual({ kind: "pending", sequence: ["Ctrl+K"] });
    expect(resolver.sequence).toEqual(["Ctrl+K"]);
    expect(executeMock).not.toHaveBeenCalled();

    resolves({ Command: { id: "some.command", args: {} } });
    const second = await resolver.feed(press("s", { ctrlKey: true }));

    // The whole sequence is re-sent, which is what lets core own the state
    // machine rather than the frontend replicating it.
    expect(queryMock).toHaveBeenLastCalledWith({
      ResolveChord: { sequence: ["Ctrl+K", "Ctrl+S"] },
    });
    expect(second).toEqual({ kind: "executed", id: "some.command" });
    expect(resolver.sequence).toEqual([]);
  });

  /**
   * A user who typed a prefix and then something unrelated has abandoned the
   * sequence. Holding on would make the *next* key resolve against a stale
   * prefix — a keyboard that acts on something typed several keystrokes ago.
   */
  it("clears the sequence when a chord turns out to be unbound", async () => {
    const resolver = new ChordResolver();
    resolves("Pending");
    await resolver.feed(press("k", { ctrlKey: true }));

    resolves("Unbound");
    const outcome = await resolver.feed(press("z"));

    expect(outcome).toEqual({ kind: "unbound", sequence: ["Ctrl+K", "Z"] });
    expect(resolver.sequence).toEqual([]);
    expect(executeMock).not.toHaveBeenCalled();
  });

  it("does nothing at all for a bare modifier", async () => {
    const resolver = new ChordResolver();
    const outcome = await resolver.feed(press("Control", { ctrlKey: true }));

    expect(outcome).toEqual({ kind: "ignored" });
    expect(queryMock).not.toHaveBeenCalled();
  });

  it("reports an unbound chord without dispatching anything", async () => {
    resolves("Unbound");
    const resolver = new ChordResolver();

    const outcome = await resolver.feed(press("q"));

    expect(outcome).toEqual({ kind: "unbound", sequence: ["Q"] });
    expect(executeMock).not.toHaveBeenCalled();
  });

  /**
   * A failed resolution must not strand a half-typed sequence: the next key
   * would then resolve against a prefix the user has no way to see or clear.
   */
  it("clears the sequence when resolution itself fails", async () => {
    const resolver = new ChordResolver();
    resolves("Pending");
    await resolver.feed(press("k", { ctrlKey: true }));

    queryMock.mockRejectedValueOnce(new Error("bridge is gone"));
    const outcome = await resolver.feed(press("s", { ctrlKey: true }));

    expect(outcome).toEqual({ kind: "failed", message: "bridge is gone" });
    expect(resolver.sequence).toEqual([]);
  });

  it("reports a command that failed to execute, having cleared the sequence", async () => {
    resolves({ Command: { id: "nav.enter", args: {} } });
    executeMock.mockRejectedValueOnce(new Error("no such tab"));
    const resolver = new ChordResolver();

    const outcome = await resolver.feed(press("Enter"));

    expect(outcome).toEqual({ kind: "failed", message: "no such tab" });
    expect(resolver.sequence).toEqual([]);
  });

  it("abandons a partial sequence on reset", async () => {
    const resolver = new ChordResolver();
    resolves("Pending");
    await resolver.feed(press("k", { ctrlKey: true }));
    expect(resolver.sequence).toEqual(["Ctrl+K"]);

    resolver.reset();
    expect(resolver.sequence).toEqual([]);
  });

  /**
   * Two panes must not share a pending prefix. Making the sequence instance
   * state rather than a module variable is what prevents it, so it is worth
   * one test.
   */
  it("keeps sequences separate between resolvers", async () => {
    const one = new ChordResolver();
    const two = new ChordResolver();

    resolves("Pending");
    await one.feed(press("k", { ctrlKey: true }));

    expect(one.sequence).toEqual(["Ctrl+K"]);
    expect(two.sequence).toEqual([]);
  });
});

describe("name-requiring file commands", () => {
  it("returns needsName for file.mkdir without executing", async () => {
    resolves({ Command: { id: "file.mkdir", args: {} } });
    const resolver = new ChordResolver();

    const outcome = await resolver.feed(press("F7"));

    expect(outcome).toEqual({ kind: "needsName", id: "file.mkdir" });
    expect(executeMock).not.toHaveBeenCalled();
    expect(resolver.sequence).toEqual([]);
  });

  it("returns needsName for file.rename without executing", async () => {
    resolves({ Command: { id: "file.rename", args: {} } });
    const resolver = new ChordResolver();

    const outcome = await resolver.feed(press("F6", { shiftKey: true }));

    expect(outcome).toEqual({ kind: "needsName", id: "file.rename" });
    expect(executeMock).not.toHaveBeenCalled();
  });

  it("returns needsName for file.create without executing", async () => {
    resolves({ Command: { id: "file.create", args: {} } });
    const resolver = new ChordResolver();

    const outcome = await resolver.feed(press("F4", { shiftKey: true }));

    expect(outcome).toEqual({ kind: "needsName", id: "file.create" });
    expect(executeMock).not.toHaveBeenCalled();
    expect(resolver.sequence).toEqual([]);
  });

  it("executes file.copy immediately without a name prompt", async () => {
    resolves({ Command: { id: "file.copy", args: {} } });
    const resolver = new ChordResolver();

    const outcome = await resolver.feed(press("F5"));

    expect(executeMock).toHaveBeenCalledWith("file.copy", {});
    expect(outcome).toEqual({ kind: "executed", id: "file.copy" });
  });

  it("executes file.move and file.delete_permanent without a name prompt", async () => {
    const resolver = new ChordResolver();

    resolves({ Command: { id: "file.move", args: {} } });
    expect(await resolver.feed(press("F6"))).toEqual({
      kind: "executed",
      id: "file.move",
    });
    expect(executeMock).toHaveBeenCalledWith("file.move", {});

    resolves({ Command: { id: "file.delete_permanent", args: {} } });
    expect(await resolver.feed(press("Delete", { shiftKey: true }))).toEqual({
      kind: "executed",
      id: "file.delete_permanent",
    });
    expect(executeMock).toHaveBeenCalledWith("file.delete_permanent", {});
  });
});

describe("hotlist.go name-needed", () => {
  it("returns needsHotlist without executing when the chord resolves to hotlist.go", async () => {
    resolves({ Command: { id: "hotlist.go", args: {} } });
    const resolver = new ChordResolver();

    const outcome = await resolver.feed(press("d", { ctrlKey: true }));

    expect(outcome).toEqual({ kind: "needsHotlist" });
    expect(executeMock).not.toHaveBeenCalled();
    expect(resolver.sequence).toEqual([]);
  });

  it("does not return needsName for hotlist.go (picker, not generic prompt)", async () => {
    resolves({ Command: { id: "hotlist.go", args: {} } });
    const resolver = new ChordResolver();

    const outcome = await resolver.feed(press("d", { ctrlKey: true }));

    expect(outcome.kind).not.toBe("needsName");
    expect(outcome.kind).toBe("needsHotlist");
  });
});

describe("executed outcome pane carry", () => {
  it("carries pane=left from chord args on panel.drive_menu", async () => {
    resolves({ Command: { id: "panel.drive_menu", args: { pane: "left" } } });
    const resolver = new ChordResolver();

    const outcome = await resolver.feed(press("F1", { altKey: true }));

    expect(executeMock).toHaveBeenCalledWith("panel.drive_menu", { pane: "left" });
    expect(outcome).toEqual({
      kind: "executed",
      id: "panel.drive_menu",
      pane: "left",
    });
  });

  it("carries pane=right from chord args on panel.drive_menu", async () => {
    resolves({ Command: { id: "panel.drive_menu", args: { pane: "right" } } });
    const resolver = new ChordResolver();

    const outcome = await resolver.feed(press("F2", { altKey: true }));

    expect(outcome).toEqual({
      kind: "executed",
      id: "panel.drive_menu",
      pane: "right",
    });
    // Discriminating: left vs right must differ — a bug that always
    // reported "left" would pass the left-only case.
    expect(outcome).not.toEqual({
      kind: "executed",
      id: "panel.drive_menu",
      pane: "left",
    });
  });

  it("omits pane when args have no pane field", async () => {
    resolves({ Command: { id: "nav.parent", args: {} } });
    const resolver = new ChordResolver();

    const outcome = await resolver.feed(press("Backspace"));

    expect(outcome).toEqual({ kind: "executed", id: "nav.parent" });
    expect(outcome).not.toHaveProperty("pane");
  });
});
