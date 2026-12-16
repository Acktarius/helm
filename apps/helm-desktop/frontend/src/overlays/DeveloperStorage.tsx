import { createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { pickFolder, query } from "../api";
import type { StorageReport, StorageRequest } from "../generated/api";
import { formatBytes } from "../panel/format";

const pageSize = 12;
const btn = "shell-overlay__btn";
const primary = btn + " shell-overlay__btn--primary";

export function DeveloperStorage() {
  const [status, setStatus] = createSignal<StorageReport>();
  const [result, setResult] = createSignal<StorageReport>();
  const [folder, setFolder] = createSignal("");
  const [size, setSize] = createSignal("15G");
  const [automatic, setAutomatic] = createSignal(false);
  const [manual, setManual] = createSignal(false);
  const [pending, setPending] = createSignal<StorageRequest>();
  const [error, setError] = createSignal("");
  const [busy, setBusy] = createSignal(false);
  const [cleaning, setCleaning] = createSignal(false);
  const [checkpoint, setCheckpoint] = createSignal("");
  const [offset, setOffset] = createSignal(0);
  const [editing, setEditing] = createSignal(false);
  let generation = 0;

  async function ask(request: StorageRequest, background = false) {
    if (background && (busy() || pending())) return;
    const run = ++generation;
    if (!background) {
      setBusy(true);
      setError("");
      setCleaning(request.action === "clean" && !!request.yes);
      setCheckpoint("");
    }
    try {
      const reply = await query({ DeveloperStorage: { request } });
      if (run !== generation) return;
      if (!reply || typeof reply !== "object" || !("DeveloperStorage" in reply)) {
        throw Error("Storage status is unavailable.");
      }
      const report = reply.DeveloperStorage;
      if (request.action === "status") {
        setStatus(report);
      } else {
        setResult(report);
        setOffset(request.offset ?? 0);
        if (request.dryRun) {
          setPending({ ...request, plan: report.plan, dryRun: false, yes: true });
        } else if (request.action !== "scan") {
          setPending(undefined);
          setStatus(report);
          setEditing(false);
          setFolder("");
        }
      }
    } catch (e) {
      if (run === generation) setError(e instanceof Error ? e.message : String(e));
    } finally {
      if (run === generation) { setBusy(false); setCleaning(false); }
    }
  }

  onMount(() => {
    void ask({ action: "status" });
    const timer = setInterval(() => void ask({ action: "status" }, true), 30000);
    const progress = setInterval(async () => {
      if (!cleaning()) return;
      const current = generation;
      try {
        const reply = await query({ DeveloperStorage: { request: { action: "status" } } });
        if (current === generation && cleaning() && "DeveloperStorage" in reply) {
          const current = reply.DeveloperStorage.progress;
          setCheckpoint(current ? `${current.removed} files removed · ${current.path}` : "");
        }
      } catch { /* The active request supplies its own result. */ }
    }, 2000);
    onCleanup(() => { ++generation; clearInterval(timer); clearInterval(progress); });
  });

  async function stopCleanup() {
    try {
      await query({ DeveloperStorage: { request: { action: "cancel", yes: true } } });
      setCheckpoint("Stopping at the next batch. Removed files cannot be restored.");
    } catch (e) { setError(String(e)); }
  }

  function scan(start: number) {
    void ask({ action: "scan", offset: start, limit: pageSize });
  }
  function page(start: number) {
    if (pending()?.action === "clean") {
      void ask({ action: "clean", dryRun: true, offset: start, limit: pageSize });
    } else scan(start);
  }
  function review() {
    void ask({ action: "configure", watch: [folder()], keepFree: size(), automatic: automatic(), manual: manual(), dryRun: true });
  }
  function cancel() {
    setPending(undefined);
    setResult(undefined);
    setEditing(false);
  }
  function edit(path = "", reserve = 15 * 2 ** 30) {
    setFolder(path);
    setSize(reserve % 2 ** 30 === 0 ? reserve / 2 ** 30 + "G" : String(reserve));
    setAutomatic(status()?.automatic ?? false);
    setManual(!!status()?.enabled && !status()?.scheduledRequested);
    setEditing(true);
    setResult(undefined);
  }
  return <section class="storage" aria-label="Developer Storage" aria-busy={busy()}>
    <Show when={status()}>{s => <>
      <div class="managed-summary-strip">
        <strong role="status">{s().health}</strong>
        <Show when={s().lastCheck}>{t => <span>Last check {new Date(t() * 1000).toLocaleString()}</span>}</Show>
        <Show when={s().lastRecovered != null}><span>Last recovery {formatBytes(s().lastRecovered ?? 0)}</span></Show>
      </div>
      <Show when={s().health === "Old schedule remains" && !pending()}>
        <button type="button" class={btn} disabled={busy()} onClick={() => void ask({ action: "disable", dryRun: true })}>Finish turning off</button>
      </Show>
      <Show when={s().enabled}>
        <For each={s().drives}>{d => <div class="storage-drive">
          <div><strong>{d.free == null ? "Unavailable" : formatBytes(d.free) + " free"}</strong>
            {" · Keep "}{formatBytes(d.reserve)}{" free"}
            <Show when={d.reserved}> · {formatBytes(d.reserved ?? 0)} reserved</Show>
            <Show when={d.shortfall}><strong class="storage-warn"> · {formatBytes(d.shortfall ?? 0)} short</strong></Show>
            <div class="storage-path">{d.folders.join(" · ")}</div>
          </div>
          <button type="button" class={btn} disabled={busy() || !!pending()} onClick={() => edit(d.folders[0], d.reserve)}>Edit</button>
        </div>}</For>
        <For each={s().notes}>{note => <span>{note}</span>}</For>
        <Show when={!editing() && !pending()}>
          <div class="managed-summary-strip">
            <button type="button" class={primary} disabled={busy()} onClick={() => void ask({ action: "clean", dryRun: true, limit: pageSize })}>Free space now</button>
            <button type="button" class={btn} disabled={busy()} onClick={() => scan(0)}>Review</button>
            <button type="button" class={btn} disabled={busy()} onClick={() => edit()}>Add folder</button>
            <Show when={!s().scheduled && s().scheduledRequested}>
              <button type="button" class={btn} disabled={busy()} onClick={() => void ask({ action: "repair", dryRun: true })}>Repair schedule</button>
            </Show>
            <button type="button" class={btn} disabled={busy()} onClick={() => void ask({ action: "disable", dryRun: true })}>Turn off</button>
          </div>
        </Show>
      </Show>
      <Show when={(!s().enabled || editing()) && !pending()}>
        <div class="managed-summary-strip">
          <button type="button" class={btn} onClick={async () => {
            try { const path = await pickFolder("Choose a folder to monitor"); if (path) setFolder(path); }
            catch (e) { setError(String(e)); }
          }}>Choose folder</button>
          <input class="storage-folder" aria-label="Folder to monitor" placeholder="Projects or build folder"
            value={folder()} onInput={e => setFolder(e.currentTarget.value)} />
        </div>
        <label>Keep free on this drive <input value={size()} onInput={e => setSize(e.currentTarget.value)} /></label>
        <label><input type="checkbox" checked={!manual()} onChange={e => { setManual(!e.currentTarget.checked); setAutomatic(false); }} /> Check every five minutes, even when Helm is closed</label>
        <label><input type="checkbox" disabled={manual()} checked={automatic()} onChange={e => setAutomatic(e.currentTarget.checked)} /> Permanently remove verified idle output when space runs low</label>
        <div class="managed-summary-strip">
          <button type="button" class={primary} disabled={!folder() || busy()} onClick={review}>Review settings</button>
          <Show when={s().enabled}><button type="button" class={btn} onClick={cancel}>Cancel</button></Show>
        </div>
      </Show>
    </>}</Show>
    <Show when={result()}>{r => <>
      <Show when={r().total || pending()?.action === "clean" || r().removed}>
        <strong>{r().total} items · {formatBytes(r().measured)} measured · {formatBytes(r().estimated)} eligible</strong>
        <Show when={r().incomplete || r().pendingCount}><span>Partial scan · {r().pendingCount} sizes pending</span></Show>
        <Show when={r().removed}><span>{r().removed} files removed · {formatBytes(r().recovered)} increase in free space</span></Show>
        <div class="storage-results"><For each={r().items}>{item => <div>
          <strong>{item.kind} · {item.bytes == null ? "Pending" : formatBytes(item.bytes)}</strong>
          <div class="storage-path">{item.path}</div>{item.reason}
        </div>}</For></div>
        <Show when={r().total > pageSize && (!pending() || pending()?.action === "clean")}>
          <div class="managed-summary-strip">
            <button type="button" class={btn} disabled={busy() || !offset()} onClick={() => page(offset() - pageSize)}>Previous</button>
            <button type="button" class={btn} disabled={busy() || offset() + pageSize >= r().total} onClick={() => page(offset() + pageSize)}>Next</button>
          </div>
        </Show>
      </Show>
      <Show when={pending()}>{p => <>
        <For each={r().notes}>{note => <span class="storage-path">{note}</span>}</For>
        <Show when={p().action === "configure"}>
          <strong>{r().health}</strong>
          <For each={r().drives}>{d => <div class="storage-path">{d.folders.join(" · ")} — keep {formatBytes(d.reserve)} free</div>}</For>
          <span>{p().automatic ? "Automatic cleanup applies to all listed folders. Permanent deletion cannot be undone." : "Monitoring only. Nothing will be deleted automatically."}</span>
        </Show>
        <Show when={p().action === "clean"}><span>Delete eligible files on this page permanently. This cannot be undone.</span></Show>
        <Show when={p().action === "disable"}>Stop checks and automatic cleanup. Files and tool settings stay in place.</Show>
        <Show when={p().action === "repair"}>Restore the five-minute schedule for these drives.</Show>
        <div class="managed-summary-strip">
          <button type="button" class={primary} disabled={busy() || (p().action === "clean" && (!r().plan || !r().estimated))} onClick={() => void ask(p())}>
            {p().action === "clean" ? "Delete permanently" : p().action === "configure" ? "Enable protection" : "Confirm"}
          </button>
          <button type="button" class={btn} disabled={busy()} onClick={cancel}>Cancel</button>
        </div>
      </>}</Show>
    </>}</Show>
    <Show when={busy()}><span role="status">{checkpoint() || (cleaning() ? "Removing reviewed files…" : "Checking storage…")}</span></Show>
    <Show when={cleaning()}><button type="button" class={btn} onClick={() => void stopCleanup()}>Stop cleanup</button></Show>
    <Show when={error()}><div role="alert" class="managed-banner managed-banner--error">{error()}</div></Show>
  </section>;
}
