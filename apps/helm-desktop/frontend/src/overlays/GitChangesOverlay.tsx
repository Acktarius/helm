/**
 * Git Changes: the whole worktree's status as a keyboard-first list.
 *
 * ↑/↓ Home/End move, Enter opens the highlighted file in the pane that opened
 * the view, PageUp/PageDown change page, Ctrl+R refreshes, Esc closes. Paging
 * keeps the last good page painted; rows cannot be opened while a page,
 * refresh or failed scan makes their generation untrustworthy.
 */
import { createSignal, For, Match, onCleanup, onMount, Show, Switch } from "solid-js";
import { query } from "../api";
import { coreCommands } from "../coreCommandGateway";
import type { GitChangeRow, GitChangesPage } from "../generated/api";
import { Glyph } from "./Glyph";

const PAGE_SIZE = 25;

/** Git porcelain v2 status letters, in words. `.` means no change on that side. */
const MARKER_WORDS: Record<string, string> = {
  M: "Modified", T: "Type changed", A: "Added", D: "Deleted", R: "Renamed",
  C: "Copied", U: "Unmerged", "?": "Untracked", "!": "Ignored",
};

export function markerLabel(side: "Staged" | "Unstaged", marker: string): string {
  return marker === "." ? `${side}: no change` : `${side}: ${MARKER_WORDS[marker] ?? marker}`;
}

/** What a screen reader says for a row: path, both sides in words, conflict. */
export function rowLabel(row: GitChangeRow): string {
  const renamed = row.original ? `, renamed from ${row.original}` : "";
  const conflict = row.conflict ? ", conflict" : "";
  return `${row.path}${renamed}. ${markerLabel("Staged", row.staged)}, ${markerLabel("Unstaged", row.unstaged)}${conflict}`;
}

/** `src/app/main.rs` → name `main.rs`, folder `src/app/`. */
function splitPath(path: string): { name: string; folder: string } {
  const cut = path.lastIndexOf("/") + 1;
  return { name: path.slice(cut), folder: path.slice(0, cut) };
}

