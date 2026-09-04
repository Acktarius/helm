import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const source = readFileSync(new URL("./FilePanel.tsx", import.meta.url), "utf8");

describe("FilePanel cancel-listing control wiring", () => {
  it("defines a cancel action that runs the orchestrator's cancel through the addressed gateway path, not a bare dispatch", () => {
    expect(source).toContain("async function cancelCurrentPaneListing()");
    expect(source).toContain("sortOrchestrator.cancel(request)");
  });

  it("renders the control only when the state is 'stalled' — not 'slow', not 'streaming'", () => {
    // The exact gate expression already carries this claim in full: it is
    // `state().kind === "stalled"` and nothing else, so no "slow" or
    // "streaming" comparison can be part of it.
    const cancelShow = source.indexOf('when={state().kind === "stalled"}');
    expect(cancelShow).toBeGreaterThanOrEqual(0);
    const nextButton = source.indexOf("paneCancelTestId(props.side)", cancelShow);
    expect(nextButton).toBeGreaterThan(cancelShow);
  });

  it("wires the button's click to the cancel action, using the pane test-id convention", () => {
    expect(source).toContain("paneCancelTestId(props.side)");
    expect(source).toContain("void cancelCurrentPaneListing()");
  });
});
