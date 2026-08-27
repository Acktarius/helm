import { beforeEach, describe, expect, it, vi } from "vitest";

import type { ApiError, ChordResolution } from "../generated/api";

// The boundary is mocked, not the logic: what is under test is the sequence
// state machine — when a chord is accumulated, when it is cleared, and what
// gets dispatched — which is the only key-handling the frontend is allowed to
// have. Resolution itself belongs to core and is tested there.
const queryMock = vi.fn();
const executeMock = vi.fn();
vi.mock("../api", () => ({
  query: (...args: unknown[]) => queryMock(...args),
}));
vi.mock("../coreCommandGateway", () => ({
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

  /**
   * Regression: core defaults a missing `PageArgs.rows` to 1 — "PgDn moves
   * one row", indistinguishable from broken. The page size is viewport
   * geometry, which only the frontend knows, so the resolver injects the
   * active pane's visible row count when the binding carried no `rows`.
   */
  it("injects the measured page size into cursor.page_down", async () => {
    resolves({ Command: { id: "cursor.page_down", args: undefined } });
    const resolver = new ChordResolver({ pageRows: () => 36 });

    const outcome = await resolver.feed(press("PageDown"));

    expect(executeMock).toHaveBeenCalledWith("cursor.page_down", { rows: 36 });
    expect(outcome).toEqual({ kind: "executed", id: "cursor.page_down" });
  });

  it("keeps an explicit rows from the binding over the measured page size", async () => {
    resolves({ Command: { id: "cursor.page_up", args: { rows: 5 } } });
    const resolver = new ChordResolver({ pageRows: () => 36 });

    await resolver.feed(press("PageUp"));

    expect(executeMock).toHaveBeenCalledWith("cursor.page_up", { rows: 5 });
  });

  it("leaves page commands alone when no page size is measurable yet", async () => {
    resolves({ Command: { id: "cursor.page_down", args: undefined } });
    const resolver = new ChordResolver({ pageRows: () => undefined });

    await resolver.feed(press("PageDown"));

    expect(executeMock).toHaveBeenCalledWith("cursor.page_down", undefined);
  });

  it("does not inject page rows into non-page commands", async () => {
    resolves({ Command: { id: "cursor.down", args: undefined } });
    const resolver = new ChordResolver({ pageRows: () => 36 });

    await resolver.feed(press("ArrowDown"));

    expect(executeMock).toHaveBeenCalledWith("cursor.down", undefined);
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

/**
 * Permanent delete (tasks 7.1-7.3). The shell has no opinion about whether a
 * delete needs confirming — it dispatches, and only core's typed refusal
 * turns the outcome into a prompt.
 */
describe("permanent delete confirmation", () => {
  /** The shipped `Shift+Delete` binding carries no args at all. */
  function resolvesBareDelete() {
    queryMock.mockResolvedValueOnce({
      ChordResolution: { Command: { id: "file.delete_permanent" } },
    });
  }

  function refusal(target: string) {
    const err = new Error(`permanent delete of \`${target}\` requires confirmation`) as Error & {
      api: ApiError;
    };
    err.name = "CoreError";
    err.api = {
      kind: "ConfirmationRequired",
      reason: err.message,
      target,
      action: null,
    };
    return err;
  }

  it("turns core's typed refusal into needsConfirmation naming core's target", async () => {
    resolvesBareDelete();
    executeMock.mockRejectedValueOnce(refusal("/w/left/beta.txt"));
    const resolver = new ChordResolver();

    const outcome = await resolver.feed(press("Delete", { shiftKey: true }));

    // The chord dispatched with no args — core reads that as unconfirmed.
    expect(executeMock).toHaveBeenCalledWith("file.delete_permanent", undefined);
    expect(outcome).toEqual({
      kind: "needsConfirmation",
      id: "file.delete_permanent",
      target: "/w/left/beta.txt",
    });
    expect(resolver.sequence).toEqual([]);
  });

  it("carries every target of a multi-target refusal, unabridged", async () => {
    const target = "/w/left/alpha.txt, /w/left/beta.txt, /w/left/gamma.log";
    resolvesBareDelete();
    executeMock.mockRejectedValueOnce(refusal(target));
    const resolver = new ChordResolver();

    const outcome = await resolver.feed(press("Delete", { shiftKey: true }));

    expect(outcome).toEqual({
      kind: "needsConfirmation",
      id: "file.delete_permanent",
      target,
    });
  });

  /**
   * Task 7.3, and the reason it is a *resolver* test: the difference between
   * this case and the one above is nothing but what core answered. With
   * `confirm_permanent_delete` off core stops refusing, the delete simply
   * executes, and no prompt is reachable. The shell never asks what the
   * setting is — asserted below, since a `Query::Settings` here would mean
   * the shell had taken over the policy.
   */
  it("executes with no prompt when core does not refuse (setting off)", async () => {
    resolvesBareDelete();
    const resolver = new ChordResolver();

    const outcome = await resolver.feed(press("Delete", { shiftKey: true }));

    expect(outcome).toEqual({ kind: "executed", id: "file.delete_permanent" });
    expect(outcome.kind).not.toBe("needsConfirmation");
    expect(queryMock).toHaveBeenCalledTimes(1);
    expect(queryMock).toHaveBeenCalledWith({
      ResolveChord: { sequence: ["Shift+Delete"] },
    });
  });

  it("does not query the settings store on the refused path either", async () => {
    resolvesBareDelete();
    executeMock.mockRejectedValueOnce(refusal("/w/left/beta.txt"));
    const resolver = new ChordResolver();

    await resolver.feed(press("Delete", { shiftKey: true }));

    expect(queryMock).toHaveBeenCalledTimes(1);
    expect(queryMock).not.toHaveBeenCalledWith("Settings");
  });

  /**
   * The prompt is keyed on the command as well as the kind. Core has two
   * producers of `ConfirmationRequired` today (`file.delete_permanent`,
   * `file.trash`), but a third would otherwise inherit a "Delete
   * permanently?" prompt and a re-dispatch of `{confirmed: true}` into a
   * schema that denies unknown fields.
   */
  it("does not offer the delete prompt for a different command's confirmation", async () => {
    queryMock.mockResolvedValueOnce({
      ChordResolution: { Command: { id: "file.move" } },
    });
    executeMock.mockRejectedValueOnce(refusal("/w/left/beta.txt"));
    const resolver = new ChordResolver();

    const outcome = await resolver.feed(press("Delete"));

    expect(outcome.kind).toBe("failed");
    expect(outcome).not.toHaveProperty("target");
  });

  /** Any other refusal stays a plain failure — the prompt is for one kind. */
  it("reports an unrelated refusal as failed, not as a confirmation", async () => {
    const err = new Error("nothing is chosen") as Error & { api: ApiError };
    err.name = "CoreError";
    err.api = { kind: "NothingChosen", reason: "nothing is chosen", target: null, action: null };
    resolvesBareDelete();
    executeMock.mockRejectedValueOnce(err);
    const resolver = new ChordResolver();

    const outcome = await resolver.feed(press("Delete", { shiftKey: true }));

    expect(outcome).toEqual({ kind: "failed", message: "nothing is chosen" });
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

describe("shedding auto-repeat movement backlog", () => {
  it("ignores a third unresolved press of the same movement chord", async () => {
    const resolver = new ChordResolver();
    // Two presses in flight — their resolution queries never return.
    const parked: Array<(value: unknown) => void> = [];
    queryMock.mockImplementation(() => new Promise((r) => parked.push(r)));

    const first = resolver.feed(press("ArrowDown"));
    const second = resolver.feed(press("ArrowDown"));
    expect(queryMock).toHaveBeenCalledTimes(2);

    // Auto-repeat outruns the round trips: the surplus press is shed
    // without even a resolution query, and reports itself ignored.
    await expect(resolver.feed(press("ArrowDown"))).resolves.toEqual({ kind: "ignored" });
    expect(queryMock).toHaveBeenCalledTimes(2);

    for (const r of parked) {
      r({ ChordResolution: { Command: { id: "cursor.down", args: {} } } });
    }
    await expect(first).resolves.toMatchObject({ kind: "executed", id: "cursor.down" });
    await expect(second).resolves.toMatchObject({ kind: "executed", id: "cursor.down" });

    // Backlog drained — the next press feeds normally again.
    resolves({ Command: { id: "cursor.down", args: {} } });
    await expect(resolver.feed(press("ArrowDown"))).resolves.toMatchObject({
      kind: "executed",
      id: "cursor.down",
    });
  });

  it("tracks each movement chord separately", async () => {
    const resolver = new ChordResolver();
    const parked: Array<(value: unknown) => void> = [];
    queryMock.mockImplementation(() => new Promise((r) => parked.push(r)));

    void resolver.feed(press("ArrowDown"));
    void resolver.feed(press("ArrowDown"));
    // Down is saturated, Up is not.
    await expect(resolver.feed(press("ArrowDown"))).resolves.toEqual({ kind: "ignored" });
    void resolver.feed(press("ArrowUp"));
    expect(queryMock).toHaveBeenCalledTimes(3);
    for (const r of parked) {
      r({ ChordResolution: "Unbound" });
    }
  });

  it("never sheds a state-changing repeat", async () => {
    const resolver = new ChordResolver();
    const parked: Array<(value: unknown) => void> = [];
    queryMock.mockImplementation(() => new Promise((r) => parked.push(r)));

    void resolver.feed(press("Insert"));
    void resolver.feed(press("Insert"));
    void resolver.feed(press("Insert"));
    // Every Insert toggles a selection — all three must reach core.
    expect(queryMock).toHaveBeenCalledTimes(3);
    for (const r of parked) {
      r({ ChordResolution: "Unbound" });
    }
  });

  it("never sheds a movement key completing a pending prefix sequence", async () => {
    const resolver = new ChordResolver();
    // Open a prefix so the sequence is non-empty.
    resolves("Pending");
    await resolver.feed(press("k", { ctrlKey: true }));

    const parked: Array<(value: unknown) => void> = [];
    queryMock.mockImplementation(() => new Promise((r) => parked.push(r)));
    // Inside a sequence the movement key is a completion, not a repeat.
    void resolver.feed(press("ArrowDown"));
    expect(queryMock).toHaveBeenCalledTimes(2);
    for (const r of parked) {
      r({ ChordResolution: "Unbound" });
    }
  });
});

describe("shedding stale queued movement presses", () => {
  it("drops a movement press that sat in the input queue too long", async () => {
    const resolver = new ChordResolver();
    const stale = { ...press("ArrowDown"), timeStamp: performance.now() - 500 };
    await expect(resolver.feed(stale)).resolves.toEqual({ kind: "ignored" });
    expect(queryMock).not.toHaveBeenCalled();
  });

  it("feeds a fresh movement press normally", async () => {
    const resolver = new ChordResolver();
    resolves({ Command: { id: "cursor.down", args: {} } });
    const fresh = { ...press("ArrowDown"), timeStamp: performance.now() };
    await expect(resolver.feed(fresh)).resolves.toMatchObject({ kind: "executed" });
  });

  it("treats a foreign-epoch or missing timestamp as fresh", async () => {
    const resolver = new ChordResolver();
    resolves({ Command: { id: "cursor.down", args: {} } });
    // A stamp far in the future (different clock origin) must not shed.
    const foreign = { ...press("ArrowDown"), timeStamp: performance.now() + 1e12 };
    await expect(resolver.feed(foreign)).resolves.toMatchObject({ kind: "executed" });
    resolves({ Command: { id: "cursor.down", args: {} } });
    await expect(resolver.feed(press("ArrowDown"))).resolves.toMatchObject({ kind: "executed" });
  });

  it("never sheds a stale state-changing press", async () => {
    const resolver = new ChordResolver();
    resolves("Unbound");
    const stale = { ...press("Insert"), timeStamp: performance.now() - 5_000 };
    await expect(resolver.feed(stale)).resolves.toMatchObject({ kind: "unbound" });
  });
});

describe("find.start chord opens the panel without executing", () => {
  it("resolves the chord and reports executed, but dispatches nothing to core", async () => {
    const resolver = new ChordResolver();
    resolves({ Command: { id: "find.start", args: {} } });
    await expect(resolver.feed(press("F7", { altKey: true }))).resolves.toMatchObject({
      kind: "executed",
      id: "find.start",
    });
    // The overlay's FORM dispatches find.start with the typed criteria; an
    // argless chord execution would start a match-all walk of the pane dir.
    expect(executeMock).not.toHaveBeenCalled();
  });

  it("still executes a binding that carries real find args", async () => {
    const resolver = new ChordResolver();
    resolves({ Command: { id: "find.start", args: { name: "*.log" } } });
    await expect(resolver.feed(press("F7", { altKey: true }))).resolves.toMatchObject({
      kind: "executed",
      id: "find.start",
    });
    expect(executeMock).toHaveBeenCalledWith("find.start", { name: "*.log" });
  });
});
