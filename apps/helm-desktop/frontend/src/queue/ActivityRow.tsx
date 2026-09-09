/**
 * The closed activity band — OPERATIONS.md "Closed activity band".
 *
 * Mode (idle/single/two/many) and which job(s) it addresses come from
 * `Query::QueueSummary` (`bandSelectionFromSummary`), not from re-deriving a
 * target out of a full job list: the engine computes `active_total`/
 * `featured` with the identical priority `bandMode.ts` pins for tests, and
 * this component reads that summary as the one live authority — see
 * `bandSelection.ts`'s doc comment for why that is the deliberate choice
 * (the alternative, calling `bandMode` over a fetched job list here too,
 * would be a second live copy of the same rule).
 *
 * Every job's row lays out through the fixed three-slot contract
 * (`actionSlots.ts`: Details, then Pause/Resume/Review/empty, then
 * Cancel/empty) so "missing Pause" never shifts Cancel. Every slot's
 * activation is guarded by `resolveActivation` against the row regrouping
 * between pointer-down and pointer-up (queue-ui spec: "a pointer gesture
 * spanning a moved row MUST NOT activate a different job").
 *
 * Queue (always present, labelled "History" when idle) opens the drawer.
 * Each row's own title/Details opens that job's transfer-details dialog —
 * a separate button on purpose (queue-ui/OPERATIONS.md: "no nested clickable
 * controls and no ambiguous whole-row action"). Today's giant
 * `.activity-row__progress` toggle button is retired; `.activity-row__progress`
 * is now a plain, non-interactive container. The caller (`main.tsx`) points
 * `onOpenDetails` at `queue.openDetails`, not at the drawer.
 *
 * Truthful per-row text/track/current-file/speed-ETA comes from
 * `bandText.ts`'s pure helpers, fed `Query::TransferDetail`'s `Observation`
 * for single mode's job and — task 4.1 fix brief, gap 1 — both of a two-mode
 * band's jobs, the one further case OPERATIONS.md's Running state ("current
 * filename and measured rate when available") actually asks for it.
 * `transferDetailIds` (`bandSelection.ts`) is the one bounded, tested source
 * of which ids that is — at most two, never one per queued job. Many rows
 * still render from the already-resident `Query::Jobs` `JobInfo` alone
 * (`bandText` degrades correctly with `observation` absent), so no new
 * per-row network round trip is added there.
 *
 * "Queued · Up next" (task 4.1 fix brief, gap 2) comes from `upNext.ts`'s
 * `upNextJobId`, applied uniformly in single, two and many mode — the first
 * plain-Queued job in the Active window's already-resident ordering, which a
 * source read of `Engine::start_next`/`start_ready` confirms really is the
 * next job the engine will start, not a guess (see `upNext.ts`'s doc
 * comment). Where that ordering does not make a row's own job the first
 * queued one, the row falls back to plain "Queued", per OPERATIONS.md.
 */
import { Index, Show, createEffect } from "solid-js";

import type { JobInfo, Observation, QueueSummary, UndoInfo } from "../generated/api";
import { PHOSPHOR_VIEWBOX, phosphorPaths } from "../icons/phosphor";
import { actionSlots, type ActionSlot } from "./actionSlots";
import { resolveActivation } from "./activation";
import { canActivateUndo, undoPresentation } from "./activityRow";
import { isAttentionState } from "./attentionState";
import { bandSelectionFromSummary, transferDetailIds, type BandSelection } from "./bandSelection";
import {
  OVERALL_TRACK_LABEL,
  rowPresentation,
  stateCountsSummary,
  type RowTrack,
} from "./bandText";
import type { JobAction } from "./controls";
import type { PendingAction } from "./store";
import { upNextJobId } from "./upNext";

export interface ActivityRowProps {
  queueSummary: QueueSummary | undefined;
  /** Already-resident `Query::Jobs` — a cheap local lookup, never a new page. */
  jobs: JobInfo[];
  /** `Query::TransferDetail` for one job, when the band has fetched it. */
  observation: (jobId: number) => Observation | undefined;
  /** Ask the caller to fetch `Query::TransferDetail` for this job id. */
  onNeedTransferDetail: (jobId: number) => void;
  pendingActions: Record<number, PendingAction>;
  panelOpen: boolean;
  undo: UndoInfo | undefined;
  onTogglePanel: () => void;
  onUndo: () => void;
  /** Run a control against the addressed job — the job panel's dispatch route. */
  onJobAction: (jobId: number, action: JobAction) => void;
  /** Open the addressed job's detail surface (today: focuses the drawer on it). */
  onOpenDetails: (jobId: number) => void;
}

