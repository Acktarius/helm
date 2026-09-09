/**
 * Job-addressed transfer details dialog — OPERATIONS.md "Transfer details
 * dialog". Native `<dialog>` via the shared shell overlay, not a second
 * system. Close/Escape leave the job running.
 *
 * Runtime caller: `main.tsx` mounts this while `queue.detailsJobId` is set.
 * Details from `ActivityRow` and `JobPanel` call `queue.openDetails`.
 */
import { For, Show, createEffect, createSignal, onMount } from "solid-js";

import type { FileOutcomeWindow, JobErrorWindow, JobInfo, Observation } from "../generated/api";
import { PHOSPHOR_VIEWBOX, phosphorPaths } from "../icons/phosphor";
import { closeShellDialog } from "../overlays/dialog";
import { Glyph } from "../overlays/Glyph";
import { controlsFor, type JobAction } from "./controls";
import type { PendingAction } from "./store";
import {
  FILE_OUTCOME_PAGE_SIZE,
  fileOutcomeName,
  fileOutcomeState,
  fileOutcomeTransferred,
  filesTabLabel,
  hasMoreFileOutcomes,
  issuesTabLabel,
  retainedRangeText,
} from "./fileOutcomes";
import {
  OVERALL_PROGRESS_LABEL,
  copyDisplayedPath,
  detailsPresentation,
  type DetailsTrack,
} from "./transferDetails";

export interface TransferDetailsProps {
  job: JobInfo;
  observation: Observation | undefined;
  pending?: PendingAction;
  fileOutcomes?: FileOutcomeWindow;
  jobErrors?: JobErrorWindow;
  onClose: () => void;
  onAction: (job: JobInfo, action: JobAction) => void;
  onLoadFileOutcomes: (jobId: number, offset: number, len: number) => void;
  onNeedJobErrors: (jobId: number) => void;
  onAcknowledgeIssues: (jobId: number, version: number) => void;
}

function trackPercent(track: DetailsTrack): number {
  return track.kind === "known" ? (track.percent ?? 0) : 0;
}

function trackValueText(track: DetailsTrack): string {
  if (track.kind === "indeterminate") return "Indeterminate";
  if (track.kind === "omitted") return "Unavailable";
  return `${trackPercent(track)}%`;
}

function RouteRow(props: { label: string; path: string }) {
  return (
    <div class="transfer-details__route-row">
      <span class="transfer-details__route-label">{props.label}</span>
      <span class="transfer-details__route-path" title={props.path} aria-label={props.path}>
        {props.path}
      </span>
      <button
        type="button"
        class="transfer-details__copy"
        aria-label={`Copy path ${props.path}`}
        onClick={() => void copyDisplayedPath(props.path)}
      >
        <Glyph name="copy" class="transfer-details__copy-icon" />
        Copy path
      </button>
    </div>
  );
}

