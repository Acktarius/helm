import { createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { query } from "../api";
import { applyReviewedSync, execute, executeComparisonControl } from "../coreCommandGateway";
import { onComparisonChanged } from "../events";
import type { CompareFilesArgs, DiffWindowAnswer, SyncWindowAnswer, SyncAction, SyncPlanPreview, SyncStartArgs } from "../generated/api";
import { displayPath } from "../nativePath";
import { closeShellDialog, restoreDialogFocus } from "./dialog";
import "./comparison.css";

const WINDOW_ROWS = 32;
const HEX_BYTES = 16;
const BUTTON = "shell-overlay__btn";
const actionLabels: Record<SyncAction, string> = {
  automatic: "Automatic",
  copy_left_to_right: "Copy left to right",
  copy_right_to_left: "Copy right to left",
  delete_right: "Delete from right",
  skip: "Skip",
};
const binaryReasons = {
  binary_content: "Binary content",
  text_size_limit: "File exceeds the text size limit",
  text_line_limit: "Line exceeds the text length limit",
  text_work_limit: "Text comparison reached its work limit",
};
const quantity = (value: number) => value.toLocaleString();
const label = (value: string) => value.replaceAll("_", " ");

function permanentDeletes(plan: SyncPlanPreview): number {
  return "permanent_delete_count" in plan && typeof plan.permanent_delete_count === "number"
    ? plan.permanent_delete_count
    : plan.delete_count;
}

export function ComparisonOverlay(props: { kind: "diff" | "sync"; startArgs?: Record<string, unknown>; onClose: () => void }) {
  const isDiff = props.kind === "diff";
  const initialDiff = isDiff ? props.startArgs as CompareFilesArgs | undefined : undefined;
  const initialSync = !isDiff ? props.startArgs as SyncStartArgs | undefined : undefined;
  const title = isDiff ? "Compare Files by Content" : "Synchronize Directories";
  let dialog!: HTMLDialogElement;
  let heading!: HTMLHeadingElement;
  let alive = true;
  let reading = false;
  let refreshAgain = false;
  let revision = 0;
  let session: number | undefined;
  let wantedPreview = false;
  let reviewRevision = 0;
  const [replaced, setReplaced] = createSignal(false);
  const [offset, setOffset] = createSignal(0);
  const [diff, setDiff] = createSignal<DiffWindowAnswer>();
  const [sync, setSync] = createSignal<SyncWindowAnswer>();
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<string>();
  const [ignoreWhitespace, setIgnoreWhitespace] = createSignal(initialDiff?.ignore_whitespace ?? false);
  const [ignoreCase, setIgnoreCase] = createSignal(initialDiff?.ignore_case ?? false);
  const [textLimit, setTextLimit] = createSignal(initialDiff?.text_limit_bytes);
  const [syncOptions, setSyncOptions] = createSignal<SyncStartArgs>({ subdirs: true, ...initialSync });
  const [optionsDirty, setOptionsDirty] = createSignal(false);
  const [rowFilter, setRowFilter] = createSignal<"all" | "different" | "issues">("all");
  const [selectedPath, setSelectedPath] = createSignal<string>();
  const [reviewedDigest, setReviewedDigest] = createSignal<string>();

  const current = () => diff() ?? sync();
  const textRows = () => {
    const window = diff()?.window;
    return window?.kind === "text" ? window.rows : [];
  };
  const hexRows = () => {
    const window = diff()?.window;
    return window?.kind === "binary" ? window.rows : [];
  };
  const clearReview = () => {
    reviewRevision += 1;
    wantedPreview = false;
    setReviewedDigest(undefined);
  };
  const allowNewSession = () => {
    session = undefined;
    setReplaced(false);
    setOffset(0);
    setDiff(undefined);
    setSync(undefined);
    setSelectedPath(undefined);
  };

  async function refresh() {
    if (!alive || busy() || replaced()) return;
    if (reading) { refreshAgain = true; return; }
    reading = true;
    const from = offset();
    const observedRevision = revision;
    const request = { offset: from, len: WINDOW_ROWS };
    try {
      const answer = await query(isDiff ? { DiffWindow: request } : { SyncWindow: request });
      if (!alive || busy() || observedRevision !== revision) return;
      const window = "DiffWindow" in answer ? answer.DiffWindow :
        "SyncWindow" in answer ? answer.SyncWindow : undefined;
      if (!window) throw new Error("Comparison results are unavailable.");
      if (session != null && session !== window.session) {
        clearReview();
        setReplaced(true);
        setError("This comparison was replaced. Close this window to return to the panes.");
        return;
      }
      session = window.session;
      setError(undefined);
      if ("DiffWindow" in answer) setDiff(answer.DiffWindow);
      if ("SyncWindow" in answer) {
        const next = answer.SyncWindow;
        setSync(next);
        if (wantedPreview && next.plan_status === "previewed" && next.preview) {
          setReviewedDigest(next.preview.plan_digest);
          wantedPreview = false;
        }
        if (reviewedDigest() !== next.preview?.plan_digest || next.plan_status !== "previewed") {
          setReviewedDigest(undefined);
        }
        if (next.plan_status === "failed") clearReview();
      }
    } catch (err) {
      if (alive && !busy() && observedRevision === revision) {
        clearReview();
        setError(String(err));
      }
    } finally {
      reading = false;
      if (refreshAgain) {
        refreshAgain = false;
        if (observedRevision !== revision || !diff()?.error) void refresh();
      }
    }
  }

  async function command(send: () => Promise<unknown>, onSuccess?: () => void) {
    if (busy() || replaced()) return;
    revision += 1;
    setBusy(true);
    setError(undefined);
    let failure: string | undefined;
    try {
      await send();
      if (alive) onSuccess?.();
    } catch (err) {
      clearReview();
      failure = String(err);
    } finally {
      setBusy(false);
      if (alive) {
        if (failure) setError(failure);
        else await refresh();
        restoreDialogFocus(dialog, () => heading);
      }
    }
  }

  function close() {
    if (busy()) return;
    const activeDiff = diff();
    const scan = sync();
    const cancel = !replaced() && (isDiff
      ? activeDiff?.status === "comparing" || activeDiff?.mode === "binary"
      : scan?.status === "scanning" || scan?.plan_status === "preparing");
    if (cancel && session != null) {
      void executeComparisonControl(session, isDiff ? "compare.cancel" : "sync.cancel").catch(() => {});
    }
    closeShellDialog(dialog);
  }

  onMount(() => {
    dialog.showModal();
    heading.focus();
    void onComparisonChanged((kind, changed) => {
      if (kind !== props.kind || (session != null && changed < session)) return;
      if (session != null && changed > session) {
        revision += 1;
        clearReview();
      }
      // A failed binary range is retried by the Retry button. Its error event
      // may arrive during the read that first reports the error.
      if (!isDiff || changed !== session || !diff()?.error) void refresh();
    }).then((unlisten) => {
      if (alive) onCleanupListener = unlisten;
      else unlisten();
    }).catch(() => {});
    void refresh();
  });
  let onCleanupListener: (() => void) | undefined;
  const timer = setInterval(() => {
    if (diff()?.status === "comparing" || diff()?.window_pending ||
        sync()?.status === "scanning" || ["preparing", "applying"].includes(sync()?.plan_status ?? "")) {
      void refresh();
    }
  }, 500);
  onCleanup(() => { alive = false; clearInterval(timer); onCleanupListener?.(); });

  function control(id: "compare.cancel" | "sync.cancel" | "sync.preview" | "sync.set_action", args?: Record<string, unknown>) {
    if (session == null) return Promise.reject(new Error("Comparison results are unavailable."));
    return executeComparisonControl(session, id, args);
  }

  const pageSize = () => isDiff && diff()?.mode === "binary" ? WINDOW_ROWS * HEX_BYTES : WINDOW_ROWS;
  const extent = () => isDiff
    ? (diff()?.total_rows ?? 0) * (diff()?.mode === "binary" ? HEX_BYTES : 1)
    : sync()?.total_rows ?? 0;
  function move(next: number) {
    if (busy() || replaced() || next === offset()) return;
    clearReview();
    setSelectedPath(undefined);
    revision += 1;
    setOffset(next);
    if (isDiff) setDiff((previous) => previous && { ...previous, window: null, error: null });
    else setSync((previous) => previous && { ...previous, rows: [] });
    void refresh();
  }

  function changeDiff(whitespace: boolean, caseInsensitive: boolean, limit = textLimit()) {
    const view = diff();
    if (!view) return;
    void command(() => execute("compare.files", {
      session: view.session, ignore_whitespace: whitespace, ignore_case: caseInsensitive, text_limit_bytes: limit,
    }), () => {
      setIgnoreWhitespace(whitespace);
      setIgnoreCase(caseInsensitive);
      setTextLimit(limit);
      allowNewSession();
    });
  }

  function editOptions(options: SyncStartArgs) {
    clearReview();
    setOptionsDirty(true);
    setSyncOptions((previous) => ({ ...previous, ...options }));
  }

  const syncLocked = () => busy() || replaced() || sync()?.status === "scanning" ||
    sync()?.plan_status === "preparing" || sync()?.plan_status === "applying";
  const selectedRow = () => sync()?.rows.find((row) => row.relative_path === selectedPath());
  const shownSyncRows = () => (sync()?.rows ?? []).filter((row) => {
    if (rowFilter() === "issues") return row.classification === "type_conflict" || row.classification === "unreadable";
    return rowFilter() === "all" || !row.classification.startsWith("equal_");
  });
  const preview = () => {
    const plan = sync()?.preview;
    return plan && reviewedDigest() === plan.plan_digest ? plan : undefined;
  };
  const readError = () => error() ?? diff()?.error?.reason ?? sync()?.plan_error;

  function hex(bytes: number[], offset: number, different: number[]) {
    return <code class="comparison-hex"><For each={Array.from({ length: HEX_BYTES }, (_, index) => index)}>{(index) =>
      <span classList={{ "comparison-byte-changed": different.includes(offset + index) }}>
        {bytes[index]?.toString(16).padStart(2, "0") ?? "  "}
      </span>
    }</For></code>;
  }

  return (
    <dialog ref={dialog} class="shell-overlay comparison-overlay" aria-label={title}
      onCancel={(event) => { event.preventDefault(); close(); }} onClose={() => props.onClose()}>
      <header class="shell-overlay__header">
        <h2 ref={heading} tabIndex={-1} class="shell-overlay__title">{title}</h2>
        <button class={BUTTON} type="button" data-testid="comparison-close" onClick={close} aria-disabled={busy()}>Close</button>
      </header>
      <Show when={current()}>{(view) => {
        // Git comparisons name their sides ("Staged: …", "On disk: …").
        const labels = () => diff()?.labels;
        const side = (index: 0 | 1, path: string) => labels()?.[index] ?? `${index === 0 ? "Left" : "Right"} · ${displayPath(path)}`;
        return <div class="comparison-roots" data-testid="comparison-roots">
          <span title={displayPath(view().left)}>{side(0, view().left)}</span>
          <span title={displayPath(view().right)}>{side(1, view().right)}</span>
        </div>;
      }}</Show>

      <Show when={isDiff} fallback={
        <div class="comparison-controls">
          <label><input type="checkbox" checked={syncOptions().subdirs} onChange={(e) => editOptions({ subdirs: e.currentTarget.checked })} /> Include subdirectories</label>
          <label><input type="checkbox" checked={syncOptions().by_content ?? false} onChange={(e) => editOptions({ by_content: e.currentTarget.checked })} /> Compare content</label>
          <label><input type="checkbox" checked={syncOptions().ignore_date ?? false} onChange={(e) => editOptions({ ignore_date: e.currentTarget.checked })} /> Ignore dates</label>
          <label><input type="checkbox" checked={syncOptions().asymmetric ?? false} onChange={(e) => editOptions({ asymmetric: e.currentTarget.checked })} /> Mirror left to right</label>
          <label>File wildcard <input class="shell-overlay__filter" maxLength={256} value={syncOptions().filter ?? ""}
            onInput={(e) => editOptions({ filter: e.currentTarget.value || null })} /></label>
          <label>Timestamp tolerance <select value={syncOptions().timestamp_tolerance_secs ?? 0}
            onChange={(e) => editOptions({ timestamp_tolerance_secs: Number(e.currentTarget.value) })}>
            <option value={0}>Exact</option><option value={2}>2 seconds</option>
          </select></label>
          <button class={BUTTON} type="button" disabled={syncLocked() || !sync()} onClick={() => {
            const view = sync();
            if (!view) return;
            clearReview();
            void command(() => execute("sync.start", { ...syncOptions(), left: view.left, right: view.right }), () => {
              setOptionsDirty(false);
              allowNewSession();
            });
          }}>Compare</button>
          <Show when={sync()?.status === "scanning" || sync()?.plan_status === "preparing" || sync()?.plan_status === "applying"}>
            <button class={BUTTON} type="button" disabled={busy()} onClick={() => {
              clearReview();
              void command(() => control("sync.cancel"));
            }}>Stop</button>
          </Show>
          <Show when={optionsDirty()}><span>Compare again to use these options.</span></Show>
        </div>
      }>
        <div class="comparison-controls">
          <label><input type="checkbox" disabled={busy() || !diff() || replaced()} checked={ignoreWhitespace()}
            onChange={(e) => { const checked = e.currentTarget.checked; e.currentTarget.checked = ignoreWhitespace(); changeDiff(checked, ignoreCase()); }} /> Ignore whitespace</label>
          <label><input type="checkbox" disabled={busy() || !diff() || replaced()} checked={ignoreCase()}
            onChange={(e) => { const checked = e.currentTarget.checked; e.currentTarget.checked = ignoreCase(); changeDiff(ignoreWhitespace(), checked); }} /> Ignore case</label>
          <label><input type="checkbox" disabled={busy() || !diff() || replaced()} checked={textLimit() === 0}
            onChange={(e) => { const checked = e.currentTarget.checked; e.currentTarget.checked = textLimit() === 0; changeDiff(ignoreWhitespace(), ignoreCase(), checked ? 0 : null); }} /> Hex</label>
          <button class={BUTTON} type="button" disabled={busy() || diff()?.previous_hunk == null}
            onClick={() => move(diff()?.previous_hunk ?? 0)}>Previous change</button>
          <button class={BUTTON} type="button" disabled={busy() || diff()?.next_hunk == null}
            onClick={() => move(diff()?.next_hunk ?? offset())}>Next change</button>
          <Show when={diff()?.status === "comparing"}>
            <button class={BUTTON} type="button" disabled={busy()} onClick={() => void command(() => control("compare.cancel"))}>Stop</button>
          </Show>
        </div>
      </Show>

      <div class="comparison-controls">
        <button class={BUTTON} type="button" disabled={busy() || offset() === 0}
          onClick={() => move(Math.max(0, offset() - pageSize()))}>Previous page</button>
        <button class={BUTTON} type="button" disabled={busy() || offset() + pageSize() >= extent()}
          onClick={() => move(offset() + pageSize())}>Next page</button>
        <span>{isDiff && diff()?.mode === "binary" ? "Byte offset " : "Row "}{quantity(offset() + (isDiff && diff()?.mode === "binary" ? 0 : 1))}</span>
        <Show when={!isDiff}><span>Show this page</span>
          <For each={["all", "different", "issues"] as const}>{(filter) =>
            <button class={BUTTON} type="button" aria-pressed={rowFilter() === filter} onClick={() => {
              clearReview();
              setSelectedPath(undefined);
              setRowFilter(filter);
            }}>{filter.charAt(0).toUpperCase() + filter.slice(1)}</button>
          }</For>
        </Show>
      </div>

      <div class="comparison-window" tabIndex={0} aria-label="Comparison results" onKeyDown={(event) => {
        if (event.target !== event.currentTarget) return;
        if (event.key === "PageUp" || event.key === "PageDown") {
          event.preventDefault();
          if (event.key === "PageUp") move(Math.max(0, offset() - pageSize()));
          else if (offset() + pageSize() < extent()) move(offset() + pageSize());
        }
      }}>
        <Show when={diff()?.window}>{(rows) =>
          <table class="comparison-diff" classList={{ "comparison-diff--hex": rows().kind === "binary" }}>
            <thead><tr><th scope="col">{rows().kind === "binary" ? "Offset" : "Left line"}</th><th scope="col">Left</th>
              <th scope="col">{rows().kind === "binary" ? "Offset" : "Right line"}</th><th scope="col">Right</th></tr></thead>
            <tbody>
              <For each={textRows()}>{(row) =>
                <tr classList={{ "comparison-changed": row.hunk != null }}>
                  <td>{row.left?.number}</td><td><code>{row.left?.text}</code></td>
                  <td>{row.right?.number}</td><td><code>{row.right?.text}</code></td>
                </tr>
              }</For>
              <For each={hexRows()}>{(row) =>
                <tr classList={{ "comparison-changed": row.different_offsets.length > 0 }}>
                  <td>{row.offset.toString(16)}</td><td>{hex(row.left, row.offset, row.different_offsets)}</td>
                  <td>{row.offset.toString(16)}</td><td>{hex(row.right, row.offset, row.different_offsets)}</td>
                </tr>
              }</For>
            </tbody>
          </table>
        }</Show>
        <Show when={!isDiff && sync()}>
          <table class="comparison-sync">
            <thead><tr><th scope="col">Relative path</th><th scope="col">Result</th><th scope="col">Proposed action</th></tr></thead>
            <tbody><For each={shownSyncRows()} fallback={<tr><td colSpan={3}>No results on this page</td></tr>}>{(row) =>
              <tr classList={{ "comparison-selected": row.relative_path === selectedPath() }}>
                <td><button type="button" class={BUTTON} aria-pressed={row.relative_path === selectedPath()}
                  onClick={() => { clearReview(); setSelectedPath(row.relative_path); }}>{row.relative_path || "Roots"}</button></td>
                <td>{label(row.classification)}<Show when={row.issue}> · {row.issue}</Show></td>
                <td>{actionLabels[row.action]}</td>
              </tr>
            }</For></tbody>
          </table>
        </Show>
      </div>

      <Show when={readError()}><div class="comparison-controls" role="alert">
        <span>{readError()}</span>
        <Show when={!replaced() && (error() || diff()?.status === "ready" && diff()?.error)}>
          <button class={BUTTON} type="button" disabled={busy()} onClick={() => void refresh()}>
            {isDiff ? "Retry window" : "Refresh results"}
          </button>
        </Show>
      </div></Show>
      <div class="comparison-controls" role="status">
        <Show when={diff()}>{(view) =>
          <span>{label(view().status)} · {view().mode === "binary"
            ? `Hex · ${view().binary_reason ? binaryReasons[view().binary_reason!] + " · " : ""}${quantity(view().different_bytes ?? 0)} differing bytes`
            : view().mode === "text" ? `Text · ${quantity(view().hunk_count ?? 0)} changes`
            : `${view().bytes_read.map(quantity).join(" / ")} bytes read`}{view().window_pending ? " · Loading window" : ""}</span>
        }</Show>
        <Show when={sync()}>{(view) =>
          <span>{label(view().status)} · {quantity(view().total_rows)} results · {quantity(view().unreadable)} unreadable
            · {view().observed_entries.map(quantity).join(" / ")} entries scanned
            <Show when={view().plan_status !== "idle"}> · {label(view().plan_status)} · {view().completed_jobs} jobs completed</Show></span>
        }</Show>
      </div>
      <Show when={sync()}>{(view) =>
        <>
          <div class="comparison-controls">
            <Show when={selectedRow()}>{(row) =>
              <label>Override {row().relative_path || "roots"} <select value={row().action}
                disabled={syncLocked() || optionsDirty() || view().status !== "ready" || view().plan_status === "applied"}
                onChange={(e) => {
                  const action = e.currentTarget.value as SyncAction;
                  e.currentTarget.value = row().action;
                  clearReview();
                  void command(() => control("sync.set_action", { relative_path: row().relative_path, action }));
                }}>
                <For each={Object.keys(actionLabels) as SyncAction[]}>{(action) =>
                  <option value={action} selected={row().action === action}>{actionLabels[action]}</option>
                }</For>
              </select></label>
            }</Show>
            <button class={BUTTON} type="button"
              disabled={syncLocked() || optionsDirty() || view().plan_status === "applied" || view().completed_jobs > 0}
              onClick={() => {
                clearReview();
                const request = reviewRevision;
                void command(() => control("sync.preview"), () => {
                  wantedPreview = request === reviewRevision;
                });
              }} data-testid="sync-preview">Preview plan</button>
          </div>
          <Show when={preview()}>{(plan) =>
            <section class="comparison-review" aria-label="Review synchronization plan">
              <strong>Review synchronization plan</strong>
              <span>Copy {quantity(plan().copy_count)} · Overwrite {quantity(plan().overwrite_count)}
                {" · "}Create folders {quantity(plan().create_directories)} · {quantity(plan().known_bytes)} known bytes
                {" · "}{quantity(plan().skipped_unreadable)} unreadable skipped</span>
              <Show when={plan().delete_count > permanentDeletes(plan())}>
                <span>Move to Trash {quantity(plan().delete_count - permanentDeletes(plan()))}</span>
              </Show>
              <Show when={permanentDeletes(plan()) > 0}>
                <strong>Permanently delete {quantity(permanentDeletes(plan()))}</strong>
              </Show>
              <Show when={plan().deletions_blocked}><span>Deletion is blocked for this scan.</span></Show>
              <Show when={plan().blocked_reason}><span>{plan().blocked_reason}</span></Show>
              <button class={`${BUTTON} shell-overlay__btn--primary`} type="button"
                disabled={busy() || optionsDirty() || view().status !== "ready" || !!plan().blocked_reason}
                onClick={() => {
                  const digest = reviewedDigest();
                  if (!digest || view().preview?.plan_digest !== digest || view().session !== session) return;
                  clearReview();
                  void command(() => applyReviewedSync(view().session, digest));
                }} data-testid="sync-approve">Approve and apply</button>
            </section>
          }</Show>
        </>
      }</Show>
    </dialog>
  );
}
