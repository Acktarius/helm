import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

import {
  applyPaneRenameKey,
  beginPaneRename,
  suspendPaneRenameDraft,
  type PaneRenameDraft,
} from "./paneRenameDraft";
import type { RenameTarget } from "./inlineRename";

/**
 * The shell wiring is not renderable under `environment: "node"` (vitest cannot
 * mount a `.tsx`), so the assertions that the *shell* actually carries the draft
 * — rather than a row keeping it — are pinned against `main.tsx`'s source the
 * same way `FilePanel.inlineRename.source.test.ts` pins the panel's markup.
 * The decisions themselves are covered by value in `paneRenameDraft.test.ts`.
 */
const shell = readFileSync(new URL("../main.tsx", import.meta.url), "utf8");
const panel = readFileSync(new URL("./FilePanel.tsx", import.meta.url), "utf8");

function target(overrides: Partial<RenameTarget> = {}): RenameTarget {
  return {
    index: 6,
    generation: 33,
    source_id: 4,
    pane: "left",
    tab: 2,
    name: "notes.md",
    is_dir: false,
    ...overrides,
  };
}

const enter = { key: "Enter", ctrl: false, shift: false, meta: false, isComposing: false };

function liveDraft(): PaneRenameDraft {
  const opened = beginPaneRename(null, target());
  if (opened.draft === null || opened.decision !== null) throw new Error("fixture");
  return opened.draft;
}

describe("the shell owns the one draft", () => {
  it("keeps the draft in shell state rather than on a positional row", () => {
    expect(shell).toContain("const [renameDraft, setRenameDraft] = createSignal<PaneRenameDraft | null>(null)");
    // The draft is projected into the panel, and the panel's editor only
    // renders when the captured identity still resolves to the row.
    expect(shell).toContain("renaming={paneRenameEditorFor(renameDraft())}");
    expect(panel).toContain("isRenameRow(captured, {");
    expect(panel).toContain("generation: captured.generation,");
  });

  it("wires the editor's keys and text to the shell, not to the row", () => {
    expect(shell).toContain("onRenameKey={renameKeyDown}");
    expect(shell).toContain("onRenameText={renameTextChanged}");
    // The input's value is the draft's text — the shell's one copy.
    expect(panel).toContain("value={props.renaming?.text ?? entry().row.name}");
  });

  it("suspends on a scroll that would recycle the edited row", () => {
    // The scroller's own handler stays pinned to `fetchWindow` (the chrome
    // wiring audit owns that shape), so the recycle is witnessed by the editor
    // leaving the DOM instead: scrolling the captured row out of the rendered
    // window unmounts it.
    expect(shell).toContain("onRenameEditorUnmounted={() => renameScrolled()}");
    expect(panel).toContain("onRenameEditorUnmounted?.()");
    expect(panel).toContain("new MutationObserver");
    // The audit-pinned handler is untouched.
    expect(panel).toContain("onScroll={() => void fetchWindow()}");
  });

  it("suspends rather than discards when the pointer leaves the row", () => {
    expect(shell).toContain('suspendRename("left-the-row")');
    expect(shell).toContain('suspendRename("pane-navigation")');
    expect(shell).toContain('suspendRename("tab-closed")');
    // The editor's own clicks stop at the input.
    expect(panel).toContain("onClick={(event) => event.stopPropagation()}");
  });

  it("exposes Resume and Discard as real buttons", () => {
    expect(shell).toContain("Resume rename");
    expect(shell).toContain("Discard");
    expect(shell).toContain("resumeInlineRename");
    expect(shell).toContain("discardInlineRename");
    expect(shell).toContain("paneRenameStatus(renameDraft())");
  });

  it("reconciles a refresh through the captured identity, not the rendered position", () => {
    // The pane reports the row its window holds at the captured index; the
    // shell asks core before adopting it.
    expect(shell).toContain("onRenameRowResolved={noteRenameRow}");
    expect(panel).toContain(
      "props.onRenameRowResolved?.(row == null ? null : renameTarget(captured.index, row))",
    );
    expect(shell).toContain("reconcilePaneRename(");
    expect(shell).toContain('execute("select.context_prepare"');
    // Core's answer must name the draft's own object, not merely resolve.
    expect(shell).toContain("result.ContextScope.name === draft.target.name");
  });

  it("captures the context menu's own row, not the cursor row", () => {
    // A right-click never moves the cursor, so Rename on a non-cursor row must
    // take its identity from the pane that renders that row.
    expect(shell).toContain("resolveRenameTarget(intent.side, intent.tab, intent.index)");
    expect(shell).toContain("if (requiresInlineRename(id))");
    expect(shell).toContain("registerRenameRowResolver={registerRenameRowResolver}");
    expect(panel).toContain("props.registerRenameRowResolver");
    expect(panel).toContain("onCleanup(publisher(props.side, props.tab, resolve))");
  });

  it("routes Shift+F6 and shell chrome through one inline-rename entry point", () => {
    // Both the chord path and the fn-bar/palette/context-menu path land here.
    expect(shell).toContain("onNeedsRename: () => openInlineRenameFromChrome()");
    expect(shell).toContain("onNeedsRename: () => {");
    expect(shell).toContain("openInlineRenameFromChrome");
    // Opening never dispatches on its own: submit is the only gateway call,
    // and it carries the captured identity.
    expect(shell).toContain('coreCommands.execute("file.rename"');
    expect(shell).toContain("index: target.index");
    expect(shell).toContain("generation: target.generation");
    expect(shell).toContain("source_id: target.source_id");
  });

  it("never dispatches an empty name from the editor", () => {
    // Core's `RenameArgs` maps a bare `exec file.rename` to an empty name and
    // refuses it; the frontend must not be the one to send it.
    expect(shell).toMatch(/confirmedNameArgs\(rawName\)/);
    const submit = shell.indexOf("async function submitRenameDraft");
    expect(submit).toBeGreaterThan(-1);
    expect(shell.slice(submit, submit + 1600)).toContain("name,");
  });

  it("follows the submitted job to a real outcome instead of claiming success", () => {
    expect(shell).toContain("settlePaneRenameJob(draft, job.state as PaneRenameJobState)");
    // The existing queue card owns conflict resolution — no second surface.
    expect(shell).toContain("queue.job(draft.job)()");
    expect(shell).not.toContain("renameConflict");
    // A preflight refusal keeps the draft and shows the inline error.
    expect(shell).toContain("settlePaneRename(current, err)");
  });
});

describe("one draft per workspace, by value", () => {
  it("keeps the first draft when a second rename starts", () => {
    const first = liveDraft();
    const second = beginPaneRename(first, target({ index: 0, name: "other.txt" }));

    expect(second.decision).toBe("resolve-existing");
    expect(second.draft?.target.index).toBe(6);
    expect(second.draft?.text).toBe("notes.md");
  });

  it("leaves a suspended draft parked through an unrelated refresh", () => {
    const parked = suspendPaneRenameDraft(liveDraft(), "scrolled");
    // Suspension is not discard: identity and text both survive for Resume.
    expect(parked.state).toBe("suspended");
    expect(parked.text).toBe("notes.md");
    expect(parked.target).toEqual(target());
  });

  it("has exactly one submit per live draft", () => {
    const submitted = applyPaneRenameKey(liveDraft(), enter);
    expect(submitted.command).toEqual({ kind: "submit", name: "notes.md" });
    expect(applyPaneRenameKey(submitted.draft, enter).command).toBeNull();
  });
});