export function GitChangesOverlay(props: { onClose: () => void; onJump: () => void }) {
  const [displayed, setDisplayed] = createSignal<{ offset: number; page: GitChangesPage }>({
    offset: 0, page: "Pending",
  });
  const offset = () => displayed().offset;
  const page = () => displayed().page;
  const [loading, setLoading] = createSignal(false);
  const [scanPending, setScanPending] = createSignal(false);
  const [error, setError] = createSignal("");
  const [action, setAction] = createSignal<"refresh" | "jump">();
  const [highlight, setHighlight] = createSignal(0);
  const busy = () => action() !== undefined;
  let dialog: HTMLDialogElement | undefined;
  let revision = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;

  async function load(start: number, version: number) {
    setLoading(true);
    try {
      const result = await query({ GitChanges: { offset: start, limit: PAGE_SIZE } });
      if (version !== revision || typeof result !== "object" || !("GitChanges" in result)) return;
      const current = result.GitChanges;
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

  async function refresh() {
    setAction("refresh");
    setError("");
    clearTimeout(timer);
    const version = ++revision;
    try {
      await coreCommands.dispatch("RefreshGitChanges");
      if (version === revision) await load(offset(), version);
    } catch (failure) {
      setError(String(failure));
    } finally {
      setAction(undefined);
    }
  }

  async function jump(generation: number, index: number) {
    setAction("jump");
    try {
      await coreCommands.dispatch({ JumpGitChange: { generation, index } });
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

  const refreshing = () => action() === "refresh" || scanPending() || !!ready()?.refreshing;
  const rows = () => ready()?.rows ?? [];
  /** Highlight clamped to the rows on screen; a refresh can shorten the page. */
  const active = () => Math.max(0, Math.min(highlight(), rows().length - 1));
  const total = () => ready()?.total ?? 0;
  const canPrevious = () => offset() > 0 && !busy() && !loading();
  const canNext = () => !!ready() && offset() + PAGE_SIZE < total() && !busy() && !loading();
  const canRefresh = () => !busy() && !loading();

  /** Why a row cannot be opened right now, or undefined when it can. */
  function blocked(row: GitChangeRow): string | undefined {
    const current = ready();
    if (!row.can_jump) return "This name cannot be opened on this system.";
    if (!current || busy() || loading() || scanPending() || error() || current.refreshing
      || current.error || current.generation === 0) return "Wait for the scan to finish.";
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
    document.getElementById(`git-change-row-${active()}`)?.scrollIntoView({ block: "nearest" });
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
      ? () => { if (canRefresh()) void refresh(); }
      : event.ctrlKey || event.altKey ? undefined : step[event.key];
    if (!handler) return;
    // Ctrl+R would otherwise reload the webview.
    event.preventDefault();
    event.stopPropagation();
    handler();
  }

  function focusList(list: HTMLUListElement) {
    queueMicrotask(() => {
      const active = document.activeElement;
      if (list.isConnected && (active == null || active === document.body || active === dialog)) list.focus();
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
    <dialog
      ref={dialog}
      class="shell-overlay git-changes"
      data-testid="git-changes"
      tabIndex={-1}
      aria-label="Git Changes"
      onClose={props.onClose}
      onKeyDown={onKeyDown}
    >
      <header class="shell-overlay__header">
        <div class="git-changes__title-row">
          <h2 class="shell-overlay__title">Git Changes</h2>
          <Show when={ready()}>
            {result => (
              <span class="git-changes__branch" data-testid="git-changes-branch" title="Current branch">
                <Glyph name="gitBranch" class="git-changes__branch-icon" />
                {result().branch ?? "Detached or unknown branch"}
              </span>
            )}
          </Show>
        </div>
        <p class="shell-overlay__hint">
          The whole worktree, including files outside this folder. Enter opens the highlighted
          file, Ctrl+R refreshes.
        </p>
      </header>
      <div class="shell-overlay__body git-changes__body">
        <Switch>
          <Match when={page() === "Pending"}>
            <p class="shell-overlay__loading" role="status">Scanning the worktree…</p>
          </Match>
          <Match when={page() === "Disabled"}>
            <p class="shell-overlay__loading" data-testid="git-changes-disabled">
              Git integration is off. Turn it on in Settings → General → Version control.
            </p>
          </Match>
          <Match when={page() === "Closed"}>
            <p class="shell-overlay__loading">Open Git Changes from a folder inside a Git worktree.</p>
          </Match>
          <Match when={unavailable()}>
            {message => (
              <div class="git-changes__notice" data-testid="git-changes-unavailable">
                <Glyph name="warning" class="git-changes__notice-icon" />
                <p class="git-changes__notice-text">
                  <strong>Git status is unavailable.</strong> {message()}
                </p>
              </div>
            )}
          </Match>
          <Match when={ready()}>{result => <>
            <Show when={refreshing()}>
              <p class="git-changes__status" role="status">
                <Glyph name="arrowClockwise" class="git-changes__status-icon" />
                Refreshing. Showing the previous scan.
              </p>
            </Show>
            <Show when={loading() && !refreshing()}>
              <p class="git-changes__status" role="status">Loading changes…</p>
            </Show>
            <Show when={!error() && !refreshing() && result().error}>{failure =>
              <p class="shell-overlay__error" role="alert">Refresh failed. Showing the previous scan. {failure()}</p>
            }</Show>
            <Show
              when={result().rows.length > 0}
              fallback={
                <Show when={result().total === 0}>
                  <p class="git-changes__clean" data-testid="git-changes-clean">
                    <Glyph name="checkCircle" class="git-changes__clean-icon" />
                    {refreshing() || loading() || result().error || error()
                      ? "The previous scan found no changes."
                      : "Working tree is clean."}
                  </p>
                </Show>
              }
            >
              <div class="git-changes__columns" aria-hidden="true">
                <span title="Staged in the index">Staged</span>
                <span title="Changed in the working tree">Unstaged</span>
                <span>File</span>
              </div>
              <ul
                ref={focusList}
                class="shell-overlay__list git-changes__list"
                data-testid="git-changes-list"
                role="listbox"
                tabIndex={0}
                aria-label="Changed files"
                aria-activedescendant={rows().length > 0 ? `git-change-row-${active()}` : undefined}
              >
                <For each={result().rows}>{(row, index) => {
                  const path = splitPath(row.path);
                  return (
                    <li
                      id={`git-change-row-${index()}`}
                      class="shell-overlay__row git-changes__row"
                      classList={{ "shell-overlay__row--active": index() === active() }}
                      role="option"
                      aria-selected={index() === active()}
                      aria-disabled={blocked(row) ? "true" : undefined}
                      aria-label={rowLabel(row)}
                      title={blocked(row) ?? "Open in its pane"}
                      data-testid={`git-change-row-${index()}`}
                      onClick={() => { setHighlight(index()); open(index()); }}
                    >
                      <For each={[["Staged", row.staged], ["Unstaged", row.unstaged]] as const}>
                        {([side, marker]) => (
                          <span
                            class="git-changes__marker"
                            classList={{
                              "git-changes__marker--none": marker === ".",
                              "git-changes__marker--staged": side === "Staged" && !".?!".includes(marker),
                              "git-changes__marker--deleted": marker === "D",
                            }}
                            title={markerLabel(side, marker)}
                          >{marker === "." ? "·" : marker}</span>
                        )}
                      </For>
                      <span class="git-changes__path">
                        <span class="git-changes__name">{path.name}</span>
                        <span class="git-changes__folder">{path.folder}</span>
                        <Show when={row.original}>
                          {original => <span class="git-changes__folder">← {original()}</span>}
                        </Show>
                      </span>
                      <Show when={row.conflict}>
                        <span class="git-changes__conflict">Conflict</span>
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
              data-testid="git-changes-previous" disabled={!canPrevious()}
              onClick={() => showPage(offset() - PAGE_SIZE)}>Previous</button>
            <span class="git-changes__range" data-testid="git-changes-range">
              {offset() + 1}–{Math.min(offset() + rows().length, total())} of {total()}
            </span>
            <button type="button" class="shell-overlay__btn" aria-label="Next page" title="Next page (PageDown)"
              data-testid="git-changes-next" disabled={!canNext()}
              onClick={() => showPage(offset() + PAGE_SIZE)}>Next</button>
          </div>
        </Show>
        <button type="button" class="shell-overlay__btn" title="Refresh (Ctrl+R)" data-testid="git-changes-refresh"
          disabled={!canRefresh()} onClick={() => void refresh()}>Refresh</button>
        <button type="button" class="shell-overlay__btn shell-overlay__btn--primary" data-testid="git-changes-close"
          onClick={() => dialog?.close()}>Close</button>
      </div>
    </dialog>
  );
}
