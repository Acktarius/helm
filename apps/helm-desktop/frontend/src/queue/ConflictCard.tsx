/**
 * Hybrid conflict card — one focused park at a time.
 * Dismiss sends no ResolveConflict; decisions + apply-to-all do.
 */
import { For, Show, createSignal } from "solid-js";

import type { ConflictDecision, JobInfo } from "../generated/api";

const DECISIONS: ConflictDecision[] = ["Skip", "Overwrite", "Rename", "Fail"];

export interface ConflictCardProps {
  job: JobInfo | null | undefined;
  onDismiss: () => void;
  onResolve: (decision: ConflictDecision, applyToAll: boolean) => void;
}

export function ConflictCard(props: ConflictCardProps) {
  const [applyToAll, setApplyToAll] = createSignal(false);

  return (
    <Show when={props.job} keyed>
      {(job) => {
        const collision = () => job.parked_on;
        return (
          <div
            class="conflict-card"
            role="dialog"
            aria-modal="false"
            aria-label="Conflict decision"
            data-job-id={job.id}
          >
            <header class="conflict-card__header">
              <h2 class="conflict-card__title">Conflict — job #{job.id}</h2>
              <button
                type="button"
                class="conflict-card__dismiss"
                aria-label="Dismiss conflict card"
                onClick={() => props.onDismiss()}
              >
                Dismiss
              </button>
            </header>
            <p class="conflict-card__body">
              <Show
                when={collision()}
                fallback={<>Destination already exists.</>}
              >
                {(c) => (
                  <>
                    Destination <code>{c().target}</code> already exists
                    {c().existing_is_dir ? " (directory)" : ""} —{" "}
                    {c().existing_size} bytes.
                  </>
                )}
              </Show>
            </p>
            <label class="conflict-card__apply">
              <input
                type="checkbox"
                checked={applyToAll()}
                onChange={(e) => setApplyToAll(e.currentTarget.checked)}
              />
              Apply to all remaining in this job
            </label>
            <div class="conflict-card__decisions">
              <For each={DECISIONS}>
                {(decision) => (
                  <button
                    type="button"
                    class="conflict-card__btn"
                    data-decision={decision}
                    onClick={() => props.onResolve(decision, applyToAll())}
                  >
                    {decision}
                  </button>
                )}
              </For>
            </div>
          </div>
        );
      }}
    </Show>
  );
}
