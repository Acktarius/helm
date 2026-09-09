import { readFileSync } from "node:fs";

import { describe, expect, it } from "vitest";

const component = readFileSync(new URL("./ActivityRow.tsx", import.meta.url), "utf8");
const styles = readFileSync(new URL("../styles/base.css", import.meta.url), "utf8");
const shell = readFileSync(new URL("../main.tsx", import.meta.url), "utf8");

/**
 * Task 4.1 — the band replaces `ActivityRow.tsx`'s presentation. Source-
 * inspecting because Vitest here runs in `environment: node` and cannot
 * render `.tsx` (see `ActivityRow.source.test.ts` for the house pattern this
 * follows). This file is new in this session (not guarded); the pre-existing
 * `ActivityRow.source.test.ts` is guarded and covers what still holds
 * (outer row/undo shape, toggle contract, focus/hover, shrinkable layout) —
 * this file adds the new band-specific structural facts task 4.1 needs.
 */
describe("activity band — one authority, no re-derived priority", () => {
  it("reads the mode/target from the engine's QueueSummary via bandSelectionFromSummary", () => {
    expect(component).toContain("bandSelectionFromSummary(");
  });

  it("never re-derives targeting from the retired aggregate/single-target model", () => {
    expect(component).not.toContain("aggregateProgress");
    expect(component).not.toContain("activityStripTarget(");
  });

  it("lays out fixed action slots through actionSlots, not a hand-rolled control list", () => {
    expect(component).toContain("actionSlots(");
  });

  it("guards every addressed control's activation against a mid-gesture regroup", () => {
    expect(component).toContain("resolveActivation(");
  });

  it("renders truthful per-row text through bandText's pure helpers", () => {
    expect(component).toContain("rowPresentation(");
    expect(component).toContain("OVERALL_TRACK_LABEL");
  });
});

describe("activity band — Queue and Details are separate targets", () => {
  it("keeps exactly one Queue/History disclosure button carrying the panel-toggle contract", () => {
    const queueToggleMatches = component.match(/aria-controls="job-panel"/g) ?? [];
    expect(queueToggleMatches).toHaveLength(1);
    expect(component).toContain("aria-expanded={props.panelOpen}");
    expect(component).toContain("props.onTogglePanel()");
  });

  it("gives every row's Details a separate button that never also toggles the drawer", () => {
    // Details buttons are addressed by job id and call a distinct callback —
    // they must not carry the Queue toggle's aria-controls/aria-expanded pair.
    expect(component).toContain("onOpenDetails(");
    const detailsButtonPattern =
      /<button[^>]*data-action="details"[^>]*>[\s\S]{0,200}?<\/button>/g;
    const detailsButtons = component.match(detailsButtonPattern) ?? [];
    expect(detailsButtons.length).toBeGreaterThan(0);
    for (const button of detailsButtons) {
      expect(button).not.toContain('aria-controls="job-panel"');
    }
  });

  it("never makes the progress region itself a clickable whole-row toggle", () => {
    // The defect this unit retires: today's `activity-row__progress` is a
    // `<button>` that toggles the panel on any click inside it. The new
    // band's progress region is a plain container; only named, addressed
    // controls (Queue toggle, Details, Pause/Resume/Review/Cancel) are
    // buttons.
    expect(component).not.toMatch(/<button[^>]*\bclass="activity-row__progress"/);
  });
});

describe("activity band — absent current filename degrades honestly", () => {
  it("never renders an invented placeholder for a missing current file", () => {
    expect(component).not.toMatch(/Reading file|Loading file|Fetching file|Scanning file/i);
  });

  it("reserves the current-file line's height so a missing filename cannot shift the row", () => {
    expect(styles).toMatch(/\.activity-row__current-file\s*\{[^}]*min-height:[^}]*\}/s);
  });
});

describe("activity band — Overall label", () => {
  it("labels the single-mode compact track Overall, not a generic 'Progress'", () => {
    expect(component).toContain("{OVERALL_TRACK_LABEL}");
  });
});

/**
 * Task 4.1 fix brief, gap 1 — a two-mode band's running row must show
 * measured speed and estimated time, same as single mode. The previous round
 * fetched `Query::TransferDetail` only for the single-mode job; this closes
 * that by fetching it for both jobs a two-mode band names, and rendering the
 * result through the same speed/ETA text CompactRow shares with SingleRow.
 */
