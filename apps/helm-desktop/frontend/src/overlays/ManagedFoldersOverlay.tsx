import { createMemo, createSignal, For, Match, onCleanup, onMount, Show, Switch } from "solid-js";
import { query } from "../api";
import { CoreError } from "../coreError";
import { execute } from "../coreCommandGateway";
import type {
  ManagedFolderGroup, ManagedFolderReport, ManagedIntakeAction, ManagedIntakeChoice,
  ManagedIntakeReport, ManagedMutation, ManagedPlanWindow, ManagedQuarantineWindow,
  ManagedReportWindow, ManagedScanReport, ManagedVerdict,
} from "../generated/api";
import { displayPath, displayPathText } from "../nativePath";
import { formatBytes } from "../panel/format";
import "./managed-folders.css";

const PAGE_SIZE = 25;
const POLL_MS = 150;
const GROUPS: ReadonlyArray<readonly [ManagedFolderGroup, string]> = [
  ["reclaimable", "Reclaimable"], ["active", "Active"], ["blocked", "Blocked"],
  ["worktrees", "Worktrees"], ["caches", "Caches"],
];
const VERDICTS: Record<ManagedVerdict, string> = {
  keep: "Keep", quarantine: "Set aside", "report-only": "Report only",
};

type Section = "folders" | "plan" | "quarantine" | "scan";
type ReadyPlan = Extract<ManagedPlanWindow, { state: "ready" }>;
type Page =
  | { section: "folders"; data: ManagedReportWindow }
  | { section: "plan"; data: ReadyPlan }
  | { section: "quarantine"; data: ManagedQuarantineWindow };

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function age(seconds: number | null | undefined): string | undefined {
  if (seconds == null) return undefined;
  const days = Math.floor(seconds / 86400);
  if (days > 0) return days === 1 ? "1 day old" : `${days} days old`;
  const hours = Math.floor(seconds / 3600);
  return hours === 0 ? "Less than an hour old" : hours === 1 ? "1 hour old" : `${hours} hours old`;
}

function dateTime(value: string): string {
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? value : date.toLocaleString();
}

function folderDetails(folder: ManagedFolderReport): string[] {
  return [
    folder.kind,
    folder.size.state === "known" ? formatBytes(folder.size.bytes) : "Measuring size",
    age(folder.ageSeconds),
    folder.retainUntil ? `Keep until ${dateTime(folder.retainUntil)}` : undefined,
    folder.producer ? `Produced by ${folder.producer}` : undefined,
    folder.pins.includes("user") ? "Kept by you" : undefined,
  ].filter((detail): detail is string => !!detail);
}

function folderReasons(folder: ManagedFolderReport): string[] {
  return [...new Set([...(folder.reason ? [folder.reason] : []), ...folder.reasons])];
}

function mutationStatus(result: ManagedMutation): string | undefined {
  switch (result.state) {
    case "pending": return "Working on managed folders…";
    case "applied": {
      const { quarantinedCount, skippedCount, notAttempted, quarantinedBytes } = result;
      return [
        `Set aside ${quarantinedCount} ${quarantinedCount === 1 ? "folder" : "folders"} (${formatBytes(quarantinedBytes)}).`,
        skippedCount ? `Skipped ${skippedCount}.` : "",
        notAttempted ? `${notAttempted} left to review.` : "",
      ].filter(Boolean).join(" ");
    }
    case "restored": return `Restored ${displayPath(result.report.restored)}.`;
    default: return undefined;
  }
}

