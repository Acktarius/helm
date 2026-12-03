import { createSignal, For, Match, onCleanup, onMount, Show, Switch } from "solid-js";
import { query } from "../api";
import { coreCommands } from "../coreCommandGateway";
import type { GitChangesPage } from "../generated/api";

const PAGE_SIZE = 25;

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
      if (current !== "Pending") setDisplayed({ offset: start, page: current });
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

  const refreshing = () => action() === "refresh" || scanPending() || !!ready()?.refreshing;

  onMount(() => {
    dialog?.showModal();
    showPage(0);
  });
  onCleanup(() => {
    ++revision;
    clearTimeout(timer);
  });

  return (
    <dialog ref={dialog} class="shell-overlay" aria-label="Git Changes" onClose={props.onClose}>
      <header class="shell-overlay__header">
        <h2 class="shell-overlay__title">Git Changes</h2>
      </header>
      <div class="shell-overlay__body">
        <Switch>
          <Match when={page() === "Pending"}><p role="status">Scanning worktree...</p></Match>
          <Match when={page() === "Disabled"}><p>Git integration is disabled.</p></Match>
          <Match when={page() === "Closed"}><p>Open Git Changes to select a worktree.</p></Match>
          <Match when={(() => {
            const current = page();
            return typeof current === "object" && "Unavailable" in current ? current.Unavailable : undefined;
          })()}>{message => <p>Git status unavailable. {message()}</p>}</Match>
          <Match when={ready()}>{result => <>
            <Show when={refreshing()}>
              <p role="status">Refreshing. Showing the previous scan.</p>
            </Show>
            <Show when={loading() && !refreshing()}><p role="status">Loading changes...</p></Show>
            <Show when={!error() && !refreshing() && result().error}>{failure =>
              <p role="alert">Refresh failed. Showing the previous scan. {failure()}</p>
            }</Show>
            <p>{result().branch ?? "Unknown branch"} · {result().total} changes</p>
            <Show when={result().total === 0}>
              <p>{refreshing() || loading() || result().error || error() ? "The previous scan found no changes." : "Worktree is clean."}</p>
            </Show>
            <Show when={result().rows.length > 0}>
              <table style={{ width: "100%", "overflow-wrap": "anywhere" }}>
                <thead><tr><th>Staged</th><th>Unstaged</th><th>Path</th></tr></thead>
                <tbody><For each={result().rows}>{(row, index) => (
                  <tr>
                    <td>{row.staged}</td><td>{row.unstaged}</td>
                    <td>
                      <button type="button" disabled={busy() || loading() || scanPending() || !!error() ||
                          result().refreshing || !!result().error || result().generation === 0 || !row.can_jump}
                        onClick={() => void jump(result().generation, offset() + index())}>
                        {row.original ? row.original + " → " : ""}{row.path}
                      </button>
                      {row.conflict ? " (conflict)" : ""}
                    </td>
                  </tr>
                )}</For></tbody>
              </table>
            </Show>
            <button type="button" disabled={offset() === 0 || busy() || loading()} onClick={() => showPage(offset() - PAGE_SIZE)}>Previous</button>
            <button type="button" disabled={offset() + PAGE_SIZE >= result().total || busy() || loading()} onClick={() => showPage(offset() + PAGE_SIZE)}>Next</button>
          </>}</Match>
        </Switch>
        <Show when={error()}>{message =>
          <p role="alert">{message()}{ready() ? " Showing the previous page." : ""}</p>
        }</Show>
      </div>
      <div class="shell-overlay__actions">
        <button type="button" class="shell-overlay__btn" disabled={busy() || loading()} onClick={() => void refresh()}>Refresh</button>
        <button type="button" class="shell-overlay__btn" onClick={() => dialog?.close()}>Close</button>
      </div>
    </dialog>
  );
}
