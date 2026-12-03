import { createSignal, For, Match, onCleanup, onMount, Show, Switch } from "solid-js";
import { query } from "../api";
import { coreCommands } from "../coreCommandGateway";
import type { GitChangesPage } from "../generated/api";

const PAGE_SIZE = 25;

export function GitChangesOverlay(props: { onClose: () => void; onJump: () => void }) {
  const [offset, setOffset] = createSignal(0);
  const [page, setPage] = createSignal<GitChangesPage>("Pending");
  const [error, setError] = createSignal("");
  const [busy, setBusy] = createSignal(false);
  let dialog: HTMLDialogElement | undefined;
  let revision = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;

  async function load(start: number, version: number) {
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
      setPage(current);
      if (current === "Pending" || readyPage?.refreshing) {
        timer = setTimeout(() => void load(start, version), 100);
      }
    } catch (failure) {
      if (version === revision) setError(String(failure));
    }
  }

  function showPage(start: number) {
    clearTimeout(timer);
    setOffset(start);
    setError("");
    setPage("Pending");
    void load(start, ++revision);
  }

  async function refresh() {
    setBusy(true);
    clearTimeout(timer);
    ++revision;
    try {
      await coreCommands.dispatch("RefreshGitChanges");
      await load(offset(), revision);
    } catch (failure) {
      setError(String(failure));
    } finally {
      setBusy(false);
    }
  }

  async function jump(generation: number, index: number) {
    setBusy(true);
    try {
      await coreCommands.dispatch({ JumpGitChange: { generation, index } });
      props.onJump();
      dialog?.close();
    } catch (failure) {
      setError(String(failure));
    } finally {
      setBusy(false);
    }
  }

  const ready = () => {
    const current = page();
    return typeof current === "object" && "Ready" in current ? current.Ready : undefined;
  };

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
            <p>{result().branch ?? "Unknown branch"} · {result().total} changes</p>
            <Show when={result().total === 0}>
              <p>{result().refreshing || result().error ? "The previous scan found no changes." : "Worktree is clean."}</p>
            </Show>
            <Show when={result().rows.length > 0}>
              <table style={{ width: "100%", "overflow-wrap": "anywhere" }}>
                <thead><tr><th>Staged</th><th>Unstaged</th><th>Path</th></tr></thead>
                <tbody><For each={result().rows}>{(row, index) => (
                  <tr>
                    <td>{row.staged}</td><td>{row.unstaged}</td>
                    <td>
                      <button type="button" disabled={busy()}
                        onClick={() => void jump(result().generation, offset() + index())}>
                        {row.original ? row.original + " → " : ""}{row.path}
                      </button>
                      {row.conflict ? " (conflict)" : ""}
                    </td>
                  </tr>
                )}</For></tbody>
              </table>
            </Show>
            <button type="button" disabled={offset() === 0 || busy()} onClick={() => showPage(offset() - PAGE_SIZE)}>Previous</button>
            <button type="button" disabled={offset() + PAGE_SIZE >= result().total || busy()} onClick={() => showPage(offset() + PAGE_SIZE)}>Next</button>
          </>}</Match>
        </Switch>
        <Show when={error()}>{message => <p role="alert">{message()}</p>}</Show>
      </div>
      <div class="shell-overlay__actions">
        <button type="button" class="shell-overlay__btn" disabled={busy()} onClick={() => void refresh()}>Refresh</button>
        <button type="button" class="shell-overlay__btn" onClick={() => dialog?.close()}>Close</button>
      </div>
    </dialog>
  );
}
