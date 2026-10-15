/**
 * Hybrid conflict card — one focused park at a time.
 * Dismiss sends no ResolveConflict; decisions + apply-to-all do.
 */
import { For, Show, createMemo, createSignal } from "solid-js";

import type { ConflictDecision, FailureDecision, JobInfo } from "../generated/api";
import { formatConflictBody } from "./conflict";
import { CollisionComparison } from "./CollisionComparison";
import { FailureQuestion } from "./FailureQuestion";

const DECISIONS: ConflictDecision[] = ["Skip", "Overwrite", "Rename", "Fail"];

export interface ConflictCardProps {
  job: JobInfo | null | undefined;
  onDismiss: () => void;
  onResolve: (decision: ConflictDecision, applyToAll: boolean, observed: JobInfo) => void | Promise<void>;
  onResolveNamed?: (name: string, observed: JobInfo) => Promise<void>;
  onResolveFailure?: (decision: FailureDecision, observed: JobInfo) => Promise<void>;
}

export function ConflictCard(props: ConflictCardProps) {
  // Poll responses are new objects. Only a different question owns a new form.
  const observation = createMemo(() => props.job?.state === "AwaitingDecision" && (props.job.parked_on || props.job.parked_failure) ? props.job : null,
    null, { equals: (a, b) => JSON.stringify([a?.id, a?.generation, a?.parked_on, a?.parked_failure, a?.decisions]) === JSON.stringify([b?.id, b?.generation, b?.parked_on, b?.parked_failure, b?.decisions]) });

  return (
    <Show when={observation()} keyed>
      {(job) => {
        const [applyToAll, setApplyToAll] = createSignal(false);
        const [naming, setNaming] = createSignal(false);
        const [name, setName] = createSignal("");
        const [busy, setBusy] = createSignal(false);
        const [error, setError] = createSignal<string>();
        const collision = () => job.parked_on;
        const choices = job.decisions && "Collision" in job.decisions ? job.decisions.Collision : undefined;
        const available = (decision: ConflictDecision) => !choices || choices[decision.toLowerCase() as "skip" | "overwrite" | "rename" | "fail"] === "Available";
        async function useName() {
          if (busy() || !name() || !props.onResolveNamed) return;
          setBusy(true); setError(undefined);
          try { await props.onResolveNamed(name(), job); }
          catch (err) { setError(err instanceof Error ? err.message : String(err)); }
          finally { setBusy(false); }
        }
        async function useDecision(decision: ConflictDecision) {
          if (busy()) return;
          setBusy(true); setError(undefined);
          try { await props.onResolve(decision, applyToAll(), job); }
          catch (err) { setError(err instanceof Error ? err.message : String(err)); }
          finally { setBusy(false); }
        }
        return (
          <div
            class="conflict-card"
            role="dialog"
            aria-modal="false"
            aria-label={job.parked_failure ? "Failure decision" : "Conflict decision"}
            data-job-id={job.id}
            onKeyDown={(e) => {
              // Only keys owned by the focused card. Tab remains native focus travel.
              if (["Escape", "Enter", "Tab", " "].includes(e.key)) e.stopPropagation();
              if (e.key === "Escape" && !e.isComposing) { e.preventDefault(); props.onDismiss(); }
            }}
          >
            <header class="conflict-card__header">
              <h2 class="conflict-card__title">{job.parked_failure ? "Failure" : "Conflict"} — job #{job.id}</h2>
              <button
                type="button"
                class="conflict-card__dismiss"
                aria-label="Dismiss conflict card"
                onClick={() => props.onDismiss()}
              >
                Dismiss
              </button>
            </header>
            <Show when={job.parked_failure} fallback={<>
            <p class="conflict-card__body">{formatConflictBody(collision())}</p>
            <Show when={collision()}>{(facts) => <CollisionComparison collision={facts()} />}</Show>
            <For each={choices ? Object.entries(choices) : []}>{([decision, choice]) =>
              <Show when={choice !== "Available"}>
                <p class="conflict-card__body">{decision === "supplied_name" ? "Supplied name" : decision}: {typeof choice === "object" ? choice.Unavailable.reason : "Unavailable"}</p>
              </Show>
            }</For>
            <Show when={naming()} fallback={<>
            <label class="conflict-card__apply">
              <input
                type="checkbox"
                checked={applyToAll()}
                disabled={busy()}
                onChange={(e) => setApplyToAll(e.currentTarget.checked)}
              />
              Apply to all remaining in this job
            </label>
            <div class="conflict-card__decisions">
              <For each={DECISIONS.filter(available)}>
                {(decision) => (
                  <button
                    type="button"
                    class="conflict-card__btn"
                    data-decision={decision}
                    disabled={busy()}
                    aria-busy={busy()}
                    onClick={() => void useDecision(decision)}
                  >
                    {decision}
                  </button>
                )}
              </For>
              <Show when={choices?.supplied_name === "Available" && props.onResolveNamed}>
                <button type="button" class="conflict-card__btn" disabled={busy()} onClick={() => { setApplyToAll(false); setNaming(true); }}>Use another name</button>
              </Show>
            </div>
            </>}>
              <label class="conflict-card__name">Replacement name
                <input class="name-prompt__input" aria-label="Replacement name" value={name()} disabled={busy()}
                  ref={(input) => queueMicrotask(() => { if (input.isConnected) input.focus(); })}
                  onInput={(e) => setName(e.currentTarget.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") { e.preventDefault(); if (!e.isComposing && !e.repeat) void useName(); }
                  }} />
              </label>
              <div class="conflict-card__decisions">
                <button type="button" class="conflict-card__btn" disabled={busy() || !name()} aria-busy={busy()} onClick={() => void useName()}>Use name</button>
                <button type="button" class="conflict-card__btn" disabled={busy()} onClick={() => { setNaming(false); setError(undefined); }}>Other choices</button>
              </div>
            </Show>
            <Show when={error()}>{(text) => <p class="conflict-card__body" role="alert">{text()}</p>}</Show>
            </>}>
              <FailureQuestion job={job} onResolve={props.onResolveFailure} />
            </Show>
          </div>
        );
      }}
    </Show>
  );
}