function findJob(jobs: JobInfo[], id: number | undefined): JobInfo | undefined {
  if (id === undefined) return undefined;
  return jobs.find((job) => job.id === id);
}

function queueToggleLabel(selection: BandSelection, summary: QueueSummary | undefined): string {
  if (selection.kind === "idle") return "History";
  return `Queue ${summary?.active_total ?? 0}`;
}

function slotAction(slot: ActionSlot): JobAction | undefined {
  switch (slot.kind) {
    case "pause":
      return "pause";
    case "resume":
      return "resume";
    case "resumeRecovered":
      return "resumeRecovered";
    case "review":
      return "reopenConflict";
    case "cancel":
      return "cancel";
    case "details":
    case "empty":
      return undefined;
  }
}

function slotLabel(slot: ActionSlot): string {
  switch (slot.kind) {
    case "pause":
      return "Pause";
    case "resume":
    case "resumeRecovered":
      return "Resume";
    case "review":
      return "Review";
    case "cancel":
      return "Cancel";
    case "details":
      return "Details";
    case "empty":
      return "";
  }
}

function slotGlyph(slot: ActionSlot): string {
  switch (slot.kind) {
    case "pause":
      return phosphorPaths.pause;
    case "resume":
    case "resumeRecovered":
      return phosphorPaths.caretRight;
    case "review":
      return phosphorPaths.warning;
    case "cancel":
      return phosphorPaths.close;
    case "details":
    case "empty":
      return phosphorPaths.info;
  }
}

/**
 * One action-cluster cell. Empty occupies the column. Details and command
 * buttons capture the live job id at pointer-down / Enter-Space, then
 * `resolveActivation` (commands) or an id match (Details) decides whether
 * the captured id is still the one under this row.
 */
function RowActionButton(props: {
  jobId: number;
  slot: ActionSlot;
  getCurrentJobId: () => number | undefined;
  pending?: PendingAction;
  onJobAction: (jobId: number, action: JobAction) => void;
  onOpenDetails: (jobId: number) => void;
}) {
  let captured: number | undefined;
  const action = () => slotAction(props.slot);
  const isPending = () => props.pending?.action === action() && !props.pending?.error;

  function onPointerDown(event: { currentTarget: { setPointerCapture: (id: number) => void }; pointerId: number }): void {
    captured = props.getCurrentJobId();
    event.currentTarget.setPointerCapture(event.pointerId);
  }

  function onKeyDown(event: { key: string }): void {
    if (event.key === "Enter" || event.key === " ") {
      captured = props.getCurrentJobId();
    }
  }

  if (props.slot.kind === "empty") {
    return <span class="activity-row__slot-empty" aria-hidden="true" />;
  }

  if (props.slot.kind === "details") {
    return (
      <button
        type="button"
        class="activity-row__control"
        data-action="details"
        data-job-id={props.jobId}
        aria-label={`Details job ${props.jobId}`}
        onPointerDown={onPointerDown}
        onKeyDown={onKeyDown}
        onClick={() => {
          const current = props.getCurrentJobId();
          if (captured === undefined || captured !== current) return;
          props.onOpenDetails(captured);
        }}
      >
        <span>Details</span>
      </button>
    );
  }

  return (
    <button
      type="button"
      class="activity-row__control"
      classList={{
        "activity-row__control--danger": action() === "cancel",
        "activity-row__control--pending": isPending(),
      }}
      data-action={action()}
      data-job-id={props.jobId}
      aria-label={`${slotLabel(props.slot)} job ${props.jobId}`}
      aria-busy={isPending()}
      onPointerDown={onPointerDown}
      onKeyDown={onKeyDown}
      onClick={() => {
        const resolvedAction = action();
        if (!resolvedAction || captured === undefined) return;
        const command = resolveActivation(captured, props.getCurrentJobId(), resolvedAction);
        if (command) props.onJobAction(captured, resolvedAction);
      }}
    >
      <svg viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true">
        <path d={slotGlyph(props.slot)} />
      </svg>
      <span>{slotLabel(props.slot)}</span>
    </button>
  );
}

