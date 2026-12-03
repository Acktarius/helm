import { createSignal, For, Match, onCleanup, onMount, Show, Switch } from "solid-js";
import { query } from "../api";
import { coreCommands } from "../coreCommandGateway";
import type { SvnChangeRow, SvnChangesPage, SvnServerCheckState } from "../generated/api";
import { Glyph } from "./Glyph";

const PAGE_SIZE = 25;

const STATUS: Record<string, readonly [string, string]> = {
  none: [" ", "No change"],
  normal: [" ", "No change"],
  modified: ["M", "Modified"],
  added: ["A", "Added"],
  deleted: ["D", "Scheduled for deletion"],
  replaced: ["R", "Replaced"],
  conflicted: ["C", "Conflicted"],
  missing: ["!", "Missing"],
  incomplete: ["!", "Incomplete"],
  unversioned: ["?", "Unversioned"],
  obstructed: ["~", "Obstructed"],
  external: ["X", "External"],
  ignored: ["I", "Ignored"],
};

function status(state: string): readonly [string, string] {
  return STATUS[state] ?? [state, state];
}

function rowDetails(row: SvnChangeRow, checked: boolean): string[] {
  const details = [];
  if (row.external && row.content !== "external") details.push("X External");
  if (row.switched) details.push("Switched");
  if (row.local_lock) details.push("K Local lock");
  if (checked && row.out_of_date) details.push("* Out of date");
  if (checked && row.server_lock_owner) details.push(`Lock owner: ${row.server_lock_owner}`);
  if (row.external_root) details.push(`External root: ${row.external_root}`);
  return details;
}

function serverStatus(state: SvnServerCheckState): string {
  if (state === "NotRun") return "Server: not checked";
  if (state === "Running") return "Checking server...";
  if ("Done" in state) return `Server checked at ${new Date(state.Done.checked_at * 1000).toISOString()}`;
  if ("AuthenticationFailed" in state) return `Server authentication failed. ${state.AuthenticationFailed}`;
  const failure = "MissingExecutable" in state ? state.MissingExecutable : state.Failed;
  return `Server check failed. ${failure}`;
}

