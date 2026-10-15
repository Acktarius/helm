/** @vitest-environment jsdom */
import { afterEach, expect, it, vi } from "vitest";
import { createComponent } from "solid-js";
import { render } from "solid-js/web";
import type { Command, FailureDecision, JobInfo, QueueSummary } from "../generated/api";
import { QueueConflictCard } from "./QueueConflictCard";
import { TransferDetails } from "./TransferDetails.tsx";
import { JobPanel } from "./JobPanel";
import { ActivityRow } from "./ActivityRow.tsx";
import { createQueueStore } from "./store";

const reason = "Source removal failed after the copy landed";
function failure(retry = false): JobInfo {
  return {
    id: 19, generation: 83, state: "AwaitingDecision", verb: "move", failure_count: 0, skipped: 0, awaiting_resume: false,
    progress: { items_done: 1, items_total: 2, bytes_done: 5, bytes_total: 10 }, parked_on: null,
    parked_failure: { source: "/src/report", target: "/out/report", reason, origin: "Item" }, pending_failure_count: 1,
    decisions: { Failure: { retry: retry ? "Available" : { Unavailable: { reason: "The copy has already landed; retry could apply it twice" } }, skip: "Available", skip_all: "Available", abort: "Available" } },
  };
}
const summary: QueueSummary = { active_total: 1, history_total: 0, unreviewed_issue_total: 0, featured: [failure().id], order_generation: 1,
  counts: { queued: 0, running: 0, paused: 0, awaiting_decision: 1, completed: 0, completed_with_errors: 0, failed: 0, cancelled: 0 } };
const disposers: (() => void)[] = [];
afterEach(() => { disposers.splice(0).forEach((dispose) => dispose()); document.body.innerHTML = ""; });
function mount(component: () => ReturnType<typeof QueueConflictCard>) {
  const host = document.createElement("div"); document.body.append(host); disposers.push(render(component, host)); return host;
}
it.each(["card", "details"] as const)("6.3 %s shows the actual failure and available decisions only", async (surface) => {
  const job = failure(); const sent: Command[] = [];
  const queue = createQueueStore({ query: async () => ({ Jobs: [job] }), dispatch: async (c) => { sent.push(c); return null; } });
  await queue.refreshJobs();
  HTMLDialogElement.prototype.showModal = function () { this.setAttribute("open", ""); };
  const host = mount(() => surface === "card" ? createComponent(QueueConflictCard, { job, queue })
    : createComponent(TransferDetails, { job, observation: undefined, onClose: () => {}, onAction: () => {},
      onLoadFileOutcomes: () => {}, onNeedJobErrors: () => {}, onAcknowledgeIssues: () => {},
      onResolveFailure: (decision: FailureDecision, observed: JobInfo) => queue.resolveFailure(observed.id, decision, observed.generation) }));
  expect(host.textContent).toContain(reason);
  expect(host.textContent).toContain("/src/report"); expect(host.textContent).toContain("/out/report");
  expect(host.textContent).toContain("retry could apply it twice");
  expect(host.querySelector('[data-decision="Retry"]')).toBeNull();
  expect(host.querySelectorAll('[data-decision]')).toHaveLength(3);
  host.querySelector<HTMLButtonElement>('[data-decision="SkipAll"]')!.click();
  await vi.waitFor(() => expect(sent).toEqual([{ ResolveFailure: { job: job.id, decision: "SkipAll", expected_generation: job.generation } }]));
});
it("6.3 a recoverable failure offers Retry and retains an addressed refusal", async () => {
  const job = failure(true); const sent: Command[] = [];
  const queue = createQueueStore({ query: async () => ({ Jobs: [job] }), dispatch: async (c) => { sent.push(c); throw new Error("Stale failure observation"); } });
  await queue.refreshJobs();
  const host = mount(() => createComponent(QueueConflictCard, { job, queue }));
  host.querySelector<HTMLButtonElement>('[data-decision="Retry"]')?.click();
  await vi.waitFor(() => expect(host.querySelector('[role="alert"]')?.textContent).toContain("Stale failure observation"));
  expect(sent).toEqual([{ ResolveFailure: { job: job.id, decision: "Retry", expected_generation: job.generation } }]);
  expect(queue.focusedConflictId()).toBe(job.id);
});
it("6.3 the existing band and drawer count and reopen a parked failure", async () => {
  const job = failure();
  const queue = createQueueStore({ query: async () => ({ Jobs: [job] }) }); await queue.refreshJobs(); queue.dismissConflict();
  const noop = () => undefined;
  const band = mount(() => createComponent(ActivityRow, { queueSummary: summary, jobs: [job], observation: noop,
    onNeedTransferDetail: noop, pendingActions: {}, panelOpen: false, undo: undefined, onTogglePanel: noop, onUndo: noop,
    onJobAction: (_id, action) => { void queue.runJobAction(job, action); }, onOpenDetails: noop }));
  expect(band.querySelector('[class*="--attention"]')).not.toBeNull();
  expect(band.textContent).toContain(reason);
  const bandReview = band.querySelector<HTMLButtonElement>('[data-action="reopenConflict"]')!;
  bandReview.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })); bandReview.click();
  await vi.waitFor(() => expect(queue.focusedConflictId()).toBe(job.id)); queue.dismissConflict();
  const drawer = mount(() => createComponent(JobPanel, { open: true, jobs: [job], queueSummary: summary,
    activeWindow: { jobs: [job], total: 1 }, historyWindow: undefined, remainingParked: 1, errorsFor: noop, observation: noop,
    onNeedTransferDetail: noop, pendingActions: {}, onAction: (observed, action) => { void queue.runJobAction(observed, action); },
    onLoadWindow: noop, onOpenDetails: noop, onClose: noop, undo: undefined, onUndo: noop }));
  expect(drawer.textContent).toContain("1 needs attention");
  expect(drawer.querySelector('[class*="--attention"]')).not.toBeNull();
  const review = drawer.querySelector<HTMLButtonElement>('[data-action="reopenConflict"]')!;
  review.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })); review.click();
  await vi.waitFor(() => expect(queue.focusedConflictId()).toBe(job.id));
});