export function TransferDetails(props: TransferDetailsProps) {
  let dialogRef: HTMLDialogElement | undefined;
  const [tab, setTab] = createSignal<"files" | "issues">("files");
  const presented = () => detailsPresentation(props.job, props.observation);
  const actions = () => controlsFor(props.job);
  const middleAction = (): JobAction | undefined =>
    actions().find(
      (action) =>
        action === "pause" ||
        action === "resume" ||
        action === "resumeRecovered" ||
        action === "reopenConflict",
    );
  const currentPath = () => props.observation?.current_item?.path;
  const filesTotal = () =>
    props.fileOutcomes?.total ??
    (props.observation
      ? props.observation.file_outcomes.succeeded +
        props.observation.file_outcomes.skipped +
        props.observation.file_outcomes.failed +
        props.observation.file_outcomes.pending
      : 0);
  const issuesTotal = () => props.jobErrors?.total ?? props.job.failure_count;

  onMount(() => {
    dialogRef?.showModal();
  });

  createEffect(() => {
    if (tab() !== "files") return;
    if (props.fileOutcomes !== undefined) return;
    props.onLoadFileOutcomes(props.job.id, 0, FILE_OUTCOME_PAGE_SIZE);
  });

  createEffect(() => {
    if (tab() !== "issues") return;
    const errors = props.jobErrors;
    if (!errors) {
      props.onNeedJobErrors(props.job.id);
      return;
    }
    props.onAcknowledgeIssues(props.job.id, errors.total);
  });

  function requestClose() {
    closeShellDialog(dialogRef);
  }

  function onDialogClose() {
    props.onClose();
    queueMicrotask(() => {
      if (typeof document === "undefined") return;
      const active = document.activeElement;
      if (active instanceof HTMLElement && active !== document.body && document.body.contains(active)) {
        return;
      }
      document.querySelector<HTMLElement>('[aria-controls="job-panel"]')?.focus();
    });
  }

  return (
    <dialog
      ref={dialogRef}
      class="shell-overlay transfer-details"
      aria-labelledby="transfer-details-title"
      onClose={onDialogClose}
    >
      <header class="transfer-details__header">
        <svg class="transfer-details__file-icon" viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true">
          <path d={phosphorPaths.copy} />
        </svg>
        <div class="transfer-details__heading">
          <h2 id="transfer-details-title" class="transfer-details__title">
            {presented().title}
          </h2>
          <span class="transfer-details__state" aria-live="polite">
            {presented().stateLabel}
          </span>
        </div>
        <button
          type="button"
          class="transfer-details__icon-btn"
          aria-label="Close"
          onClick={() => requestClose()}
        >
          <Glyph name="close" class="transfer-details__icon" />
        </button>
      </header>

      <div class="transfer-details__body">
        <Show when={presented().from || presented().to}>
          <section class="transfer-details__route" aria-label="Route">
            <Show when={presented().from}>
              {(leg) => <RouteRow label="From" path={leg().path} />}
            </Show>
            <Show when={presented().to}>
              {(leg) => <RouteRow label="To" path={leg().path} />}
            </Show>
          </section>
        </Show>

        <section class="transfer-details__block" aria-label={OVERALL_PROGRESS_LABEL}>
          <div class="transfer-details__block-head">
            <h3 class="transfer-details__block-title">{OVERALL_PROGRESS_LABEL}</h3>
            <Show when={presented().overall.kind === "known"}>
              <span class="transfer-details__percent">{presented().overall.percent}%</span>
            </Show>
          </div>
          <span
            class="transfer-details__track"
            classList={{ "transfer-details__track--indeterminate": presented().overall.kind === "indeterminate" }}
            role="progressbar"
            aria-label={OVERALL_PROGRESS_LABEL}
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={presented().overall.kind === "known" ? trackPercent(presented().overall) : undefined}
            aria-valuetext={trackValueText(presented().overall)}
          >
            <Show when={presented().overall.kind === "indeterminate"}>
              <span class="transfer-details__bar transfer-details__bar--indeterminate" />
            </Show>
            <Show when={presented().overall.kind === "known"}>
              <span class="transfer-details__bar" style={{ width: `${trackPercent(presented().overall)}%` }} />
            </Show>
          </span>
          <p class="transfer-details__meta">
            <Show when={presented().overall.bytesText}>{(text) => <>{text()}</>}</Show>
            <Show when={presented().outcomeCounts}>
              {(text) => (
                <>
                  <Show when={presented().overall.bytesText}>
                    <span aria-hidden="true"> • </span>
                  </Show>
                  {text()}
                </>
              )}
            </Show>
          </p>
          <dl class="transfer-details__stats">
            <div>
              <dt>Transfer speed</dt>
              <dd>{presented().speed ?? "Unavailable"}</dd>
            </div>
            <div>
              <dt>Remaining</dt>
              <dd>{presented().remaining ?? "Unavailable"}</dd>
            </div>
            <div>
              <dt>Elapsed</dt>
              <dd>{presented().elapsed ?? "Unavailable"}</dd>
            </div>
          </dl>
        </section>

        <section class="transfer-details__block" aria-label="Current file">
          <div class="transfer-details__block-head">
            <h3 class="transfer-details__block-title">Current file</h3>
            <Show when={presented().currentFile.kind === "known"}>
              <span class="transfer-details__percent">{presented().currentFile.percent}%</span>
            </Show>
          </div>
          <Show when={presented().currentFile.phaseNote}>
            {(note) => <p class="transfer-details__current-name">{note()}</p>}
          </Show>
          <Show when={presented().currentFile.name}>
            {(name) => <p class="transfer-details__current-name">{name()}</p>}
          </Show>
          <span
            class="transfer-details__track"
            classList={{ "transfer-details__track--indeterminate": presented().currentFile.kind === "indeterminate" }}
            role="progressbar"
            aria-label="Current file"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={presented().currentFile.kind === "known" ? trackPercent(presented().currentFile) : undefined}
            aria-valuetext={trackValueText(presented().currentFile)}
          >
            <Show when={presented().currentFile.kind === "indeterminate"}>
              <span class="transfer-details__bar transfer-details__bar--indeterminate" />
            </Show>
            <Show when={presented().currentFile.kind === "known"}>
              <span class="transfer-details__bar" style={{ width: `${trackPercent(presented().currentFile)}%` }} />
            </Show>
          </span>
          <p class="transfer-details__meta">{presented().currentFile.bytesText}</p>
        </section>

        <section class="transfer-details__tabs-block">
          <div class="transfer-details__tabs" role="tablist" aria-label="Files and issues">
            <button
              type="button"
              role="tab"
              class="transfer-details__tab"
              classList={{ "transfer-details__tab--active": tab() === "files" }}
              aria-selected={tab() === "files"}
              aria-label={filesTabLabel(filesTotal())}
              onClick={() => setTab("files")}
            >
              {filesTabLabel(filesTotal())}
            </button>
            <button
              type="button"
              role="tab"
              class="transfer-details__tab"
              classList={{ "transfer-details__tab--active": tab() === "issues" }}
              aria-selected={tab() === "issues"}
              aria-label={issuesTabLabel(issuesTotal())}
              onClick={() => setTab("issues")}
            >
              {issuesTabLabel(issuesTotal())}
            </button>
          </div>

          <Show when={tab() === "files"}>
            <div class="transfer-details__files" role="tabpanel">
              <Show when={presented().currentFile.name || presented().currentFile.phaseNote}>
                <p class="transfer-details__current-summary">
                  {presented().currentFile.phaseNote ?? presented().currentFile.name}
                  <Show when={presented().currentFile.bytesText}>
                    {(text) => <> · {text()}</>}
                  </Show>
                </p>
              </Show>
              <div class="transfer-details__files-list">
                <table class="transfer-details__table">
                  <thead>
                    <tr>
                      <th>File</th>
                      <th>Status</th>
                      <th>Transferred</th>
                    </tr>
                  </thead>
                  <tbody>
                    <For each={props.fileOutcomes?.rows ?? []}>
                      {(row) => (
                        <tr>
                          <td>{fileOutcomeName(row)}</td>
                          <td>
                            {fileOutcomeState(row, { verb: props.job.verb, currentPath: currentPath() })}
                          </td>
                          <td>{fileOutcomeTransferred(row, props.observation?.current_item ?? undefined)}</td>
                        </tr>
                      )}
                    </For>
                  </tbody>
                </table>
              </div>
              <Show when={props.fileOutcomes}>
                {(page) => (
                  <div class="transfer-details__paging">
                    <span>{retainedRangeText(page())}</span>
                    <Show when={hasMoreFileOutcomes(page())}>
                      <button
                        type="button"
                        class="shell-overlay__btn"
                        onClick={() =>
                          props.onLoadFileOutcomes(props.job.id, page().rows.length, FILE_OUTCOME_PAGE_SIZE)
                        }
                      >
                        Load more
                      </button>
                    </Show>
                  </div>
                )}
              </Show>
            </div>
          </Show>

          <Show when={tab() === "issues"}>
            <div class="transfer-details__issues" role="tabpanel">
              <ul class="transfer-details__issue-list" aria-label="Job errors">
                <For each={props.jobErrors?.errors ?? []}>
                  {(err) => (
                    <li>
                      {err.path}: {err.reason}
                    </li>
                  )}
                </For>
              </ul>
            </div>
          </Show>
        </section>
      </div>

      <footer class="transfer-details__footer">
        <p class="transfer-details__helper">
          <Glyph name="info" class="transfer-details__helper-icon" />
          Closing this window keeps the copy running.
        </p>
        <div class="transfer-details__footer-actions">
          <Show when={actions().includes("cancel")}>
            <button
              type="button"
              class="shell-overlay__btn shell-overlay__btn--danger"
              data-action="cancel"
              aria-label="Cancel operation"
              aria-busy={props.pending?.action === "cancel" && !props.pending?.error}
              onClick={() => props.onAction(props.job, "cancel")}
            >
              Cancel operation
            </button>
          </Show>
          <Show when={middleAction()}>
            {(action) => (
              <button
                type="button"
                class="shell-overlay__btn"
                data-action={action()}
                aria-label={action() === "pause" ? "Pause" : action() === "reopenConflict" ? "Review" : "Resume"}
                aria-busy={props.pending?.action === action() && !props.pending?.error}
                onClick={() => props.onAction(props.job, action())}
              >
                <Show when={action() === "pause"}>
                  <Glyph name="pause" class="transfer-details__icon" />
                </Show>
                {action() === "pause" ? "Pause" : action() === "reopenConflict" ? "Review" : "Resume"}
              </button>
            )}
          </Show>
          <button type="button" class="shell-overlay__btn shell-overlay__btn--primary" aria-label="Close" onClick={() => requestClose()}>Close</button>
        </div>
      </footer>
    </dialog>
  );
}
