import { describe, expect, it } from "vitest";

import type { RenameTarget } from "./inlineRename";
import {
  beginPaneRename,
  reconcilePaneRename,
  suspendPaneRenameDraft,
  type PaneRenameDraft,
} from "./paneRenameDraft";

function target(overrides: Partial<RenameTarget> = {}): RenameTarget {
  return {
    index: 2,
    generation: 50,
    source_id: 8,
    pane: "left",
    tab: 1,
    name: "invoice.pdf",
    is_dir: false,
    ...overrides,
  };
}

function liveDraft(): PaneRenameDraft {
  const opened = beginPaneRename(null, target());
  if (opened.draft === null || opened.decision !== null) throw new Error("fixture");
  return opened.draft;
}

/**
 * What a core-confirmed continuity check looks like. Every fixture below is
 * intentionally *discriminating*: the rejected candidate differs from the
 * accepted one in the field the rule keys on, so a rule that matched the wrong
 * candidate would fail rather than pass by coincidence.
 */
function coreConfirms(draft: PaneRenameDraft, row: RenameTarget | null): boolean {
  if (row == null) return false;
  // The same object: same tab, same source identity, same basename.
  return (
    row.pane === draft.target.pane &&
    row.tab === draft.target.tab &&
    row.source_id === draft.target.source_id &&
    row.name === draft.target.name
  );
}

describe("refresh reconciliation", () => {
  it("reattaches to the same object when core confirms continuity across a bump", () => {
    const draft = liveDraft();
    // The listing landed a batch, so the generation moved on; the object at
    // the captured index is still the same entry.
    const refreshed = target({ generation: 57 });
    const outcome = reconcilePaneRename(draft, refreshed, coreConfirms(draft, refreshed));

    expect(outcome.action).toBe("keep");
    expect(outcome.draft.state).toBe("live");
    expect(outcome.draft.text).toBe("invoice.pdf");
    // The captured basename and text are never rewritten from the listing.
    expect(outcome.draft.text).toBe(draft.text);
    // The refreshed identity is adopted only through the confirmed check.
    expect(outcome.draft.target.generation).toBe(57);
    expect(outcome.draft.target.source_id).toBe(8);
  });

  it("suspends with a reason when the row is gone from the listing", () => {
    const outcome = reconcilePaneRename(liveDraft(), null, false);

    expect(outcome.action).toBe("suspend");
    expect(outcome.draft.state).toBe("suspended");
    // The draft text is kept for copy/discard; it is never retargeted.
    expect(outcome.draft.text).toBe("invoice.pdf");
    expect(outcome.draft.target).toEqual(target());
    expect(outcome.reason).toBe("missing");
  });

  it("refuses to reattach when a recycled row shares the index and basename but not the identity", () => {
    const draft = liveDraft();
    // The trap `reconcile.rs` names: same position, same basename, different
    // object — a different source generation and a different listing source.
    const recycled = target({ generation: 57, source_id: 9 });
    const outcome = reconcilePaneRename(draft, recycled, coreConfirms(draft, recycled));

    expect(outcome.action).toBe("suspend");
    expect(outcome.reason).toBe("recycled");
    expect(outcome.draft.text).toBe("invoice.pdf");
    expect(outcome.draft.target).toEqual(target());
  });

  it.each([
    ["a different basename at the same index", target({ name: "other.pdf" })],
    ["the same basename from another tab", target({ tab: 4 })],
    ["the same basename in the other pane", target({ pane: "right" })],
  ])("refuses to reattach after %s", (_label, candidate) => {
    const outcome = reconcilePaneRename(liveDraft(), candidate, coreConfirms(liveDraft(), candidate));

    expect(outcome.action).toBe("suspend");
    expect(outcome.draft.state).toBe("suspended");
    // Nothing about the draft moved to the candidate.
    expect(outcome.draft.target).toEqual(target());
  });

  it("trusts core's refusal even when the candidate looks identical", () => {
    const draft = liveDraft();
    const looksTheSame = target({ generation: 57 });
    const outcome = reconcilePaneRename(draft, looksTheSame, false);

    expect(outcome.action).toBe("suspend");
    expect(outcome.reason).toBe("recycled");
    expect(outcome.draft.text).toBe("invoice.pdf");
  });

  it("does not move a suspended draft and does not resurrect it", () => {
    const parked = suspendPaneRenameDraft(liveDraft(), "scrolled");
    const outcome = reconcilePaneRename(parked, target({ generation: 57 }), true);

    expect(outcome.action).toBe("keep");
    expect(outcome.draft).toBe(parked);
    expect(outcome.draft.state).toBe("suspended");
  });
});
