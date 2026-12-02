import { createEffect, createMemo, createSignal, onCleanup } from "solid-js";
import { CoreError } from "./coreError";
import { errorText, type DockScope } from "./commandDockState";
import type { Command, CmdlineOutputWindow, CmdlineRunSummary, Query, QueryResult } from "./generated/api";

interface RunDependencies {
  query: (query: Query) => Promise<QueryResult>;
  dispatch: (command: Command) => Promise<QueryResult | null>;
  openTerminal: (scope: DockScope) => Promise<QueryResult | null>;
  scope: () => DockScope | undefined;
  visible: () => boolean;
  onError: (message: string) => void;
}

export function runStatus(run: CmdlineRunSummary): string {
  switch (run.state.kind) {
    case "running": return "Running";
    case "exited": return `Exit ${run.state.code}`;
    case "stopped": return "Stopped";
    case "failed_to_start": return "Failed to start";
  }
}

export function createCommandDockRuns(deps: RunDependencies) {
  const [runs, setRuns] = createSignal<readonly CmdlineRunSummary[]>([]);
  const [selected, setSelected] = createSignal<number>();
  const [output, setOutput] = createSignal<CmdlineOutputWindow>();
  const [outputError, setOutputError] = createSignal<string>();
  const [success, setSuccess] = createSignal<string>();
  const [stopping, setStopping] = createSignal<number>();
  const [now, setNow] = createSignal(Date.now());
  const run = () => runs().find(run => run.run === selected());
  const running = createMemo(() => runs().find(run => run.state.kind === "running" && run.tab === deps.scope()?.tab)
    ?? runs().find(run => run.state.kind === "running"));
  const elapsed = () => Math.max(0, ((now() - (running()?.started_at_unix_ms ?? now())) / 1000)).toFixed(1);
  let live = true;
  let initialized = false;
  let queued = false;
  let reading = false;
  let successTimer: ReturnType<typeof setTimeout> | undefined;
  let newestEvent = new Map<number, number>();
  const finished = new Set<number>();

  onCleanup(() => {
    live = false;
    clearTimeout(successTimer);
  });

  // This clock only paints the elapsed label. Run state and output move on IPC events.
  createEffect(() => {
    if (!running() || !deps.visible()) return;
    setNow(Date.now());
    const clock = setInterval(() => setNow(Date.now()), 250);
    onCleanup(() => clearInterval(clock));
  });

  createEffect(() => {
    const current = run();
    if (!current || !deps.visible()) {
      setOutput(undefined);
      return;
    }
    let valid = true;
    setOutput(previous => previous?.run === current.run ? previous : undefined);
    setOutputError(undefined);
    onCleanup(() => { valid = false; });
    void deps.query({ CmdlineOutputWindow: { run: current.run, offset: 0, limit: 1000 } }).then(result => {
      if (valid && "CmdlineOutputWindow" in result && result.CmdlineOutputWindow.generation >= current.generation) {
        setOutput(result.CmdlineOutputWindow);
      }
    }).catch(error => {
      if (valid) setOutputError(errorText(error));
    });
  });

  async function refresh() {
    queued = true;
    if (reading) return;
    reading = true;
    try {
      while (live && queued) {
        queued = false;
        const result = await deps.query("CmdlineRuns");
        if (!live || !("CmdlineRuns" in result)) continue;
        const previous = runs();
        const incoming = result.CmdlineRuns.runs;
        const byId = new Map(previous.map(run => [run.run, run]));
        // Keep unchanged summaries by reference so unrelated run events do not fetch output.
        setRuns(incoming.map(run => {
          const old = byId.get(run.run);
          return old && old.generation >= run.generation ? old : run;
        }));
        if (selected() !== undefined && !incoming.some(run => run.run === selected())) setSelected(undefined);
        for (const id of finished) if (!incoming.some(run => run.run === id)) finished.delete(id);
        newestEvent = new Map([...newestEvent].filter(([id]) => queued || incoming.some(run => run.run === id)));
        // Incoming is newest first. Show the newest newly finished failure.
        let failedRun: number | undefined;
        let successfulOutput: number | undefined;
        for (const run of incoming) {
          if (run.state.kind === "running" || finished.has(run.run)) continue;
          finished.add(run.run);
          if (!initialized && (newestEvent.get(run.run) ?? -1) < 0) continue;
          if (run.state.kind === "exited" && run.state.code === 0 && run.output_lines === 0) {
            clearTimeout(successTimer);
            setSuccess(`Done in ${Math.max(0, (Date.now() - run.started_at_unix_ms) / 1000).toFixed(1)} s`);
            successTimer = setTimeout(() => setSuccess(undefined), 3500);
          }
          if (run.state.kind === "failed_to_start") deps.onError(new CoreError(run.state.error).message);
          if (run.state.kind === "exited") {
            if (run.state.code !== 0) failedRun ??= run.run;
            else if (run.output_lines > 0) successfulOutput ??= run.run;
          }
        }
        if (failedRun !== undefined) setSelected(failedRun);
        else if (selected() === undefined && successfulOutput !== undefined) setSelected(successfulOutput);
        initialized = true;
      }
    } catch (error) {
      if (live) deps.onError(errorText(error));
    } finally {
      reading = false;
      if (live && queued) void refresh();
    }
  }

  function onRunUpdated(id: number, generation: number) {
    if (!live || generation <= (newestEvent.get(id) ?? -1)) return;
    newestEvent.set(id, generation);
    void refresh();
  }

  async function stop(id: number) {
    if (stopping() !== undefined) return;
    setStopping(id);
    try {
      await deps.dispatch({ CmdlineStop: { run: id } });
    } catch (error) {
      if (live) deps.onError(errorText(error));
    } finally {
      if (live) setStopping(undefined);
    }
  }

  const terminalScope = () => {
    const target = deps.scope();
    return target && target.folder === run()?.cwd ? target : undefined;
  };

  async function openTerminal() {
    const target = terminalScope();
    if (!target) return;
    try { await deps.openTerminal(target); }
    catch (error) { if (live) deps.onError(errorText(error)); }
  }

  async function copy() {
    const window = output();
    if (!window) return;
    try { await navigator.clipboard.writeText(window.lines.map(line => line.text).join("\n")); }
    catch (error) { if (live) deps.onError(errorText(error)); }
  }

  return { runs, selected, setSelected, run, running, output, outputError, success, elapsed, stopping,
    onRunUpdated, refresh, stop, terminalScope, openTerminal, copy };
}

export type CommandDockRuns = ReturnType<typeof createCommandDockRuns>;