export function ManagedFoldersOverlay(props: {
  initialSection?: Section;
  activeFolderPath?: string;
  onReclaimableCount?: (count: number) => void;
  onClose: () => void;
  onOpenFolder: () => void;
  onOperations: (job?: number) => void;
}) {
  const [section, setSection] = createSignal<Section>(props.initialSection ?? "folders");
  const [group, setGroup] = createSignal<ManagedFolderGroup>("reclaimable");
  const [counts, setCounts] = createSignal<ManagedReportWindow["counts"]>();
  const [page, setPage] = createSignal<Page>();
  const [offset, setOffset] = createSignal(0);
  const [highlight, setHighlight] = createSignal(0);
  const [loading, setLoading] = createSignal(true);
  const [error, setError] = createSignal("");
  const [acting, setActing] = createSignal(false);
  const [mutation, setMutation] = createSignal<ManagedMutation>({ state: "idle" });
  const [scanRootsText, setScanRootsText] = createSignal(props.activeFolderPath ?? "");
  const [scanIncludeScratch, setScanIncludeScratch] = createSignal(false);
  const [scanReport, setScanReport] = createSignal<ManagedScanReport>();
  const [scanActions, setScanActions] = createSignal<Record<string, ManagedIntakeAction>>({});
  const [scanChecked, setScanChecked] = createSignal<Record<string, boolean>>({});
  const [intakeReport, setIntakeReport] = createSignal<ManagedIntakeReport>();
  let dialog: HTMLDialogElement | undefined;
  let list: HTMLUListElement | undefined;
  let pageRevision = 0;
  let mutationRevision = 0;
  let pageTimer: ReturnType<typeof setTimeout> | undefined;
  let mutationTimer: ReturnType<typeof setTimeout> | undefined;
  let reviewedPlanId: string | undefined;
  let disposed = false;

  const busy = () => acting() || mutation().state === "pending";
  const rows = createMemo(() => {
    const current = page();
    switch (current?.section) {
      case "folders": return current.data.rows.map(({ folder }) => ({
        path: folder.path,
        meta: folderDetails(folder).join(" · "),
        reasons: folderReasons(folder),
      }));
      case "plan": return current.data.rows.map(row => ({
        path: row.path,
        meta: row.bytes == null ? VERDICTS[row.verdict] : `${VERDICTS[row.verdict]} · ${formatBytes(row.bytes)}`,
        reasons: [...row.reasons, ...(row.bytesReason ? [row.bytesReason] : [])],
      }));
      case "quarantine": return current.data.rows.map(row => ({
        path: row.original,
        meta: `${formatBytes(row.bytes)} · Set aside ${dateTime(row.quarantinedAt)}`,
        reasons: [],
      }));
      default: return [];
    }
  });
  const total = () => page()?.data.total ?? 0;
  const selectedFolder = () => {
    const current = page();
    return current?.section === "folders" ? current.data.rows[highlight()]?.folder : undefined;
  };
  const selectedReceipt = () => {
    const current = page();
    return current?.section === "quarantine" ? current.data.rows[highlight()]?.receipt : undefined;
  };
  const plan = () => {
    const current = page();
    return current?.section === "plan" ? current.data : undefined;
  };
  const issues = () => {
    const current = page();
    return current && current.section !== "plan" ? current.data.issues : [];
  };
  const skips = createMemo(() => {
    const current = mutation();
    return current.state === "applied"
      ? current.skips.flatMap(row => row.status === "skipped" ? [{ path: row.path, reasons: row.reasons }] : [])
      : [];
  });
  const mutationError = () => {
    const current = mutation();
    switch (current.state) {
      case "failed": return new CoreError(current.error).message;
      case "applied": return current.stopReason ? displayPathText(current.stopReason) : undefined;
      case "restored": return current.report.warning ? displayPathText(current.report.warning) : undefined;
    }
  };

  async function fetchPage(target: Section, start: number, selectedGroup: ManagedFolderGroup, refresh: boolean): Promise<Page | undefined> {
    switch (target) {
      case "folders": {
        const reply = await query({ ManagedReportWindow: {
          group: selectedGroup, offset: start, limit: PAGE_SIZE, ...(refresh ? { refresh } : {}),
        } });
        if ("ManagedReportWindow" in reply) {
          const data = reply.ManagedReportWindow;
          return data.pending ? undefined : { section: target, data };
        }
        break;
      }
      case "quarantine": {
        const reply = await query({ ManagedQuarantineWindow: {
          offset: start, limit: PAGE_SIZE, ...(refresh ? { refresh } : {}),
        } });
        if ("ManagedQuarantineWindow" in reply) {
          const data = reply.ManagedQuarantineWindow;
          return data.pending ? undefined : { section: target, data };
        }
        break;
      }
      case "plan": {
        const reply = await query({ ManagedPlanWindow: { offset: start, limit: PAGE_SIZE } });
        if ("ManagedPlanWindow" in reply) {
          const data = reply.ManagedPlanWindow;
          if (data.state === "ready") return { section: target, data };
          if (data.state === "pending") return;
          if (data.state === "failed") throw new CoreError(data.error);
          throw new Error("The plan is unavailable. Go back and review a new plan.");
        }
        break;
      }
    }
    throw new Error("Helm did not return the requested managed folders page.");
  }

  async function loadPage(target: Section, start: number, selectedGroup: ManagedFolderGroup, version: number, refresh = false) {
    try {
      const result = await fetchPage(target, start, selectedGroup, refresh);
      if (version !== pageRevision) return;
      if (!result) {
        pageTimer = setTimeout(() => void loadPage(target, start, selectedGroup, version), POLL_MS);
        return;
      }
      if (result.section === "plan") {
        if (reviewedPlanId && result.data.planId !== reviewedPlanId) {
          throw new Error("The plan changed. Go back and review a new plan.");
        }
        reviewedPlanId = result.data.planId;
      }
      if (start > 0 && start >= result.data.total) {
        const lastOffset = Math.floor(Math.max(0, result.data.total - 1) / PAGE_SIZE) * PAGE_SIZE;
        setOffset(lastOffset);
        void loadPage(target, lastOffset, selectedGroup, version);
        return;
      }
      if (result.section === "folders") {
        setCounts(result.data.counts);
        props.onReclaimableCount?.(result.data.counts.reclaimable ?? 0);
      }
      setPage(result);
      setLoading(false);
    } catch (failure) {
      if (version !== pageRevision) return;
      setError(errorText(failure));
      setLoading(false);
    }
  }

  function showPage(target: Section, start = 0, refresh = false) {
    clearTimeout(pageTimer);
    setSection(target);
    setPage(undefined);
    setOffset(start);
    setHighlight(0);
    setError("");
    setLoading(true);
    if (list) list.scrollTop = 0;
    void loadPage(target, start, group(), ++pageRevision, refresh);
  }

  async function pollMutation(version: number, refreshAfter: boolean) {
    try {
      const reply = await query("ManagedMutation");
      if (version !== mutationRevision) return;
      if (!("ManagedMutation" in reply)) throw new Error("Helm did not return the managed folder operation.");
      const result = reply.ManagedMutation;
      setMutation(result);
      if (result.state === "pending") {
        mutationTimer = setTimeout(() => void pollMutation(version, true), POLL_MS);
      } else if (refreshAfter) {
        showPage(section() === "quarantine" ? "quarantine" : "folders");
      }
    } catch (failure) {
      if (version !== mutationRevision) return;
      setError(errorText(failure));
      setMutation({ state: "idle" });
    }
  }

  async function run(action: () => Promise<unknown>, after: () => void) {
    if (busy() || disposed) return;
    setActing(true);
    setError("");
    try {
      await action();
      if (!disposed) after();
    } catch (failure) {
      if (!disposed) setError(errorText(failure));
    } finally {
      if (!disposed) setActing(false);
    }
  }

  function openFolder() {
    const folder = selectedFolder();
    if (folder) void run(() => execute("managed.open", { path: folder.path }), props.onOpenFolder);
  }

  function changeKeep() {
    const folder = selectedFolder();
    if (!folder) return;
    const id = folder.pins.includes("user") ? "managed.unpin" : "managed.pin";
    void run(() => execute(id, { path: folder.path }), () => {
      showPage("folders", offset());
      focusList();
    });
  }

  function reviewPlan() {
    void run(() => execute("managed.plan", {}), () => {
      reviewedPlanId = undefined;
      showPage("plan");
      focusList();
    });
  }

  function watchMutation() {
    clearTimeout(mutationTimer);
    setMutation({ state: "pending" });
    void pollMutation(++mutationRevision, true);
  }

  function confirmPlan() {
    const reviewed = plan();
    if (!reviewed?.quarantineCount || busy() || loading() || error()) return;
    if (Date.parse(reviewed.expires) <= Date.now()) {
      setError("The plan expired. Go back and review a new plan.");
      return;
    }
    void run(() => execute("managed.apply", { planId: reviewed.planId }), watchMutation);
  }

  function restoreFolder() {
    const receipt = selectedReceipt();
    if (receipt) void run(() => execute("managed.restore", { receipt }), watchMutation);
  }

  function focusList() {
    queueMicrotask(() => list?.focus());
  }

  function select(index: number) {
    if (!rows().length) return;
    setHighlight(Math.max(0, Math.min(index, rows().length - 1)));
    list?.children[highlight()]?.scrollIntoView({ block: "nearest" });
  }

  function canPage(delta: number) {
    const next = offset() + delta * PAGE_SIZE;
    return !busy() && !loading() && next >= 0 && next < total();
  }

  function turnPage(delta: number) {
    if (canPage(delta)) showPage(section(), offset() + delta * PAGE_SIZE);
  }

  function onListWheel(event: WheelEvent) {
    if (!list || event.ctrlKey || event.shiftKey) return;
    if (event.deltaY > 0 && list.scrollTop + list.clientHeight >= list.scrollHeight - 1) turnPage(1);
    if (event.deltaY < 0 && list.scrollTop === 0) turnPage(-1);
  }

  function onListKey(event: KeyboardEvent) {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    switch (event.key) {
      case "ArrowUp": select(highlight() - 1); break;
      case "ArrowDown": select(highlight() + 1); break;
      case "Home": select(0); break;
      case "End": select(rows().length - 1); break;
      case "PageUp": turnPage(-1); break;
      case "PageDown": turnPage(1); break;
      case "Enter": openFolder(); break;
      default: return;
    }
    event.preventDefault();
    event.stopPropagation();
  }

  function showSection(target: "folders" | "quarantine") {
    showPage(target);
    focusList();
  }

  function openScanSection() {
    clearTimeout(pageTimer);
    setSection("scan");
    setLoading(false);
    setError("");
    setIntakeReport(undefined);
  }

  async function runScan() {
    const roots = scanRootsText()
      .split(/[\r\n,]+/)
      .map(item => item.trim())
      .filter(Boolean);
    if (roots.length === 0) {
      setError("Enter at least one local folder path to scan.");
      return;
    }
    setActing(true);
    setError("");
    setIntakeReport(undefined);
    try {
      const reply = await query({
        ManagedScan: {
          request: {
            roots,
            includeScratch: scanIncludeScratch(),
          },
        },
      });
      if (!("ManagedScan" in reply)) throw new Error("Helm did not return scan findings.");
      const result = reply.ManagedScan;
      setScanReport(result);
      const actions: Record<string, ManagedIntakeAction> = {};
      const checked: Record<string, boolean> = {};
      for (const cand of result.candidates) {
        actions[cand.path] = cand.recommendedAction;
        checked[cand.path] = cand.recommendedAction !== "skip";
      }
      setScanActions(actions);
      setScanChecked(checked);
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setActing(false);
    }
  }

  async function confirmIntake() {
    const report = scanReport();
    if (!report || busy()) return;
    const choices: ManagedIntakeChoice[] = report.candidates
      .filter(cand => scanChecked()[cand.path] && (scanActions()[cand.path] ?? cand.recommendedAction) !== "skip")
      .map(cand => ({
        path: cand.path,
        kind: cand.kind,
        tool: cand.tool ?? null,
        targetRoot: cand.targetRoot ?? null,
        action: scanActions()[cand.path] ?? cand.recommendedAction,
      }));
    if (choices.length === 0) {
      setError("Check at least one folder to move, link, or watch in place.");
      return;
    }
    setActing(true);
    setError("");
    try {
      const reply = await query({ ManagedIntake: { items: choices, dry_run: false } });
      if (!("ManagedIntake" in reply)) throw new Error("Helm did not return the Scan & Move outcome.");
      setIntakeReport(reply.ManagedIntake);
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setActing(false);
    }
  }

  onMount(() => {
    dialog?.showModal();
    if (props.initialSection === "scan") {
      openScanSection();
    } else {
      focusList();
      showPage(props.initialSection ?? "folders");
    }
    void pollMutation(++mutationRevision, false);
  });
  onCleanup(() => {
    disposed = true;
    ++pageRevision;
    ++mutationRevision;
    clearTimeout(pageTimer);
    clearTimeout(mutationTimer);
  });

  return (
    <dialog ref={dialog} class="shell-overlay managed-folders" data-testid="managed-folders"
      aria-labelledby="managed-folders-title" onClose={props.onClose}>
      <header class="shell-overlay__header">
        <h2 class="shell-overlay__title" id="managed-folders-title">Managed Folders</h2>
        <Show when={section() === "folders"}>
          <div class="managed-folders__groups" role="group" aria-label="Folder groups">
            <For each={GROUPS}>{([id, label]) =>
              <button type="button" class="shell-overlay__btn" aria-pressed={group() === id}
                data-testid={`managed-folders-group-${id}`} disabled={busy()}
                onClick={() => { setGroup(id); showSection("folders"); }}>
                {label}<Show when={counts()}> {counts()?.[id] ?? 0}</Show>
              </button>
            }</For>
          </div>
        </Show>
        <Show when={section() === "plan"}>
          <h3>Review Plan</h3>
          <Show when={plan()}>{reviewed =>
            <p class="shell-overlay__hint managed-folders__numbers" data-testid="managed-folders-plan-totals">
              {reviewed().quarantineCount} to set aside ({formatBytes(reviewed().bytes)}) · {reviewed().keepCount} to keep
              {" · "}{reviewed().reportOnlyCount} report only · Expires {dateTime(reviewed().expires)}
            </p>
          }</Show>
        </Show>
        <Show when={section() === "quarantine"}><h3>Quarantine</h3></Show>
        <Show when={section() === "scan"}><h3>Scan &amp; Move</h3></Show>
      </header>

      <div class="managed-folders__body">
        <Show when={section() === "scan"} fallback={
          <>
            <Show when={loading()}>
              <p class="shell-overlay__loading" role="status">
                {section() === "plan" ? "Preparing the plan…" : "Loading managed folders…"}
              </p>
            </Show>
            <Show when={!loading() && !error() && !rows().length}>
              <p class="shell-overlay__loading">{section() === "quarantine" ? "No folders to restore." : "No folders to show."}</p>
            </Show>
            <ul ref={list} class="shell-overlay__list managed-folders__list" role="listbox" tabIndex={0}
              aria-label={section() === "plan" ? "Planned folders" : section() === "quarantine" ? "Quarantined folders" : "Managed folders"}
              aria-activedescendant={rows().length ? `managed-folder-row-${highlight()}` : undefined}
              aria-busy={loading()} onKeyDown={onListKey} onWheel={onListWheel}>
              <For each={rows()}>{(row, index) =>
                <li id={`managed-folder-row-${index()}`} class="shell-overlay__row managed-folders__row"
                  classList={{ "shell-overlay__row--active": index() === highlight() }}
                  role="option" aria-selected={index() === highlight()}
                  onClick={() => { select(index()); focusList(); }}
                  onDblClick={() => { select(index()); openFolder(); }}>
                  <span class="managed-folders__path">{displayPath(row.path)}</span>
                  <span class="managed-folders__meta">{row.meta}</span>
                  <For each={row.reasons}>{reason => <span class="managed-folders__reason">{displayPathText(reason)}</span>}</For>
                </li>
              }</For>
            </ul>
          </>
        }>
          <div class="managed-folders__scan">
            <label for="managed-scan-roots" class="managed-folders__meta">Folders to scan (comma-separated)</label>
            <div class="managed-folders__groups">
              <input
                id="managed-scan-roots"
                data-testid="managed-scan-roots"
                class="shell-overlay__filter"
                value={scanRootsText()}
                placeholder="e.g. S:\Projects or /home/me/projects"
                onInput={event => setScanRootsText(event.currentTarget.value)}
                disabled={busy()}
              />
              <button
                type="button"
                class="shell-overlay__btn shell-overlay__btn--primary"
                data-testid="managed-scan-run"
                disabled={busy()}
                onClick={() => void runScan()}
              >Scan</button>
            </div>
            <label class="managed-folders__meta">
              <input
                type="checkbox"
                data-testid="managed-scan-scratch"
                checked={scanIncludeScratch()}
                onChange={event => setScanIncludeScratch(event.currentTarget.checked)}
                disabled={busy()}
              />
              {" "}Also include standalone tmp / scratch folders
            </label>

            <Show when={scanReport()}>{report => (
              <>
                <p class="shell-overlay__hint">
                  Found {report().candidates.length} {report().candidates.length === 1 ? "folder" : "folders"} ({formatBytes(report().totalBytes)}).
                  {report().incomplete && report().incompleteReason ? ` ${report().incompleteReason}` : ""}
                </p>
                <ul class="shell-overlay__list managed-folders__list" aria-label="Discovered folders">
                  <For each={report().candidates}>{cand => (
                    <li class="shell-overlay__row managed-folders__row" data-testid="managed-scan-row">
                      <div class="managed-folders__groups">
                        <input
                          type="checkbox"
                          data-testid="managed-scan-check"
                          checked={!!scanChecked()[cand.path]}
                          onChange={event => setScanChecked(prev => ({ ...prev, [cand.path]: event.currentTarget.checked }))}
                          disabled={busy()}
                        />
                        <span class="managed-folders__path">{displayPath(cand.path)}</span>
                        <select
                          class="shell-overlay__filter"
                          aria-label={`Action for ${cand.path}`}
                          value={scanActions()[cand.path] ?? cand.recommendedAction}
                          onChange={event => {
                            const next = event.currentTarget.value as ManagedIntakeAction;
                            setScanActions(prev => ({ ...prev, [cand.path]: next }));
                            setScanChecked(prev => ({ ...prev, [cand.path]: next !== "skip" }));
                          }}
                          disabled={busy()}
                        >
                          <option value="move">Move</option>
                          <option value="move_and_link">Move + link</option>
                          <option value="watch_in_place">Watch in place</option>
                          <option value="skip">Skip</option>
                        </select>
                      </div>
                      <span class="managed-folders__meta">
                        {[
                          cand.kind,
                          cand.tool,
                          cand.bytes != null ? formatBytes(cand.bytes) : "Size unknown",
                          cand.crossVolumeWarning ? "Different drive" : undefined,
                        ].filter(Boolean).join(" · ")}
                      </span>
                      <span class="managed-folders__reason">{displayPathText(cand.reason)}</span>
                    </li>
                  )}</For>
                </ul>
              </>
            )}</Show>

            <Show when={intakeReport()}>{result => {
              const items = () => result().items;
              const movedCount = () => items().filter(
                item => item.status === "moved" || item.status === "moved_and_linked",
              ).length;
              const watchedCount = () => items().filter(item => item.status === "watched_in_place").length;
              const failedItems = () => items().filter(item => item.status === "failed");
              return (
                <>
                  <Show when={failedItems().length > 0}>
                    <div class="shell-overlay__error managed-folders__messages" role="alert" data-testid="managed-intake-failures">
                      <p>
                        {movedCount() === 0 && watchedCount() === 0
                          ? `Scan & Move could not move any selected folders (${failedItems().length} failed).`
                          : `Scan & Move finished with ${failedItems().length} failed (${movedCount()} moved, ${formatBytes(result().movedBytes)} relocated, ${watchedCount()} watched).${movedCount() > 0 ? " Use Undo to restore moved folders." : ""}`}
                      </p>
                      <ul>
                        <For each={failedItems()}>{item => (
                          <li>
                            {displayPath(item.path)} — {displayPathText(item.reason ?? "Could not move folder.")}
                          </li>
                        )}</For>
                      </ul>
                    </div>
                  </Show>
                  <Show when={failedItems().length === 0}>
                    <p class="shell-overlay__hint managed-folders__messages" role="status" data-testid="managed-intake-status">
                      Scan &amp; Move finished ({movedCount()} moved, {formatBytes(result().movedBytes)} relocated, {watchedCount()} watched).
                      {movedCount() > 0 ? " Use Undo to restore moved folders." : ""}
                    </p>
                  </Show>
                </>
              );
            }}</Show>
          </div>
        </Show>
        <Show when={issues().length}>
          <details class="managed-folders__messages">
            <summary>{issues().length} report {issues().length === 1 ? "issue" : "issues"}</summary>
            <ul><For each={issues()}>{issue => <li>{displayPathText(issue)}</li>}</For></ul>
          </details>
        </Show>
        <Show when={error() || mutationError()}>
          <p class="shell-overlay__error managed-folders__messages" role="alert">{error() || mutationError()}</p>
        </Show>
        <Show when={mutationStatus(mutation())}>{status =>
          <p class="shell-overlay__hint managed-folders__messages" role="status">{status()}</p>
        }</Show>
        <Show when={skips().length}>
          <details class="managed-folders__messages">
            <summary>Why folders were skipped</summary>
            <ul><For each={skips()}>{row =>
              <li>{displayPath(row.path)} · {row.reasons.map(reason => displayPathText(reason)).join(" · ")}</li>
            }</For></ul>
          </details>
        </Show>
      </div>

      <footer class="shell-overlay__actions managed-folders__actions">
        <Show when={total() > 0}>
          <div class="managed-folders__pager managed-folders__numbers">
            <button type="button" class="shell-overlay__btn" aria-label="Previous page"
              disabled={!canPage(-1)} onClick={() => { turnPage(-1); focusList(); }}>Previous</button>
            <span>{offset() + 1}–{offset() + rows().length} of {total()}</span>
            <button type="button" class="shell-overlay__btn" aria-label="Next page"
              disabled={!canPage(1)} onClick={() => { turnPage(1); focusList(); }}>Next</button>
          </div>
        </Show>
        <Switch>
          <Match when={section() === "folders"}>
            <button type="button" class="shell-overlay__btn" disabled={!selectedFolder() || busy()}
              data-testid="managed-folders-open" onClick={openFolder}>Open</button>
            <button type="button" class="shell-overlay__btn" disabled={!selectedFolder() || busy()}
              data-testid="managed-folders-keep" onClick={changeKeep}>
              {selectedFolder()?.pins.includes("user") ? "Release folder" : "Keep folder"}
            </button>
            <button type="button" class="shell-overlay__btn" disabled={busy()}
              data-testid="managed-folders-review" onClick={reviewPlan}>Review Plan</button>
            <button type="button" class="shell-overlay__btn" disabled={busy()}
              data-testid="managed-tab-scan" onClick={openScanSection}>Scan &amp; Move</button>
            <button type="button" class="shell-overlay__btn" disabled={busy()}
              data-testid="managed-folders-quarantine" onClick={() => showSection("quarantine")}>Quarantine</button>
          </Match>
          <Match when={section() === "scan"}>
            <button type="button" class="shell-overlay__btn" disabled={busy()}
              onClick={() => showSection("folders")}>Back to Folders</button>
            <button type="button" class="shell-overlay__btn shell-overlay__btn--primary"
              data-testid="managed-intake-confirm"
              disabled={busy() || !(scanReport()?.candidates.length)}
              onClick={() => void confirmIntake()}>Confirm &amp; Move</button>
          </Match>
          <Match when={section() === "plan"}>
            <button type="button" class="shell-overlay__btn" disabled={busy()}
              onClick={() => showSection("folders")}>Back to Folders</button>
            <button type="button" class="shell-overlay__btn shell-overlay__btn--primary"
              disabled={!plan()?.quarantineCount || busy() || loading() || !!error()}
              data-testid="managed-folders-confirm" onClick={confirmPlan}>Confirm Set Aside</button>
          </Match>
          <Match when={section() === "quarantine"}>
            <button type="button" class="shell-overlay__btn" disabled={busy()}
              onClick={() => showSection("folders")}>Back to Folders</button>
            <button type="button" class="shell-overlay__btn shell-overlay__btn--primary"
              disabled={!selectedReceipt() || busy()} data-testid="managed-folders-restore" onClick={restoreFolder}>Restore</button>
          </Match>
        </Switch>
        <button type="button" class="shell-overlay__btn" disabled={busy() || section() === "plan" || section() === "scan" || loading()}
          onClick={() => { showPage(section(), offset(), true); focusList(); }}>Refresh</button>
        <button type="button" class="shell-overlay__btn" data-testid="managed-folders-operations"
          onClick={() => { const result = mutation(); props.onOperations(result.state === "restored" ? result.job ?? undefined : undefined); }}>
          Operations
        </button>
        <button type="button" class="shell-overlay__btn" onClick={props.onClose}>Close</button>
      </footer>
    </dialog>
  );
}
