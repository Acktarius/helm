import { describe, expect, it, vi } from "vitest";

import type {
  Command,
  JobInfo,
  JobState,
  MultiRenamePreviewResult,
  MultiRenamePreviewRow,
  Query,
  QueryResult,
} from "../generated/api";
import {
  applyDisabledReason,
  canApply,
  canUndo,
  createMultiRenameController,
  defaultMultiRenameRules,
  dismissMultiRename,
  multiRenameJobLabel,
  rowStatusClass,
  undoDisabledReason,
} from "./multirename";

function row(
  source: string,
  destination: string,
  status: MultiRenamePreviewRow["status"],
): MultiRenamePreviewRow {
  return { source, destination, status };
}

function previewResult(
  overrides: Partial<MultiRenamePreviewResult> & {
    rows?: MultiRenamePreviewRow[];
  } = {},
): MultiRenamePreviewResult {
  return {
    rows: overrides.rows ?? [],
    undo_slot_armed: overrides.undo_slot_armed ?? false,
    apply_job_completed: overrides.apply_job_completed ?? false,
  };
}

function job(partial: Partial<JobInfo> & Pick<JobInfo, "id" | "state">): JobInfo {
  return {
    id: partial.id,
    state: partial.state,
    verb: partial.verb ?? "multi-rename",
    progress: partial.progress ?? {
      bytes_done: 0,
      bytes_total: 0,
      items_done: 0,
      items_total: 0,
    },
    generation: partial.generation ?? 1,
    failure_count: partial.failure_count ?? 0,
    skipped: partial.skipped ?? 0,
    parked_on: partial.parked_on ?? null,
    awaiting_resume: partial.awaiting_resume ?? false,
  };
}

describe("defaultMultiRenameRules", () => {
  it("starts with empty search/replace and counter defaults matching core", () => {
    const rules = defaultMultiRenameRules();
    expect(rules.search).toBe("");
    expect(rules.replace).toBe("");
    expect(rules.counter_start).toBe(1);
    expect(rules.counter_step).toBe(1);
    expect(rules.counter_width).toBe(1);
    expect(rules.case).toBe("none");
  });
});

describe("apply gating", () => {
  it("allows apply only when every row is ok or unchanged", () => {
    const clean = [
      row("a.txt", "a.bak", "ok"),
      row("b.txt", "b.txt", "unchanged"),
    ];
    // Discriminating: collision on a different destination than either source.
    const dirty = [
      row("a.txt", "same.bak", "collision"),
      row("b.txt", "same.bak", "collision"),
    ];
    expect(clean[0]!.destination).not.toBe(clean[1]!.destination);
    expect(dirty[0]!.destination).toBe(dirty[1]!.destination);

    expect(canApply(clean)).toBe(true);
    expect(applyDisabledReason(clean)).toBeNull();

    expect(canApply(dirty)).toBe(false);
    expect(applyDisabledReason(dirty)).toMatch(/collision/i);

    expect(canApply([row("a.txt", "", "invalid")])).toBe(false);
    expect(applyDisabledReason([row("a.txt", "", "invalid")])).toMatch(/invalid/i);

    expect(canApply([])).toBe(false);
    expect(applyDisabledReason([])).toMatch(/preview/i);
  });
});

describe("undo gating", () => {
  it("enables undo only when the slot is armed and the apply job completed", () => {
    expect(canUndo(false, false)).toBe(false);
    expect(canUndo(true, false)).toBe(false);
    expect(canUndo(false, true)).toBe(false);
    expect(canUndo(true, true)).toBe(true);

    expect(undoDisabledReason(false, false)).toMatch(/no undo/i);
    expect(undoDisabledReason(true, false)).toMatch(/complet/i);
    expect(undoDisabledReason(true, true)).toBeNull();
  });
});

describe("rowStatusClass", () => {
  it("maps each wire status to a distinct token-backed class", () => {
    const classes = (
      ["ok", "unchanged", "collision", "invalid"] as const
    ).map(rowStatusClass);
    expect(new Set(classes).size).toBe(4);
    expect(rowStatusClass("collision")).toContain("collision");
    expect(rowStatusClass("ok")).not.toBe(rowStatusClass("collision"));
  });
});

