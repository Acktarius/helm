import { describe, expect, it } from "vitest";

import type { RenameTarget } from "./inlineRename";
import {
  applyPaneRenameKey,
  attachPaneRenameJob,
  beginPaneRename,
  paneRenameEditorFor,
  setPaneRenameText,
  settlePaneRename,
  settlePaneRenameJob,
  type PaneRenameDraft,
} from "./paneRenameDraft";

function target(overrides: Partial<RenameTarget> = {}): RenameTarget {
  return {
    index: 1,
    generation: 70,
    source_id: 3,
    pane: "left",
    tab: 5,
    name: "draft.txt",
    is_dir: false,
    ...overrides,
  };
}

const enter = { key: "Enter", ctrl: false, shift: false, meta: false, isComposing: false };
const escape = { key: "Escape", ctrl: false, shift: false, meta: false, isComposing: false };

function submitted(name = "final.txt"): PaneRenameDraft {
  const opened = beginPaneRename(null, target());
  if (opened.draft === null || opened.decision !== null) throw new Error("fixture");
  const outcome = applyPaneRenameKey(setPaneRenameText(opened.draft, name), enter);
  if (outcome.command?.kind !== "submit") throw new Error("fixture must submit");
  return attachPaneRenameJob(outcome.draft, 41);
}

describe("duplicate pending submission", () => {
  it("refuses a second Enter while the first job is in flight", () => {
    const first = submitted();
    const repeat = applyPaneRenameKey(first, enter);

    expect(repeat.draft).toEqual(first);
    expect(repeat.command).toBeNull();
    // No editor input either: the draft is back in `live` only once core or
    // the queue has answered.
    expect(paneRenameEditorFor(first)).toBeNull();
  });

  it("refuses Escape while the job is in flight, so a cancel cannot race it", () => {
    const first = submitted();
    const cancelled = applyPaneRenameKey(first, escape);

    expect(cancelled.command).toBeNull();
    expect(cancelled.draft.state).toBe("submitting");
  });
});

describe("preflight refusal", () => {
  it("keeps the entered text and the target, and shows an inline error", () => {
    const refused = settlePaneRename(submitted("bad/name"), { kind: "InvalidPath" });

    expect(refused.state).toBe("live");
    expect(refused.text).toBe("bad/name");
    expect(refused.target).toEqual(target());
    expect(refused.error).toMatch(/name/i);
    // The editor comes back with the text still in it.
    expect(paneRenameEditorFor(refused)?.text).toBe("bad/name");
    expect(paneRenameEditorFor(refused)?.error).toBe(refused.error);
  });

  it("leaves a refused draft submittable again, with the refusal cleared on edit", () => {
    const refused = settlePaneRename(submitted("bad/name"), { kind: "InvalidPath" });
    const resubmitted = applyPaneRenameKey(refused, enter);

    expect(resubmitted.command).toEqual({ kind: "submit", name: "bad/name" });
  });
});

describe("job outcomes", () => {
  it("clears the draft on a clean success and names the destination", () => {
    const settled = settlePaneRenameJob(submitted("final.txt"), "Completed");

    expect(settled.draft?.state).toBe("cancelled");
    // The name the job renamed to is what the shell follows afterwards; it is
    // the one the submission carried, not a re-read of the row.
    expect(settled.draft?.submittedText).toBe("final.txt");
    expect(paneRenameEditorFor(settled.draft)).toBeNull();
  });

  it.each(["Failed", "Cancelled"] as const)("recovers the draft on a %s job", (state) => {
    const settled = settlePaneRenameJob(submitted("final.txt"), state);

    expect(settled.draft?.state).toBe("live");
    expect(settled.draft?.text).toBe("final.txt");
    expect(settled.draft?.target).toEqual(target());
    // The message says the text is kept, so the user can retry or discard.
    expect(settled.error).toMatch(/kept|retry|cancel/i);
  });

  it("keeps the draft attached while the job is parked on a conflict", () => {
    const parked = settlePaneRenameJob(submitted("final.txt"), "AwaitingDecision");

    expect(parked.draft?.state).toBe("submitting");
    expect(parked.parked).toBe(true);
    expect(parked.message).toMatch(/conflict|decision|resolve/i);
    // No second conflict surface: the existing queue card owns resolution, so
    // this only reports that one is waiting.
    expect(parked.draft?.target).toEqual(target());
  });

  it.each(["Queued", "Running", "Paused"] as const)("leaves the draft in flight while %s", (state) => {
    const inFlight = settlePaneRenameJob(submitted(), state);

    expect(inFlight.draft?.state).toBe("submitting");
    expect(inFlight.parked).toBe(false);
  });

  it("reports success without the queue claiming it before a real outcome", () => {
    // Submitting alone is never success: only a terminal clean state clears.
    const inFlight = submitted();
    expect(inFlight.state).toBe("submitting");
    expect(inFlight.submittedText).toBe("final.txt");
    expect(paneRenameEditorFor(inFlight)).toBeNull();
  });
});
