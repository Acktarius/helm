import { createSignal, For, Match, onCleanup, onMount, Show, Switch } from "solid-js";
import { query } from "../api";
import { coreCommands } from "../coreCommandGateway";
import type { SvnChangeRow, SvnChangesPage, SvnServerCheckState } from "../generated/api";

const PAGE_SIZE = 25;

function marker(state: string): string {
  switch (state) {
    case "none":
    case "normal": return " ";
    case "modified": return "M";
    case "added": return "A";
    case "deleted": return "D";
    case "replaced": return "R";
    case "conflicted": return "C";
    case "missing":
    case "incomplete": return "!";
    case "unversioned": return "?";
    case "obstructed": return "~";
    case "external": return "X";
    case "ignored": return "I";
    default: return state;
  }
}

function rowDetails(row: SvnChangeRow, checked: boolean): string {
  const details = [];
  if (row.external && row.content !== "external") details.push("X");
  if (row.tree_conflicted) details.push("tree conflict");
  if (row.switched) details.push("switched");
  if (row.local_lock) details.push("K");
  if (checked && row.out_of_date) details.push("*");
  if (checked && row.server_lock_owner) details.push(`Lock owner: ${row.server_lock_owner}`);
  if (row.external_root) details.push(`External root: ${row.external_root}`);
  return details.length ? ` · ${details.join(" · ")}` : "";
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
  const checking = () => action() === "check" || ready()?.server_check === "Running";
  const refreshing = () => action() === "refresh" || scanPending() || (!!ready()?.refreshing && !checking());
  const checked = () => {
    const state = ready()?.server_check;
    return !checking() && !refreshing() && typeof state === "object" && "Done" in state;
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
    <dialog ref={dialog} class="shell-overlay" aria-label="SVN Changes" onClose={props.onClose}>
      <header class="shell-overlay__header">
        <h2 class="shell-overlay__title">SVN Changes</h2>
      </header>
      <div class="shell-overlay__body" style={{ "overflow-wrap": "anywhere" }}>
        <Switch>
          <Match when={page() === "Pending"}><p role="status">Scanning working copy...</p></Match>
          <Match when={page() === "Disabled"}><p>SVN integration is disabled.</p></Match>
          <Match when={page() === "Closed"}><p>Open SVN Changes to select a working copy.</p></Match>
          <Match when={(() => {
            const current = page();
            return typeof current === "object" && "Unavailable" in current ? current.Unavailable : undefined;
          })()}>{message => <p>SVN status unavailable. {message()}</p>}</Match>
          <Match when={ready()}>{result => <>
            <p>Working copy: {result().working_copy_root}</p>
            <p>Repository: {result().repository_url}</p>
            <p>Revisions {result().revision_range.join("–")} · {result().total} changes</p>
            <Show when={result().partial}><p>Partial coverage. Some paths could not be checked.</p></Show>
            <p role={checking() ? "status" : undefined}>{serverStatus(checking() ? "Running" : result().server_check)}</p>
            <Show when={refreshing()}>
              <p role="status">Refreshing. Showing the previous scan.</p>
            </Show>
            <Show when={loading() && !refreshing() && !checking()}><p role="status">Loading changes...</p></Show>
            <Show when={!error() && !refreshing() && result().error}>{failure =>
              <p role="alert">Refresh failed. Showing the previous scan. {failure()}</p>
            }</Show>
            <Show when={result().total === 0}>
              <p>{refreshing() || loading() || result().error || error()
                ? "The previous scan found no changes." : "Working copy is clean."}</p>
            </Show>
            <Show when={result().rows.length > 0}>
              <table style={{ width: "100%" }}>
                <thead><tr><th>Content</th><th>Properties</th><th>Path</th></tr></thead>
                <tbody><For each={result().rows}>{(row, index) => (
                  <tr>
                    <td>{marker(row.content)}</td>
                    <td>{marker(row.properties)}</td>
                    <td>
                      <button type="button" disabled={busy() || loading() || scanPending() || !!error() ||
                          result().refreshing || !!result().error || result().generation === 0 || !row.can_jump}
                        onClick={() => void jump(result().generation, offset() + index())}>
                        {row.path}
                      </button>
                      {rowDetails(row, checked())}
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
        <button type="button" class="shell-overlay__btn" disabled={busy() || loading()} onClick={() => void rescan("refresh")}>Refresh</button>
        <button type="button" class="shell-overlay__btn" disabled={!ready() || busy() || loading() || refreshing() || checking()}
          onClick={() => void rescan("check")}>Check server</button>
        <button type="button" class="shell-overlay__btn" onClick={() => dialog?.close()}>Close</button>
      </div>
    </dialog>
  );
}