describe("multiRenameJobLabel", () => {
  it("describes active multi-rename jobs and stays quiet when none apply", () => {
    const running = job({
      id: 3,
      state: "Running" as JobState,
      progress: {
        bytes_done: 0,
        bytes_total: 0,
        items_done: 1,
        items_total: 2,
      },
    });
    const copy = job({ id: 4, state: "Running" as JobState, verb: "copy" });
    // Discriminating: a copy job must not look like multi-rename progress.
    expect(running.verb).not.toBe(copy.verb);

    expect(multiRenameJobLabel([copy, running])).toMatch(/multi-rename/i);
    expect(multiRenameJobLabel([copy, running])).toMatch(/Running/i);
    expect(multiRenameJobLabel([copy])).toBeNull();
    expect(multiRenameJobLabel([])).toBeNull();
  });
});

describe("createMultiRenameController", () => {
  it("preview dispatches file.multi_rename.preview then re-queries MultiRenamePreview", async () => {
    const rows = [
      row("alpha.txt", "alpha.bak", "ok"),
      row("beta.txt", "beta.bak", "ok"),
    ];
    // Discriminating: destinations differ so a collapse-to-one-row bug fails.
    expect(rows[0]!.destination).not.toBe(rows[1]!.destination);

    const commands: Command[] = [];
    const queries: Query[] = [];
    const runQuery = vi.fn(async (q: Query): Promise<QueryResult> => {
      queries.push(q);
      return { MultiRenamePreview: previewResult({ rows }) };
    });
    const dispatch = vi.fn(async (c: Command): Promise<QueryResult | null> => {
      commands.push(c);
      return null;
    });

    const ctrl = createMultiRenameController({ query: runQuery, dispatch });
    ctrl.setOpen(true);
    ctrl.setRules({ search: ".txt", replace: ".bak" });
    await ctrl.preview();

    expect(commands).toEqual([
      {
        Execute: {
          id: "file.multi_rename.preview",
          args: {
            search: ".txt",
            replace: ".bak",
            counter_start: 1,
            counter_step: 1,
            counter_width: 1,
            case: "none",
          },
        },
      },
    ]);
    expect(queries).toEqual(["MultiRenamePreview"]);
    const snap = ctrl.snapshot();
    expect(snap.rows).toEqual(rows);
    expect(snap.loading).toBe(false);
    expect(snap.error).toBeNull();
    expect(canApply(snap.rows)).toBe(true);
  });

  it("rule edits that re-preview replace rows from a fresh query", async () => {
    const first = [row("a.txt", "a.txt", "unchanged")];
    const second = [
      row("a.txt", "a.bak", "ok"),
      row("b.txt", "b.bak", "ok"),
    ];
    expect(first[0]!.destination).not.toBe(second[0]!.destination);
    expect(second).toHaveLength(2);

    let calls = 0;
    const runQuery = vi.fn(async (): Promise<QueryResult> => {
      calls += 1;
      return {
        MultiRenamePreview: previewResult({
          rows: calls === 1 ? first : second,
        }),
      };
    });
    const dispatch = vi.fn(async (): Promise<QueryResult | null> => null);

    const ctrl = createMultiRenameController({ query: runQuery, dispatch });
    ctrl.setOpen(true);
    await ctrl.preview();
    expect(ctrl.snapshot().rows).toEqual(first);

    ctrl.setRules({ search: ".txt", replace: ".bak" });
    await ctrl.preview();
    expect(ctrl.snapshot().rows).toEqual(second);
    expect(ctrl.snapshot().rows[1]!.source).toBe("b.txt");
    expect(dispatch).toHaveBeenCalledTimes(2);
  });

  it("apply dispatches apply with current rules then re-queries preview + jobs", async () => {
    const beforeApply = previewResult({
      rows: [row("a.txt", "a.bak", "ok")],
      undo_slot_armed: false,
      apply_job_completed: false,
    });
    const afterApply = previewResult({
      rows: [row("a.txt", "a.bak", "ok")],
      undo_slot_armed: true,
      apply_job_completed: false,
    });
    expect(beforeApply.undo_slot_armed).not.toBe(afterApply.undo_slot_armed);

    let previewCalls = 0;
    const commands: Command[] = [];
    const runQuery = vi.fn(async (q: Query): Promise<QueryResult> => {
      if (q === "Jobs") {
        return {
          Jobs: [job({ id: 9, state: "Running" as JobState })],
        };
      }
      previewCalls += 1;
      return {
        MultiRenamePreview: previewCalls === 1 ? beforeApply : afterApply,
      };
    });
    const dispatch = vi.fn(async (c: Command): Promise<QueryResult | null> => {
      commands.push(c);
      return null;
    });

    const ctrl = createMultiRenameController({ query: runQuery, dispatch });
    ctrl.setRules({ search: ".txt", replace: ".bak" });
    await ctrl.preview();
    expect(canUndo(ctrl.snapshot().undoSlotArmed, ctrl.snapshot().applyJobCompleted)).toBe(
      false,
    );

    await ctrl.apply();
    const applyCmd = commands.find(
      (c) => typeof c === "object" && c !== null && "Execute" in c && c.Execute.id === "file.multi_rename.apply",
    );
    expect(applyCmd).toBeDefined();
    expect(applyCmd).toEqual({
      Execute: {
        id: "file.multi_rename.apply",
        args: {
          search: ".txt",
          replace: ".bak",
          counter_start: 1,
          counter_step: 1,
          counter_width: 1,
          case: "none",
        },
      },
    });
    expect(ctrl.snapshot().undoSlotArmed).toBe(true);
    expect(ctrl.snapshot().applyJobCompleted).toBe(false);
    expect(ctrl.snapshot().jobs.some((j) => j.verb === "multi-rename")).toBe(true);
    expect(canUndo(ctrl.snapshot().undoSlotArmed, ctrl.snapshot().applyJobCompleted)).toBe(
      false,
    );
    expect(undoDisabledReason(true, false)).toMatch(/complet/i);
  });

  it("undo dispatches file.multi_rename.undo when the slot is ready", async () => {
    const armed = previewResult({
      rows: [row("a.bak", "a.bak", "unchanged")],
      undo_slot_armed: true,
      apply_job_completed: true,
    });
    const spent = previewResult({
      rows: [row("a.bak", "a.bak", "unchanged")],
      undo_slot_armed: false,
      apply_job_completed: false,
    });
    expect(armed.undo_slot_armed).not.toBe(spent.undo_slot_armed);

    let previewCalls = 0;
    const commands: Command[] = [];
    const runQuery = vi.fn(async (q: Query): Promise<QueryResult> => {
      if (q === "Jobs") return { Jobs: [] };
      previewCalls += 1;
      return { MultiRenamePreview: previewCalls <= 1 ? armed : spent };
    });
    const dispatch = vi.fn(async (c: Command): Promise<QueryResult | null> => {
      commands.push(c);
      return null;
    });

    const ctrl = createMultiRenameController({ query: runQuery, dispatch });
    // Seed from a query without re-dispatching preview (armed after apply).
    await ctrl.refresh();
    expect(canUndo(ctrl.snapshot().undoSlotArmed, ctrl.snapshot().applyJobCompleted)).toBe(
      true,
    );

    await ctrl.undo();
    // No `args` key — the command takes NoArgs and serde refuses `{}`.
    expect(commands).toEqual([
      { Execute: { id: "file.multi_rename.undo" } },
    ]);
    expect(ctrl.snapshot().undoSlotArmed).toBe(false);
    expect(canUndo(ctrl.snapshot().undoSlotArmed, ctrl.snapshot().applyJobCompleted)).toBe(
      false,
    );
  });

  it("refuses apply while any row is collision/invalid without dispatching", async () => {
    const dirty = previewResult({
      rows: [row("a.txt", "x", "collision"), row("b.txt", "x", "collision")],
    });
    const commands: Command[] = [];
    const dispatch = vi.fn(async (c: Command): Promise<QueryResult | null> => {
      commands.push(c);
      return null;
    });
    const runQuery = vi.fn(async (): Promise<QueryResult> => ({
      MultiRenamePreview: dirty,
    }));

    const ctrl = createMultiRenameController({ query: runQuery, dispatch });
    await ctrl.preview();
    expect(canApply(ctrl.snapshot().rows)).toBe(false);

    await expect(ctrl.apply()).rejects.toThrow(/collision|invalid|apply/i);
    // preview was dispatched; apply must not have been.
    const applyCalls = commands.filter(
      (c) =>
        typeof c === "object" &&
        c !== null &&
        "Execute" in c &&
        c.Execute.id === "file.multi_rename.apply",
    );
    expect(applyCalls).toHaveLength(0);
  });
});

describe("dismissMultiRename", () => {
  it("clears the open signal and restores pane focus", async () => {
    const clearOpen = vi.fn();
    const focusPane = vi.fn();
    await dismissMultiRename({ clearOpen, focusPane });
    expect(clearOpen).toHaveBeenCalledTimes(1);
    expect(focusPane).toHaveBeenCalledTimes(1);
  });
});