export function SvnChangesOverlay(props: { onClose: () => void; onJump: () => void }) {
  const [displayed, setDisplayed] = createSignal<{ offset: number; page: SvnChangesPage }>({
    offset: 0, page: "Pending",
  });
  const offset = () => displayed().offset;
  const page = () => displayed().page;
  const [loading, setLoading] = createSignal(false);
  const [scanPending, setScanPending] = createSignal(false);
  const [error, setError] = createSignal("");
  const [action, setAction] = createSignal<"refresh" | "check" | "jump">();
  const [highlight, setHighlight] = createSignal(0);
  const busy = () => action() !== undefined;
  let dialog: HTMLDialogElement | undefined;
  let revision = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;

  async function load(start: number, version: number) {
    setLoading(true);
    try {
      const result = await query({ SvnChanges: { offset: start, limit: PAGE_SIZE } });
      if (version !== revision || typeof result !== "object" || !("SvnChanges" in result)) return;
      const current = result.SvnChanges;
      const readyPage = typeof current === "object" && "Ready" in current ? current.Ready : undefined;
      if (readyPage && !readyPage.refreshing && start >= readyPage.total) {
        const lastOffset = Math.floor(Math.max(0, readyPage.total - 1) / PAGE_SIZE) * PAGE_SIZE;
        if (lastOffset !== start) {
          showPage(lastOffset);
          return;
        }
      }
      setError("");
      setScanPending(current === "Pending");
      if (current !== "Pending") {
        if (start !== offset()) setHighlight(0);
        setDisplayed({ offset: start, page: current });
      }
      if (current === "Pending" || readyPage?.refreshing) {
        timer = setTimeout(() => void load(start, version), 100);
      }
    } catch (failure) {
      if (version === revision) setError(String(failure));
    } finally {
      if (version === revision) setLoading(false);
    }
  }

  function showPage(start: number) {
    clearTimeout(timer);
    setError("");
    void load(start, ++revision);
  }

  async function rescan(kind: "refresh" | "check") {
    setAction(kind);
    setError("");
    clearTimeout(timer);
    const version = ++revision;
    try {
      await coreCommands.dispatch(kind === "refresh" ? "RefreshSvnChanges" : "CheckSvnServer");
      if (version === revision) await load(offset(), version);
    } catch (failure) {
      if (version === revision) setError(String(failure));
    } finally {
      setAction(undefined);
    }
  }

  async function jump(generation: number, index: number) {
    setAction("jump");
    try {
      await coreCommands.dispatch({ JumpSvnChange: { generation, index } });
      props.onJump();
      dialog?.close();
    } catch (failure) {
      setError(String(failure));
    } finally {
      setAction(undefined);
    }
  }

  const ready = () => {
    const current = page();
    return typeof current === "object" && "Ready" in current ? current.Ready : undefined;
  };
  const unavailable = () => {
    const current = page();
    return typeof current === "object" && "Unavailable" in current ? current.Unavailable : undefined;
  };
  const checking = () => action() === "check" || ready()?.server_check === "Running";
  const refreshing = () => action() === "refresh" || scanPending() || (!!ready()?.refreshing && !checking());
  const rows = () => ready()?.rows ?? [];
  const active = () => Math.max(0, Math.min(highlight(), rows().length - 1));
  const total = () => ready()?.total ?? 0;
  const canPrevious = () => offset() > 0 && !busy() && !loading();
  const canNext = () => !!ready() && offset() + PAGE_SIZE < total() && !busy() && !loading();
  const canRefresh = () => !busy() && !loading();

  function blocked(row: SvnChangeRow): string | undefined {
    const current = ready();
    if (!row.can_jump) return "This path cannot be opened.";
    if (!current || busy() || loading() || scanPending() || error() || current.refreshing
      || current.error || current.generation === 0) return "Wait for a successful scan.";
    return undefined;
  }

  function open(index: number) {
    const row = rows()[index];
    const current = ready();
    if (!row || !current || blocked(row)) return;
    void jump(current.generation, offset() + index);
  }

  function move(index: number) {
    setHighlight(Math.max(0, Math.min(index, rows().length - 1)));
    document.getElementById(`svn-change-row-${active()}`)?.scrollIntoView({ block: "nearest" });
  }

  function onKeyDown(event: KeyboardEvent) {
    if (event.target instanceof HTMLButtonElement && (event.key === "Enter" || event.key === " ")) return;
    const step: Record<string, () => void> = {
      ArrowDown: () => move(active() + 1),
      ArrowUp: () => move(active() - 1),
      Home: () => move(0),
      End: () => move(rows().length - 1),
      PageDown: () => { if (canNext()) showPage(offset() + PAGE_SIZE); },
      PageUp: () => { if (canPrevious()) showPage(offset() - PAGE_SIZE); },
      Enter: () => open(active()),
    };
    const handler = event.ctrlKey && event.key.toLowerCase() === "r"
      ? () => { if (canRefresh()) void rescan("refresh"); }
      : event.ctrlKey || event.altKey ? undefined : step[event.key];
    if (!handler) return;
    event.preventDefault();
    event.stopPropagation();
    handler();
  }

  function focusList(list: HTMLUListElement) {
    queueMicrotask(() => {
      const focused = document.activeElement;
      if (list.isConnected && (focused == null || focused === document.body || focused === dialog)) list.focus();
    });
  }

  onMount(() => {
    dialog?.showModal();
    dialog?.focus();
    showPage(0);
  });
  onCleanup(() => {
    ++revision;
    clearTimeout(timer);
  });

  return (
    <dialog ref={dialog} class="shell-overlay git-changes svn-changes" data-testid="svn-changes"
      tabIndex={-1} aria-label="SVN Changes" onClose={props.onClose} onKeyDown={onKeyDown}>
      <header class="shell-overlay__header">
        <h2 class="shell-overlay__title">SVN Changes</h2>
        <p class="shell-overlay__hint">
          The whole working copy, including files outside this folder. Enter opens the highlighted
          file, Ctrl+R refreshes.
        </p>
      </header>
      <div class="shell-overlay__body git-changes__body">
        <Switch>
          <Match when={page() === "Pending"}>
            <p class="shell-overlay__loading" role="status">Scanning the working copy…</p>
          </Match>
          <Match when={page() === "Disabled"}>
            <p class="shell-overlay__loading" data-testid="svn-changes-disabled">
              SVN integration is off. Turn it on in Settings → Version control.
            </p>
          </Match>
          <Match when={page() === "Closed"}>
            <p class="shell-overlay__loading">Open SVN Changes from a folder inside an SVN working copy.</p>
          </Match>
          <Match when={unavailable()}>{message =>
            <div class="git-changes__notice" data-testid="svn-changes-unavailable">
              <Glyph name="warning" class="git-changes__notice-icon" />
              <p class="git-changes__notice-text"><strong>SVN status is unavailable.</strong> {message()}</p>
            </div>
          }</Match>
          <Match when={ready()}>{result => <>
            <div class="svn-changes__metadata">
              <p>Working copy: {result().working_copy_root}</p>
              <p>Repository: {result().repository_url}</p>
              <p>Revisions {result().revision_range.join("–")} · {result().total} changes</p>
            </div>
            <Show when={result().partial}>
              <div class="git-changes__notice">
                <Glyph name="warning" class="git-changes__notice-icon" />
                <p class="git-changes__notice-text"><strong>Partial coverage.</strong> Some paths could not be checked.</p>
              </div>
            </Show>
            <p class="git-changes__status" role={checking() ? "status" : undefined}>
              {serverStatus(checking() ? "Running" : result().server_check)}
            </p>
            <Show when={result().previous_server_check_at != null}>
              <p class="git-changes__status">
                Last successful server check: {new Date((result().previous_server_check_at ?? 0) * 1000).toISOString()}
              </p>
            </Show>
            <Show when={refreshing()}>
              <p class="git-changes__status" role="status">
                <Glyph name="arrowClockwise" class="git-changes__status-icon" />
                Refreshing. Showing the previous scan.
              </p>
            </Show>
            <Show when={loading() && !refreshing() && !checking()}>
              <p class="git-changes__status" role="status">Loading changes…</p>
            </Show>
            <Show when={!error() && !refreshing() && result().error}>{failure =>
              <p class="shell-overlay__error" role="alert">Refresh failed. Showing the previous scan. {failure()}</p>
            }</Show>
            <Show when={result().total === 0}>
              <p class="git-changes__clean" data-testid="svn-changes-clean">
                <Glyph name="checkCircle" class="git-changes__clean-icon" />
                {refreshing() || loading() || result().error || error()
                  ? "The previous scan found no changes." : "Working copy is clean."}
              </p>
            </Show>
            <Show when={result().rows.length > 0}>
              <div class="git-changes__columns" aria-hidden="true">
                <span>Content</span><span>Properties</span><span>File</span>
              </div>
              <ul ref={focusList} class="shell-overlay__list git-changes__list"
                data-testid="svn-changes-list" role="listbox" tabIndex={0} aria-label="Changed paths"
                aria-activedescendant={`svn-change-row-${active()}`}>
                <For each={result().rows}>{(row, index) => {
                  const cut = row.path.lastIndexOf("/") + 1;
                  const columns = [["Content", status(row.content)], ["Properties", status(row.properties)]] as const;
                  const details = () => rowDetails(row, !refreshing());
                  const label = () => `${row.path}. ${[
                    ...columns.map(([side, [, word]]) => `${side}: ${word}`),
                    ...(row.tree_conflicted ? ["Tree conflict"] : []),
                    ...details(),
                  ].join(", ")}`;
                  return (
                    <li id={`svn-change-row-${index()}`} data-testid={`svn-change-row-${index()}`}
                      class="shell-overlay__row git-changes__row"
                      classList={{ "shell-overlay__row--active": index() === active() }}
                      role="option" aria-selected={index() === active()}
                      aria-disabled={blocked(row) ? "true" : undefined} aria-label={label()}
                      title={blocked(row) ?? "Open in its pane"}
                      onClick={() => { setHighlight(index()); open(index()); }}>
                      <For each={columns}>{([side, [marker, word]]) =>
                        <span class="git-changes__marker" classList={{
                          "git-changes__marker--none": marker === " ",
                          "git-changes__marker--deleted": marker === "D" || marker === "!",
                        }} title={`${side}: ${word}`}>{marker}</span>
                      }</For>
                      <span class="git-changes__path">
                        <span class="git-changes__name">{row.path.slice(cut)}</span>
                        <span class="git-changes__folder">{row.path.slice(0, cut)}</span>
                      </span>
                      <Show when={row.tree_conflicted}>
                        <span class="git-changes__conflict">Tree conflict</span>
                      </Show>
                      <Show when={details().length > 0}>
                        <span class="svn-changes__details">{details().join(" · ")}</span>
                      </Show>
                    </li>
                  );
                }}</For>
              </ul>
            </Show>
          </>}</Match>
        </Switch>
        <Show when={error()}>{message =>
          <p class="shell-overlay__error" role="alert">{message()}{ready() ? " Showing the previous page." : ""}</p>
        }</Show>
      </div>
      <div class="shell-overlay__actions git-changes__actions">
        <Show when={ready() && total() > 0}>
          <div class="git-changes__pager">
            <button type="button" class="shell-overlay__btn" aria-label="Previous page" title="Previous page (PageUp)"
              data-testid="svn-changes-previous" disabled={!canPrevious()}
              onClick={() => showPage(offset() - PAGE_SIZE)}>Previous</button>
            <span class="git-changes__range" data-testid="svn-changes-range">
              {offset() + 1}–{Math.min(offset() + rows().length, total())} of {total()}
            </span>
            <button type="button" class="shell-overlay__btn" aria-label="Next page" title="Next page (PageDown)"
              data-testid="svn-changes-next" disabled={!canNext()}
              onClick={() => showPage(offset() + PAGE_SIZE)}>Next</button>
          </div>
        </Show>
        <button type="button" class="shell-overlay__btn" title="Refresh (Ctrl+R)" data-testid="svn-changes-refresh"
          disabled={!canRefresh()} onClick={() => void rescan("refresh")}>Refresh</button>
        <button type="button" class="shell-overlay__btn" data-testid="svn-changes-check"
          disabled={!ready() || busy() || loading() || refreshing() || checking()}
          onClick={() => void rescan("check")}>Check server</button>
        <button type="button" class="shell-overlay__btn shell-overlay__btn--primary" data-testid="svn-changes-close"
          onClick={() => dialog?.close()}>Close</button>
      </div>
    </dialog>
  );
}