function DetailsButton(props: {
  jobId: number;
  label: string;
  onOpenDetails: (jobId: number) => void;
}) {
  return (
    <button
      type="button"
      class="activity-row__control activity-row__title"
      data-action="details"
      data-job-id={props.jobId}
      aria-label={`Details for ${props.label}`}
      onClick={() => props.onOpenDetails(props.jobId)}
    >
      {props.label}
    </button>
  );
}

function Track(props: { track: RowTrack; attention?: boolean; label: string }) {
  const percent = () => (props.track.kind === "known" ? props.track.percent : 0);
  const valueText = () => {
    if (props.track.kind === "not-started") return "Not started";
    if (props.track.kind === "indeterminate") return "Indeterminate";
    return `${percent()}%`;
  };
  return (
    <span
      class="activity-row__track"
      classList={{
        "activity-row__track--not-started": props.track.kind === "not-started",
        "activity-row__track--attention": !!props.attention,
      }}
      role="progressbar"
      aria-label={props.label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={props.track.kind === "known" ? percent() : undefined}
      aria-valuetext={valueText()}
    >
      <Show when={props.track.kind === "indeterminate"}>
        <span class="activity-row__bar activity-row__bar--indeterminate" />
      </Show>
      <Show when={props.track.kind === "known"}>
        <span class="activity-row__bar" style={{ width: `${percent()}%` }}>
          <span class="activity-row__percent">{percent()}%</span>
        </span>
      </Show>
    </span>
  );
}

/** All three slots in order: Details, Pause/Resume/Review/empty, Cancel/empty. */
function RowSlots(props: {
  job: JobInfo;
  getCurrentJobId: () => number | undefined;
  pending?: PendingAction;
  onJobAction: (jobId: number, action: JobAction) => void;
  onOpenDetails: (jobId: number) => void;
}) {
  const slots = () => actionSlots(props.job);
  return (
    <div class="activity-row__controls">
      <RowActionButton
        jobId={props.job.id}
        slot={slots()[0]}
        getCurrentJobId={props.getCurrentJobId}
        pending={props.pending}
        onJobAction={props.onJobAction}
        onOpenDetails={props.onOpenDetails}
      />
      <RowActionButton
        jobId={props.job.id}
        slot={slots()[1]}
        getCurrentJobId={props.getCurrentJobId}
        pending={props.pending}
        onJobAction={props.onJobAction}
        onOpenDetails={props.onOpenDetails}
      />
      <RowActionButton
        jobId={props.job.id}
        slot={slots()[2]}
        getCurrentJobId={props.getCurrentJobId}
        pending={props.pending}
        onJobAction={props.onJobAction}
        onOpenDetails={props.onOpenDetails}
      />
    </div>
  );
}

function IdleRow(props: { selection: BandSelection; jobs: JobInfo[] }) {
  const issueJob = () => {
    const sel = props.selection;
    return sel.kind === "idle" ? findJob(props.jobs, sel.issueJobId) : undefined;
  };
  return (
    <span class="activity-row__summary">
      No active operations
      <Show when={issueJob()}>
        {(job) => (
          <span class="activity-row__state activity-row__issue">
            {" · "}
            {rowPresentation(job(), undefined).headline}
          </span>
        )}
      </Show>
    </span>
  );
}

function SingleRow(props: {
  jobId: number;
  jobs: JobInfo[];
  observation: (jobId: number) => Observation | undefined;
  pendingActions: Record<number, PendingAction>;
  onJobAction: (jobId: number, action: JobAction) => void;
  onOpenDetails: (jobId: number) => void;
}) {
  const job = () => findJob(props.jobs, props.jobId);
  const upNext = () => upNextJobId(props.jobs) === props.jobId;
  const presentation = () => {
    const j = job();
    return j ? rowPresentation(j, props.observation(props.jobId), { upNext: upNext() }) : undefined;
  };
  const pending = () => props.pendingActions[props.jobId];

  return (
    <Show when={job()}>
      {(currentJob) => (
        <div class="activity-row__single">
          <div class="activity-row__single-line">
            <DetailsButton
              jobId={currentJob().id}
              label={`${currentJob().verb} job ${currentJob().id}`}
              onOpenDetails={props.onOpenDetails}
            />
            <span
              class="activity-row__state"
              classList={{ "activity-row__state--attention": isAttentionState(currentJob()) }}
            >
              {presentation()?.headline}
            </span>
            <RowSlots
              job={currentJob()}
              getCurrentJobId={() => props.jobId}
              pending={pending()}
              onJobAction={props.onJobAction}
              onOpenDetails={props.onOpenDetails}
            />
          </div>
          <div class="activity-row__single-line activity-row__single-line--detail">
            <span class="activity-row__current-file">{presentation()?.currentFile ?? ""}</span>
            <span class="activity-row__track-label">{OVERALL_TRACK_LABEL}</span>
            <Track
              track={presentation()?.track ?? { kind: "indeterminate" }}
              attention={isAttentionState(currentJob())}
              label={OVERALL_TRACK_LABEL}
            />
            <Show when={presentation()?.bytesText}>
              {(text) => <span class="activity-row__bytes">{text()}</span>}
            </Show>
            <Show when={presentation()?.speedEta}>
              {(text) => <span class="activity-row__speed-eta">{text()}</span>}
            </Show>
          </div>
          <Show when={pending()?.error}>
            {(error) => <div class="activity-row__error">{error()}</div>}
          </Show>
        </div>
      )}
    </Show>
  );
}

function CompactRow(props: {
  jobId: number;
  jobs: JobInfo[];
  upNext?: boolean;
  /** `Query::TransferDetail` for this job, when the band has fetched it (two mode only — see `transferDetailIds`). */
  observation?: (jobId: number) => Observation | undefined;
  getCurrentJobId: () => number | undefined;
  pendingActions: Record<number, PendingAction>;
  onJobAction: (jobId: number, action: JobAction) => void;
  onOpenDetails: (jobId: number) => void;
}) {
  const job = () => findJob(props.jobs, props.jobId);
  const presentation = () => {
    const j = job();
    return j
      ? rowPresentation(j, props.observation?.(props.jobId), { upNext: props.upNext })
      : undefined;
  };
  const pending = () => props.pendingActions[props.jobId];

  return (
    <Show when={job()}>
      {(currentJob) => (
        <div class="activity-row__compact-row">
          <DetailsButton
            jobId={currentJob().id}
            label={`${currentJob().verb} job ${currentJob().id}`}
            onOpenDetails={props.onOpenDetails}
          />
          <span
            class="activity-row__state"
            classList={{ "activity-row__state--attention": isAttentionState(currentJob()) }}
          >
            {presentation()?.headline}
          </span>
          <Track
            track={presentation()?.track ?? { kind: "indeterminate" }}
            attention={isAttentionState(currentJob())}
            label={`${currentJob().verb} job ${currentJob().id}`}
          />
          <Show when={presentation()?.bytesText}>
            {(text) => <span class="activity-row__bytes">{text()}</span>}
          </Show>
          <Show when={presentation()?.speedEta}>
            {(text) => <span class="activity-row__speed-eta">{text()}</span>}
          </Show>
          <RowSlots
            job={currentJob()}
            getCurrentJobId={props.getCurrentJobId}
            pending={pending()}
            onJobAction={props.onJobAction}
            onOpenDetails={props.onOpenDetails}
          />
          <Show when={pending()?.error}>
            {(error) => <span class="activity-row__error">{error()}</span>}
          </Show>
        </div>
      )}
    </Show>
  );
}

function TwoRows(props: {
  jobIds: [number, number];
  jobs: JobInfo[];
  observation: (jobId: number) => Observation | undefined;
  counts: QueueSummary["counts"] | undefined;
  pendingActions: Record<number, PendingAction>;
  onJobAction: (jobId: number, action: JobAction) => void;
  onOpenDetails: (jobId: number) => void;
}) {
  const upNextId = () => upNextJobId(props.jobs);
  return (
    <div class="activity-row__two">
      <div class="activity-row__two-header">{props.counts ? stateCountsSummary(props.counts) : ""}</div>
      <Index each={props.jobIds}>
        {(jobId, index) => (
          <CompactRow
            jobId={jobId()}
            jobs={props.jobs}
            upNext={upNextId() === jobId()}
            observation={props.observation}
            getCurrentJobId={() => props.jobIds[index]}
            pendingActions={props.pendingActions}
            onJobAction={props.onJobAction}
            onOpenDetails={props.onOpenDetails}
          />
        )}
      </Index>
    </div>
  );
}

function ManyRow(props: {
  featuredJobId: number;
  jobs: JobInfo[];
  counts: QueueSummary["counts"] | undefined;
  pendingActions: Record<number, PendingAction>;
  onJobAction: (jobId: number, action: JobAction) => void;
  onOpenDetails: (jobId: number) => void;
}) {
  const upNext = () => upNextJobId(props.jobs) === props.featuredJobId;
  return (
    <div class="activity-row__many">
      <CompactRow
        jobId={props.featuredJobId}
        jobs={props.jobs}
        upNext={upNext()}
        getCurrentJobId={() => props.featuredJobId}
        pendingActions={props.pendingActions}
        onJobAction={props.onJobAction}
        onOpenDetails={props.onOpenDetails}
      />
      <div class="activity-row__many-counts">{props.counts ? stateCountsSummary(props.counts) : ""}</div>
    </div>
  );
}

export function ActivityRow(props: ActivityRowProps) {
  const selection = (): BandSelection =>
    props.queueSummary ? bandSelectionFromSummary(props.queueSummary) : { kind: "idle" };

  // Fetch Observation for single mode's one job and both of a two-mode
  // band's jobs — `transferDetailIds` bounds this at two, never one per
  // queued job (task 4.1 fix brief, gap 1).
  createEffect(() => {
    for (const jobId of transferDetailIds(selection())) props.onNeedTransferDetail(jobId);
  });

  const undo = () => undoPresentation(props.undo);

  return (
    <div
      class="activity-row"
      classList={{
        "activity-row--idle": selection().kind === "idle",
        "activity-row--single": selection().kind === "single",
        "activity-row--two": selection().kind === "two",
        "activity-row--many": selection().kind === "many",
      }}
      data-testid="global-activity-row"
      data-activity={selection().kind}
    >
      <div
        class="activity-row__progress"
        classList={{ "activity-row__progress--idle": selection().kind === "idle" }}
      >
        <Show when={selection().kind === "idle"}>
          <IdleRow selection={selection()} jobs={props.jobs} />
        </Show>

        <Show when={selection().kind === "single"}>
          <SingleRow
            jobId={(selection() as { kind: "single"; jobId: number }).jobId}
            jobs={props.jobs}
            observation={props.observation}
            pendingActions={props.pendingActions}
            onJobAction={props.onJobAction}
            onOpenDetails={props.onOpenDetails}
          />
        </Show>

        <Show when={selection().kind === "two"}>
          <TwoRows
            jobIds={(selection() as { kind: "two"; jobIds: [number, number] }).jobIds}
            jobs={props.jobs}
            observation={props.observation}
            counts={props.queueSummary?.counts}
            pendingActions={props.pendingActions}
            onJobAction={props.onJobAction}
            onOpenDetails={props.onOpenDetails}
          />
        </Show>

        <Show when={selection().kind === "many"}>
          <ManyRow
            featuredJobId={(selection() as { kind: "many"; featuredJobId: number }).featuredJobId}
            jobs={props.jobs}
            counts={props.queueSummary?.counts}
            pendingActions={props.pendingActions}
            onJobAction={props.onJobAction}
            onOpenDetails={props.onOpenDetails}
          />
        </Show>
      </div>

      <button
        type="button"
        class="activity-row__queue-toggle"
        classList={{ "activity-row__queue-toggle--open": props.panelOpen }}
        aria-expanded={props.panelOpen}
        aria-controls="job-panel"
        onClick={() => props.onTogglePanel()}
      >
        <span>{queueToggleLabel(selection(), props.queueSummary)}</span>
        <svg viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true">
          <path d={phosphorPaths.caretDown} />
        </svg>
      </button>

      <span class="activity-row__undo-control">
        <button
          type="button"
          class="activity-row__undo-button"
          classList={{ "activity-row__undo-button--ready": undo().enabled }}
          data-testid="global-undo"
          aria-disabled={!undo().enabled}
          aria-label={undo().explanation}
          aria-describedby="global-undo-explanation"
          title={undo().explanation}
          onClick={() => {
            if (canActivateUndo(props.undo)) props.onUndo();
          }}
        >
          <svg viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true">
            <path d={phosphorPaths.arrowCounterClockwise} />
          </svg>
        </button>
        <span id="global-undo-explanation" class="activity-row__undo-tooltip" role="tooltip">
          {undo().explanation}
        </span>
      </span>
    </div>
  );
}
