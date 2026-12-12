import { createSignal, For, Show } from "solid-js";
import type { ElevationAction, ElevationPlan, ElevationReason, FailureElevation, JobInfo } from "../generated/api";
import { displayPathText } from "../nativePath";
import type { QueueDispatchFn } from "./store";

const reasons: Record<ElevationReason, string> = {
  NotAccessDenied: "The operation failed for a reason other than access permissions.",
  NotLocal: "Administrator retry is available only on local drives.",
  UnsupportedOperation: "This operation cannot run with administrator rights.",
  PartialEffectPossible: "The operation may already have changed files.",
  LinkOnPath: "A link or mount point is in the path.",
  MultipleHardLinks: "This file has more than one hard link.",
  PlatformUnsupported: "Administrator retry is unavailable on this system. On macOS, use Finder.",
  HelperNotProtected: "This installation cannot ask for administrator rights. Use an administrator-installed copy of Helm.",
  HelperMissing: "This installation is missing the administrator helper.",
  AlreadyElevated: "Helm already has administrator rights.",
  NoInteractiveSession: "No system approval prompt is available.",
  DisabledBySetting: "Administrator retry is turned off in Settings.",
  EvidenceUnavailable: "Helm cannot verify the exact failed step.",
};

// Paths in the review are already native. Quoting also distinguishes a
// literal backslash-n from a newline in a Unix filename.
function reviewPath(path: string): string {
  return JSON.stringify(path).replace(/[\u007f-\u009f\u061c\u200e\u200f\u2028-\u202e\u2066-\u2069]/g,
    char => "\\u" + char.charCodeAt(0).toString(16).padStart(4, "0"));
}

function describe(action: ElevationAction): string {
  if ("CreateDirectory" in action) return "Create folder " + reviewPath(action.CreateDirectory.destination.path);
  if ("RemoveEmptyDirectory" in action) return "Remove empty folder " + reviewPath(action.RemoveEmptyDirectory.source.path);
  if ("RemoveFile" in action) return "Delete " + reviewPath(action.RemoveFile.source.path);
  if ("SetAttributes" in action) {
    const { source, attributes } = action.SetAttributes;
    const values = Object.entries(attributes).filter(([,v]) => v != null).map(([k,v]) => k + " = " + v);
    return "Change " + reviewPath(source.path) + " (" + values.join(", ") + ")";
  }
  const { source, destination } = "CopyFile" in action ? action.CopyFile : action.Rename;
  return ("CopyFile" in action ? "Copy " : "Rename ") + reviewPath(source.path) + " → " +
    reviewPath(destination.path) + (destination.replace ? " (replace existing file)" : " (no overwrite)");
}

export function outcomeText(value: unknown): string {
  if (value == null) return "";
  if (typeof value !== "string") return displayPathText(JSON.stringify(value));
  return value.replace(/([a-z])([A-Z])/g, "$1 $2");
}

export function ElevationOffer(props: {
  job: JobInfo;
  item?: number;
  facts?: FailureElevation | null;
  dispatch?: QueueDispatchFn;
}) {
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal("");
  const [review, setReview] = createSignal<ElevationPlan>();
  const [waiting, setWaiting] = createSignal(false);
  async function request(plan?: ElevationPlan) {
    if (busy() || !props.dispatch) return;
    setBusy(true);
    setError("");
    try {
      const result = await props.dispatch({ RetryElevated: {
        job: props.job.id, items: props.item == null ? [] : [props.item],
        generation: props.item == null ? props.job.generation : null,
        dry_run: !plan, expect_digest: plan?.digest ?? null, offset: 0, len: 128,
      }});
      if (result && "ElevationPlan" in result && result.ElevationPlan.count === 1) {
        setReview(result.ElevationPlan);
      } else if (result && "ElevatedJob" in result) {
        setReview(undefined);
        setWaiting(true);
      } else throw new Error("The action changed. Review the current failure.");
    } catch (e) {
      setReview(undefined);
      setError(e instanceof Error ? e.message : String(e));
    } finally { setBusy(false); }
  }
  const unavailable = () => {
    const eligibility = props.facts?.eligibility;
    return eligibility && eligibility !== "Eligible" ? reasons[eligibility.Ineligible.reason] : "";
  };
  return <>
    <Show when={props.facts?.job}>{id => <p>Job #{id()} · {outcomeText(props.facts?.consent)} · {outcomeText(props.facts?.outcome)}</p>}</Show>
    <Show when={unavailable()}>{text => <p>{text()}</p>}</Show>
    <Show when={waiting() && !props.facts?.consent}><p role="status">Waiting for administrator approval</p></Show>
    <Show when={props.facts?.eligibility === "Eligible" && props.dispatch && (!waiting() || props.facts?.consent)}>
      <button type="button" class="conflict-card__btn" data-decision="RetryElevated" disabled={busy()} onClick={() => void request()}>
        Retry with administrator rights{props.item == null ? " (E)" : ""}
      </button>
    </Show>
    <Show when={error()}><p role="alert">{error()}</p></Show>
    <Show when={review()} keyed>{plan =>
      <dialog class="elevation-review" aria-label="Review administrator retry" ref={el => queueMicrotask(() => { if (el.isConnected) el.showModal(); })}
        onCancel={() => setReview(undefined)} onKeyDown={event => event.stopPropagation()}>
        <h2>Retry with administrator rights</h2>
        <p>{plan.count} action. Helm cannot undo this change. Your system will ask for approval.</p>
        <ol><For each={plan.actions}>{action => <li><bdi>{describe(action)}</bdi></li>}</For></ol>
        <button type="button" class="conflict-card__btn" disabled={busy()} onClick={() => setReview(undefined)}>Cancel</button>
        <button type="button" class="conflict-card__btn" data-approve-elevation disabled={busy()} onClick={() => void request(plan)}>Continue</button>
      </dialog>
    }</Show>
  </>;
}