describe("activity band — two-mode rows carry measured speed and ETA", () => {
  it("fetches Query::TransferDetail through one bounded helper, not a per-mode special case", () => {
    // `transferDetailIds` (bandSelection.ts) is the single, pure, tested
    // source of which job ids need Query::TransferDetail — at most two, for
    // single and two mode only. The component effect just iterates it.
    expect(component).toContain("transferDetailIds(");
  });

  it("CompactRow (shared by two/many mode) renders the speed/ETA text when an Observation is present", () => {
    const compactRowBody = component.slice(
      component.indexOf("function CompactRow"),
      component.indexOf("function TwoRows"),
    );
    expect(compactRowBody).toContain("activity-row__speed-eta");
    expect(compactRowBody).toContain("speedEta");
  });

  it("passes the fetched Observation into CompactRow's presentation, not undefined", () => {
    const twoRowsBody = component.slice(
      component.indexOf("function TwoRows"),
      component.indexOf("function ManyRow"),
    );
    // TwoRows must read from the band's `observation` accessor per job id —
    // a bare `undefined` here would silently keep the gap open.
    expect(twoRowsBody).toContain("observation");
    expect(twoRowsBody).not.toMatch(/rowPresentation\([^)]*undefined/);
  });
});

/**
 * Task 4.1 fix brief, gap 2 — "Queued · Up next" must be derivable in single
 * and two modes as well as many, whenever the Active window's queued group
 * genuinely makes the next job knowable (`upNext.ts`'s `upNextJobId`, mirrored
 * from `Engine::queue_window`'s Active ordering, verified against
 * `Engine::start_next`/`start_ready`'s own selection scan).
 */
describe("activity band — 'Queued · Up next' from authoritative Active ordering", () => {
  it("derives up-next through the shared, tested helper, not a per-mode inline guess", () => {
    expect(component).toContain("upNextJobId(");
  });

  it("applies up-next in single mode", () => {
    const singleRowBody = component.slice(
      component.indexOf("function SingleRow"),
      component.indexOf("function CompactRow"),
    );
    expect(singleRowBody).toMatch(/upNext/);
  });

  it("applies up-next per addressed job in two mode", () => {
    const twoRowsBody = component.slice(
      component.indexOf("function TwoRows"),
      component.indexOf("function ManyRow"),
    );
    expect(twoRowsBody).toContain("upNext");
  });

  it("keeps applying up-next in many mode", () => {
    const manyRowBody = component.slice(
      component.indexOf("function ManyRow"),
      component.indexOf("export function ActivityRow"),
    );
    expect(manyRowBody).toContain("upNext");
  });
});

/**
 * Task 4.3 fix round 2 — the helper already returns three slots, but both
 * surfaces throw empty/Details away. These tests look at the DOM wiring and
 * CSS, not the token `actionSlots(`.
 */
function bandRowSlotsBody(): string {
  return component.slice(component.indexOf("function RowSlots"), component.indexOf("function IdleRow"));
}

function bandRowActionBody(): string {
  return component.slice(component.indexOf("function RowActionButton"), component.indexOf("function DetailsButton"));
}

