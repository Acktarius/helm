import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const source = readFileSync(new URL("./FilePanel.tsx", import.meta.url), "utf8");

describe("FilePanel retry control wiring", () => {
  it("keeps the typed failure alert intact — Retry is additional, not a replacement", () => {
    expect(source).toContain('class="panel__error"');
    expect(source).toContain('role="alert"');
    expect(source).toContain('data-testid={`pane-${props.side}-listing-error`}');
  });

  it("renders Retry when the state is 'failed' or 'cancelled', reusing the exact refresh path the Refresh button uses", () => {
    const retryShow = source.indexOf('when={state().kind === "failed" || state().kind === "cancelled"}');
    expect(retryShow).toBeGreaterThanOrEqual(0);
    const retryButton = source.indexOf("paneRetryTestId(props.side)", retryShow);
    expect(retryButton).toBeGreaterThan(retryShow);
    // Two call sites total once Retry lands: the existing Refresh button and
    // the new Retry control, both calling the one re-open-the-tab path — a
    // bare dispatch or a second, different path would not match this shape.
    const refreshCalls = source.match(/onClick=\{\(\) => void refreshCurrentPane\(\)\}/g) ?? [];
    expect(refreshCalls).toHaveLength(2);
  });

  it("does not gate Retry on 'slow' or 'stalled' — only a listing that has actually stopped offers it", () => {
    const retryShow = source.indexOf('when={state().kind === "failed" || state().kind === "cancelled"}');
    expect(retryShow).toBeGreaterThanOrEqual(0);
    const gateExpr = source.slice(retryShow, source.indexOf("}", retryShow) + 1);
    expect(gateExpr).not.toContain("slow");
    expect(gateExpr).not.toContain("stalled");
  });
});
