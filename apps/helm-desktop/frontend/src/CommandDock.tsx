import { createEffect, For, Index, Show } from "solid-js";
import { displayPath } from "./nativePath";
import { historyWarning, type CommandDockState } from "./commandDockState";
import { runStatus, type CommandDockRuns } from "./commandDockRuns";

function age(timestamp: number): string {
  const seconds = Math.max(0, Math.floor((Date.now() - timestamp) / 1000));
  if (seconds < 60) return "Just now";
  if (seconds < 3600) return `${Math.floor(seconds / 60)} min ago`;
  if (seconds < 86400) return `${Math.floor(seconds / 3600)} h ago`;
  return `${Math.floor(seconds / 86400)} d ago`;
}

export function isCommandDockChord(event: { target?: unknown; key: string; ctrlKey: boolean; altKey: boolean }): boolean {
  if (!(event.target instanceof HTMLInputElement) || event.target.id !== "command-dock-input") return false;
  return (event.ctrlKey && (event.key === "Enter" || event.key === "`")) ||
    (event.altKey && event.key === "F8");
}

export function CommandDock(props: {
  dock: CommandDockState;
  runs: CommandDockRuns;
  openHistory: () => void;
}) {
  const { dock, runs } = props;
  const folder = () => displayPath(dock.state()?.folder_display ?? dock.scope()?.folder ?? "");
  const prompt = () => {
    const full = folder();
    const slash = Math.max(full.lastIndexOf("/"), full.lastIndexOf("\\"));
    return slash > 0 && slash < full.length - 1
      ? [full.slice(0, slash + 1), full.slice(slash + 1)] : [full, ""];
  };
  const mode = () => {
    if (dock.armed()) return dock.armed()?.terminal ? "Shift+Enter to confirm" : "Enter to confirm";
    if (dock.mode() === "navigate") return "Go to folder";
    if (dock.mode() === "palette") return "Commands";
    const state = dock.state();
    if (!state) return "";
    if (!state.is_local) return "No local shell";
    if (state.shell.kind === "unavailable") return "Shell unavailable";
    return state.shell.program.split(/[\\/]/).at(-1);
  };
  const notice = () => dock.armed()?.message ?? dock.message();
  const outputId = () => runs.running()?.run ?? runs.runs()[0]?.run;
  let historyButton: HTMLButtonElement | undefined;
  let outputButton: HTMLButtonElement | undefined;

  function closeOutput() {
    if (document.activeElement?.closest("#command-dock-drawer")) outputButton?.focus();
    runs.setSelected(undefined);
  }

  function onKeyDown(event: KeyboardEvent) {
    if (event.isComposing || event.keyCode === 229) return;
    if (isCommandDockChord(event)) return; // the existing keymap resolves rebinding
    const input = event.target instanceof HTMLInputElement && event.target.id === "command-dock-input";
    let action: (() => void) | undefined;
    if (event.key === "Escape") action = () => {
      if (dock.popover()) {
        dock.focus();
        dock.dismissed();
      } else if (runs.selected() !== undefined) closeOutput();
      else dock.escape();
    };
    if (input && !event.altKey && !event.metaKey) {
      const key = event.key.toLowerCase();
      if (!event.shiftKey && ((!event.ctrlKey && key === "arrowup") || (event.ctrlKey && key === "e"))) {
        action = () => void dock.walkHistory(-1);
      }
      if (!event.shiftKey && ((!event.ctrlKey && key === "arrowdown") || (event.ctrlKey && key === "x"))) {
        action = () => void dock.walkHistory(1);
      }
      if (!event.ctrlKey && key === "enter") action = () => { if (!event.repeat) void dock.submit(event.shiftKey); };
      if (!event.ctrlKey && !event.shiftKey && key === "tab" && dock.popover() !== "history") {
        action = () => void dock.complete(() => historyButton?.focus());
      }
    }
    event.stopPropagation();
    if (action) {
      event.preventDefault();
      action();
    }
  }

  function stop(run: number) {
    // The Stop control disappears when the authoritative terminal state arrives.
    outputButton?.focus();
    void runs.stop(run);
  }

  createEffect(() => {
    if (dock.popover() === "completion" && dock.candidate() >= 0) {
      document.getElementById(`command-dock-candidate-${dock.candidate()}`)?.scrollIntoView?.({ block: "nearest" });
    }
  });

  return (
    <Show when={dock.visible()}>
      <section class="command-dock" aria-label="Command dock" data-testid="command-dock"
        onKeyDown={onKeyDown}
        onFocusOut={event => {
          if (!event.currentTarget.contains(event.relatedTarget as Node | null)) dock.blur();
        }}>
        <div class="command-dock__row">
          <span class="command-dock__prompt" data-testid="command-dock-prompt" title={folder()} aria-label={folder()}>
            <span>{prompt()[0]}</span><span>{prompt()[1]}</span>
          </span>
          <input type="text" id="command-dock-input" data-testid="command-dock-input"
            ref={dock.setInput} value={dock.line()} disabled={!dock.scope()}
            aria-label="Command line" autocomplete="off" spellcheck={false}
            aria-describedby={notice() ? "command-dock-notice" : "command-dock-mode"}
            aria-controls={dock.popover() ? "command-dock-suggestions" : undefined}
            onInput={event => dock.edit(event.currentTarget.value,
              event.currentTarget.selectionStart ?? event.currentTarget.value.length, event.isComposing)}
          />
          <span id="command-dock-mode" class="command-dock__mode" classList={{ "command-dock__warning": !!dock.armed() }}>
            {dock.submitting() ? "Submitting…" : mode()}
          </span>
          <Show when={runs.running()} keyed fallback={
            <Show when={runs.success()}><span class="command-dock__mode" role="status">{runs.success()}</span></Show>
          }>
            {run => <>
              <span class="command-dock__running" title={run.line}>{run.line}</span>
              <span class="command-dock__elapsed" aria-label="Elapsed time">{runs.elapsed()} s</span>
              <button type="button" disabled={runs.stopping() !== undefined} onClick={() => stop(run.run)}>Stop</button>
            </>}
          </Show>
          <button type="button" ref={historyButton} data-testid="command-dock-history" aria-controls="command-dock-suggestions"
            aria-expanded={dock.popover() === "history"} disabled={!dock.scope()}
            onClick={() => {
              if (dock.popover() === "history") { dock.focus(); dock.dismissed(); }
              else { runs.setSelected(undefined); props.openHistory(); }
            }}>History</button>
          <Show when={outputId()}>
            <button type="button" ref={outputButton} data-testid="command-dock-output"
              aria-expanded={runs.selected() !== undefined} aria-controls="command-dock-drawer"
              onClick={() => {
                if (runs.selected() !== undefined) closeOutput();
                else { dock.dismissed(); runs.setSelected(outputId()); }
              }}>Output</button>
          </Show>
        </div>
        <div class="command-dock__float">
          <Show when={dock.popover()}>
            <div class="command-dock__overlay" id="command-dock-suggestions"
              role="region" aria-label={dock.popover() === "history" ? "Command history" : "Completions"}>
              <Show when={dock.popover() === "history"} fallback={
                <ul class="command-dock__choices">
                  <For each={dock.completion()?.candidates}>{(item, index) =>
                    <li id={`command-dock-candidate-${index()}`}>
                      <button type="button" classList={{ "command-dock__candidate--active": index() === dock.candidate() }}
                        onClick={() => dock.chooseCompletion(index(), true)}>
                        <code>{item.label}</code><Show when={item.is_directory}><span>Folder</span></Show>
                      </button>
                    </li>}
                  </For>
                </ul>
              }>
                <Show when={historyWarning(dock.history()?.warning)}>
                  <p class="command-dock__warning" role="status">{historyWarning(dock.history()?.warning)}</p>
                </Show>
                <Show when={dock.history()} fallback={<Show when={!notice()}><p role="status">Loading history…</p></Show>}>
                  {history => <Show when={history().entries.length} fallback={<p>No command history</p>}>
                    <ul class="command-dock__choices">
                      <For each={history().entries}>{entry =>
                        <li>
                          <button type="button" onClick={() => dock.chooseHistory(entry.line)}
                            title={displayPath(entry.cwd)}>
                            <code>{entry.line}</code>
                            <Show when={entry.cwd === dock.state()?.folder_display}><span>Here</span></Show>
                            <span>{entry.last_exit_code == null ? "No exit status" : `Exit ${entry.last_exit_code}`}</span>
                            <span>{age(entry.last_run_at_unix_ms)}</span>
                          </button>
                          <button type="button" data-dock-forget aria-label={`Forget ${entry.line}`}
                            aria-disabled={dock.historyBusy()} onClick={() => void dock.forget(entry.line)}>Forget</button>
                        </li>}
                      </For>
                    </ul>
                  </Show>}
                </Show>
              </Show>
            </div>
          </Show>
          <Show when={!dock.popover() && runs.run() ? runs.run() : undefined}>
            {run => <div class="command-dock__overlay command-dock__drawer" id="command-dock-drawer"
              role="region" aria-label="Command output">
              <div class="command-dock__run-header">
                <strong title={run().line}>{run().line}</strong>
                <span class="command-dock__mode" classList={{
                  "command-dock__warning": run().state.kind === "failed_to_start" ||
                    (run().state.kind === "exited" && runStatus(run()) !== "Exit 0"),
                }}>{runStatus(run())}</span>
                <button type="button" onClick={closeOutput}>Close</button>
              </div>
              <div class="command-dock__run-folder" title={displayPath(run().cwd)}>{displayPath(run().cwd)}</div>
              <Show when={runs.runs().length > 1}>
                <label>Run <select aria-label="Run" value={run().run} onChange={event => runs.setSelected(Number(event.currentTarget.value))}>
                  <For each={runs.runs()}>{item => <option value={item.run}>{item.line}</option>}</For>
                </select></label>
              </Show>
              <Show when={runs.output()?.dropped_earlier}><p>Earlier output was dropped</p></Show>
              <div class="command-dock__lines" tabindex="0" aria-label="Captured output" data-testid="command-dock-lines">
                <Show when={runs.outputError()}><p role="alert">{runs.outputError()}</p></Show>
                <Show when={runs.output()}>{window =>
                  <Show when={window().lines.length} fallback={<p>No output</p>}>
                    <Index each={window().lines}>{line => <div data-stream={line().stream}>
                      <Show when={line().stream === "stderr"}><span class="command-dock__sr-only">Standard error: </span></Show>
                      {line().text || "\u00a0"}
                    </div>}</Index>
                  </Show>}
                </Show>
              </div>
              <div class="command-dock__actions">
                <Show when={run().state.kind === "running"}>
                  <button type="button" disabled={runs.stopping() !== undefined} onClick={() => stop(run().run)}>Stop</button>
                </Show>
                <button type="button" disabled={!runs.output()?.lines.length} onClick={() => void runs.copy()}>Copy</button>
                <button type="button" aria-disabled={!runs.terminalScope()}
                  title={runs.terminalScope() ? undefined : "Show the run folder in the active pane to open a terminal there"}
                  onClick={() => void runs.openTerminal()}>Open in terminal</button>
              </div>
            </div>}
          </Show>
          <Show when={notice()}>
            <div id="command-dock-notice" class="command-dock__notice" role="status">{notice()}</div>
          </Show>
        </div>
      </section>
    </Show>
  );
}