describe("activity band — three slots on screen, including empty", () => {
  it("RowSlots mounts slot 0, 1 and 2 in that order so Details sits in the action cluster", () => {
    const rowSlots = bandRowSlotsBody();
    expect(rowSlots).toContain("slots()[0]");
    expect(rowSlots).toContain("slots()[1]");
    expect(rowSlots).toContain("slots()[2]");
    expect(rowSlots.indexOf("slots()[0]")).toBeLessThan(rowSlots.indexOf("slots()[1]"));
    expect(rowSlots.indexOf("slots()[1]")).toBeLessThan(rowSlots.indexOf("slots()[2]"));
    expect(rowSlots).toContain("onOpenDetails");
    expect(bandRowActionBody()).toContain('data-action="details"');
    expect(bandRowActionBody()).toMatch(/>Details</);
  });

  it("renders an empty middle cell instead of omitting the slot", () => {
    const rowAction = bandRowActionBody();
    expect(rowAction).toContain('kind === "empty"');
    expect(rowAction).toContain("activity-row__slot-empty");
    expect(rowAction).toContain('aria-hidden="true"');
  });

  it("does not wrap every slot in Show-when-action, which drops empty and Details", () => {
    const rowAction = bandRowActionBody();
    expect(rowAction).not.toMatch(/<Show when=\{action\(\)\}>/);
  });

  it("lays the three slots on a three-column grid that keeps an empty column occupying space", () => {
    expect(styles).toMatch(
      /\.activity-row__controls\s*\{[^}]*display:\s*grid;[^}]*grid-template-columns:\s*repeat\(3,/s,
    );
    expect(styles).toMatch(/\.activity-row__slot-empty\s*\{/);
    expect(styles).not.toMatch(/\.activity-row__slot-empty[^{]*\{[^}]*display:\s*none/);
    expect(styles).not.toMatch(/\.activity-row__controls\s*\{[^}]*display:\s*none/);
  });
});

describe("activity band — identity-safe activation is a real gesture", () => {
  it("calls setPointerCapture on pointer-down so a regroup cannot retarget the same pointer onto a different row", () => {
    const rowAction = bandRowActionBody();
    expect(rowAction).toContain("setPointerCapture");
  });

  it("stores the live job occupying the slot at pointer-down and Enter/Space keydown", () => {
    const rowAction = bandRowActionBody();
    expect(rowAction).toMatch(/onPointerDown[\s\S]*captured\s*=\s*props\.getCurrentJobId\(\)/);
    expect(rowAction).toMatch(/onKeyDown[\s\S]*(Enter|Space)[\s\S]*captured\s*=\s*props\.getCurrentJobId\(\)/);
  });

  it("dispatches the captured id into onJobAction, never the render-time props.jobId", () => {
    const rowAction = bandRowActionBody();
    expect(rowAction).toMatch(/onJobAction\(\s*captured/);
    expect(rowAction).not.toMatch(/onJobAction\(\s*props\.jobId/);
  });

  it("keys two-mode rows by index so the same row element can hold a different job after regroup", () => {
    const twoRows = component.slice(component.indexOf("function TwoRows"), component.indexOf("function ManyRow"));
    expect(twoRows).toContain("<Index");
    expect(twoRows).not.toMatch(/<For each=\{props\.jobIds\}/);
  });
});

/**
 * Task 4.1 fix round 2 — two-mode bytes, blocked speed/ETA (bandText.test.ts),
 * and a 1024×768 wrap that hides speed/ETA before Details.
 */
describe("activity band — two-mode rows show byte counts", () => {
  it("CompactRow renders presentation.bytesText the same way SingleRow does", () => {
    const compactRowBody = component.slice(
      component.indexOf("function CompactRow"),
      component.indexOf("function TwoRows"),
    );
    expect(compactRowBody).toContain("activity-row__bytes");
    expect(compactRowBody).toContain("bytesText");
  });
});

describe("activity band — narrow two-operation view remains actionable", () => {
  it("lets the compact row wrap so the track can sit under the label", () => {
    expect(styles).toMatch(/\.activity-row__compact-row\s*\{[^}]*flex-wrap:\s*wrap;/s);
  });

  it("at 64rem hides two-mode speed/ETA and bytes before truncating the title or dropping Details", () => {
    const marker = "@media (max-width: 64rem)";
    const start = styles.indexOf(marker);
    expect(start).toBeGreaterThan(-1);
    const block = styles.slice(start, start + 1200);
    expect(block).toMatch(/\.activity-row--two[\s\S]*\.activity-row__speed-eta[\s\S]*display:\s*none/);
    expect(block).toMatch(/\.activity-row--two[\s\S]*\.activity-row__bytes[\s\S]*display:\s*none/);
    expect(block).not.toMatch(/\.activity-row__controls\s*\{[^}]*display:\s*none/);
    expect(block).not.toMatch(/\.activity-row__control\s*\{[^}]*display:\s*none/);
    expect(block).not.toMatch(/\[data-action="details"\][^{]*\{[^}]*display:\s*none/);
  });
});

describe("activity band — Details addresses the job", () => {
  it("main.tsx passes the job id through onOpenDetails instead of dropping it", () => {
    expect(shell).toMatch(/onOpenDetails=\{\(jobId\)\s*=>/);
    expect(shell).toMatch(/queue\.openDetails\(jobId\)/);
    expect(shell).not.toMatch(/onOpenDetails=\{\(\)\s*=>/);
  });
});

describe("activity band — progress is a named widget", () => {
  it("the track is a progressbar with min/max, valuetext, and an operation name — not aria-hidden", () => {
    const trackFn = component.slice(component.indexOf("function Track"), component.indexOf("function RowSlots"));
    expect(trackFn).toContain('role="progressbar"');
    expect(trackFn).toContain("aria-valuemin={0}");
    expect(trackFn).toContain("aria-valuemax={100}");
    expect(trackFn).toContain("aria-valuenow");
    expect(trackFn).toContain("aria-valuetext");
    expect(trackFn).toContain("aria-label");
    expect(trackFn).not.toContain('aria-hidden="true"');
    expect(trackFn).toContain("Not started");
    expect(trackFn).toContain("Indeterminate");
  });

  it("labels the single-mode track Overall", () => {
    const singleRow = component.slice(component.indexOf("function SingleRow"), component.indexOf("function CompactRow"));
    expect(singleRow).toContain("OVERALL_TRACK_LABEL");
    expect(singleRow).toMatch(/<Track[\s\S]*label=\{OVERALL_TRACK_LABEL\}/);
  });
});
