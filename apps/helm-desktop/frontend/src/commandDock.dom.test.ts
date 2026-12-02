/** @vitest-environment jsdom */
import { createComponent, createSignal } from "solid-js";
import { render } from "solid-js/web";
import { afterEach, expect, it, vi } from "vitest";
import { CommandDock } from "./CommandDock";
import { CoreError } from "./coreError";
import { createCommandDock, type DockScope } from "./commandDockState";
import { createCommandDockRuns } from "./commandDockRuns";
import { ChordResolver } from "./keys/resolver";
import { filenameSearchInput } from "./keys/quickSearchInput";
import { routeFilenameSearch } from "./keys/filenameSearchRoute";
import type { CmdlineHistoryWindow, CmdlineRunSummary, Command, Query, QueryResult } from "./generated/api";

const chordQuery = vi.hoisted(() => vi.fn());
const chordExecute = vi.hoisted(() => vi.fn());
vi.mock("./api", () => ({ query: chordQuery }));
vi.mock("./coreCommandGateway", () => ({ execute: chordExecute }));

const left: DockScope = { pane: "left", tab: 1, folder: "/S/tmp" };
const right: DockScope = { pane: "right", tab: 2, folder: "/C/Users" };
const settle = async () => { for (let turn = 0; turn < 8; turn++) await Promise.resolve(); };
const deferred = <T,>() => {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>(done => { resolve = done; });
  return { promise, resolve };
};
let dispose: (() => void) | undefined;

afterEach(() => {
  dispose?.();
  document.body.replaceChildren();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

function mount({ visible = true }: { visible?: boolean } = {}) {
  const [scope, setScope] = createSignal(left);
  const [enabled, setEnabled] = createSignal(visible);
  let history: CmdlineHistoryWindow = {
    entries: [
      { line: "cargo test", cwd: left.folder, last_exit_code: 3, last_run_at_unix_ms: Date.now() - 120000, use_count: 2 },
      { line: "git status", cwd: right.folder, last_exit_code: 0, last_run_at_unix_ms: Date.now(), use_count: 1 },
    ],
  };
  let runRows: CmdlineRunSummary[] = [];
  let output: Extract<QueryResult, { CmdlineOutputWindow: unknown }>["CmdlineOutputWindow"];
  const query = vi.fn(async (request: Query): Promise<QueryResult> => {
    if (request === "CmdlineRuns") return { CmdlineRuns: { runs: runRows as [CmdlineRunSummary] } };
    if (typeof request === "string") throw Error(request);
    if ("CmdlineDockState" in request) {
      const current = scope();
      const line = request.CmdlineDockState.line;
      return { CmdlineDockState: {
        tab: current.tab, folder_display: current.folder, is_local: !current.folder.startsWith("/remote"),
        shell: { kind: "resolved", grammar: "power_shell", program: "C:\\pwsh.exe" },
        mode: line === "build" ? "navigate" : "shell",
      } };
    }
    if ("CmdlineHistory" in request) return { CmdlineHistory: history };
    if ("CmdlineOutputWindow" in request) return { CmdlineOutputWindow: output };
    if ("CmdlineCompletion" in request) return { CmdlineCompletion: {
      replace_start: 8, replace_end: 11,
      candidates: [
        { label: "report final.csv", text: "'report final.csv'", is_directory: false },
        { label: "report folder", text: "'report folder'", is_directory: true },
      ],
    } };
    throw Error(JSON.stringify(request));
  });
  const dispatch = vi.fn(async (command: Command): Promise<QueryResult | null> => {
    if (typeof command === "object" && "CmdlineHistoryForget" in command) {
      history = { ...history, entries: history.entries.filter(entry => entry.line !== command.CmdlineHistoryForget.line) };
    }
    return null;
  });
  const dispatchInScope = vi.fn(async (_scope: DockScope, command: Command): Promise<QueryResult | null> => {
    if (typeof command === "object" && "CmdlineRunInTerminal" in command) return { CmdlineTerminal: "command_passed" };
    if (typeof command === "object" && "CmdlineSubmit" in command) {
      if (command.CmdlineSubmit.line === "rm -rf build" && !command.CmdlineSubmit.confirmed) {
        throw new CoreError({ kind: { CmdlineConfirmationRequired: { pattern: "rm -rf" } },
          reason: "Confirm rm -rf", action: "This runs outside Helm Undo." });
      }
      return { CmdlineSubmitted: { kind: "navigated", path: left.folder } };
    }
    return null;
  });
  const openPalette = vi.fn();
  const refreshWorkspace = vi.fn();
  const openTerminal = vi.fn(async (_target: DockScope) => null);
  const host = document.createElement("main");
  document.body.append(host);
  const pane = document.createElement("button");
  pane.textContent = "File list";
  document.body.insertBefore(pane, host);
  let dock!: ReturnType<typeof createCommandDock>;
  let runs!: ReturnType<typeof createCommandDockRuns>;
  dispose = render(() => {
    dock = createCommandDock({ scope, visible: enabled, dispatch, dispatchInScope, query, openPalette,
      focusPane: () => pane.focus(), refreshWorkspace });
    runs = createCommandDockRuns({ query, dispatch, scope: dock.scope, onError: dock.setMessage,
      visible: dock.visible, openTerminal });
    return createComponent(CommandDock, { dock, runs, openHistory: () => { dock.handleEntry("cmdline.history_open"); } });
  }, host);
  async function showRun(state: CmdlineRunSummary["state"], generation: number, outputLines = 0) {
    runRows = [{ run: 7, generation, state, line: "fixture command", cwd: left.folder, tab: left.tab, pane: left.pane,
      started_at_unix_ms: Date.now() - 1000, output_lines: outputLines }];
    output = { run: 7, generation, dropped_earlier: outputLines > 0, completed_until: 1002, first_retained_offset: 1000,
      offset: 1000, total: outputLines, lines: outputLines ? [
        { stream: "stdout", text: "hello" }, { stream: "stderr", text: "fixture failure" },
      ] : [] };
    runs.onRunUpdated(7, generation);
    await settle();
  }
  return { host, pane, dock, runs, query, dispatch, dispatchInScope, openPalette, refreshWorkspace, openTerminal,
    setScope, setEnabled, showRun, setWarning: (warning: CmdlineHistoryWindow["warning"]) => { history = { ...history, warning }; },
    input: () => host.querySelector<HTMLInputElement>("#command-dock-input")!,
    click: (selector: string) => host.querySelector<HTMLButtonElement>(selector)!.click(),
  };
}

function type(input: HTMLInputElement, text: string, caret = text.length) {
  input.value = text;
  input.setSelectionRange(caret, caret);
  input.dispatchEvent(new InputEvent("input", { bubbles: true }));
}

function key(key: string, init?: KeyboardEventInit) {
  const event = new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...init });
  document.activeElement?.dispatchEvent(event);
  return event;
}

it("5.1 preserves per-tab drafts and renders classification and locality from core", async () => {
  const t = mount();
  t.dock.handleEntry("cmdline.focus");
  expect(document.activeElement).toBe(t.input());
  type(t.input(), "build");
  await settle();
  expect(t.host.querySelector("#command-dock-mode")?.textContent).toBe("Go to folder");
  t.setScope(right);
  await settle();
  expect(t.input().value).toBe("");
  expect(t.host.querySelector('[data-testid="command-dock-prompt"]')?.getAttribute("title")).toBe("/C/Users");
  type(t.input(), "dir");
  t.setScope({ ...right, folder: "/remote/sftp/work" });
  await settle();
  expect(t.host.querySelector("#command-dock-mode")?.textContent).toBe("No local shell");
  expect(t.input().value).toBe("dir");
  t.setScope(left);
  expect(t.input().value).toBe("build");
  expect(key("Escape").defaultPrevented).toBe(true);
  expect(document.activeElement).toBe(t.pane);
  t.dock.handleEntry("cmdline.focus");
  expect(t.input().value).toBe("build");
});

it("5.1 keeps pane typing on the quick-search route and inserts text at the dock selection", async () => {
  const t = mount();
  t.dock.focus();
  type(t.input(), "echo selected tail");
  t.pane.focus();
  const execute = vi.fn();
  for (const letter of "rep") {
    const candidate = filenameSearchInput(new KeyboardEvent("keydown", { key: letter }), "typing", false);
    await routeFilenameSearch(candidate, { pane: "left", tab: 1, source_id: 8 }, {
      feed: async () => ({ kind: "unbound", sequence: [letter] }), current: () => true,
      executed: pane => ({ kind: "executed", id: "cursor.quick_search", pane }), execute,
    });
  }
  expect(execute.mock.calls.map(([args]) => args.text)).toEqual(["r", "e", "p"]);
  expect(t.input().value).toBe("echo selected tail");
  t.input().setSelectionRange(5, 13);
  t.dock.handleEntry("cmdline.insert_name", "'O''Brien notes.txt'");
  expect(t.input().value).toBe("echo 'O''Brien notes.txt' tail");
  expect(t.input().selectionStart).toBe(25);
});

it("5.1 confirms only a fresh second Enter and hands Shift+Enter to the terminal", async () => {
  const t = mount();
  t.dock.focus();
  type(t.input(), "rm -rf build");
  const shellKey = vi.fn();
  window.addEventListener("keydown", shellKey);
  try {
    expect(key("Enter").defaultPrevented).toBe(true);
    await settle();
    expect(t.host.textContent).toContain("outside Helm Undo");
    expect(t.host.querySelector("#command-dock-mode")?.textContent).toBe("Enter to confirm");
    key("Enter", { repeat: true });
    expect(t.dispatchInScope).toHaveBeenCalledTimes(1);
    type(t.input(), "rm -rf build ");
    type(t.input(), "rm -rf build");
    key("Enter");
    await settle();
    expect(t.dispatchInScope.mock.calls[1]?.[1]).toEqual({ CmdlineSubmit: { pane: "left", line: "rm -rf build", confirmed: false } });
    key("Enter");
    await settle();
    expect(t.dispatchInScope.mock.calls[2]?.[1]).toEqual({ CmdlineSubmit: { pane: "left", line: "rm -rf build", confirmed: true } });
    expect(t.refreshWorkspace).toHaveBeenCalledOnce();
    type(t.input(), "vim notes.txt");
    key("Enter", { shiftKey: true });
    await settle();
    expect(t.dispatchInScope.mock.calls[3]?.[1]).toEqual({ CmdlineRunInTerminal: { pane: "left", line: "vim notes.txt", confirmed: false } });
    expect(t.input().value).toBe("");
    expect(shellKey).not.toHaveBeenCalled();
  } finally { window.removeEventListener("keydown", shellKey); }
});

it("5.1 keeps an unapplied external command and carries a leading > query to the palette", async () => {
  const t = mount();
  t.dock.focus();
  t.dispatchInScope.mockResolvedValueOnce({ CmdlineTerminal: "opened_without_command" });
  type(t.input(), "vim notes.txt");
  key("Enter", { shiftKey: true });
  await settle();
  expect(t.input().value).toBe("vim notes.txt");
  expect(t.host.textContent).toContain("terminal opened without the command");
  type(t.input(), "");
  type(t.input(), ">copy path");
  expect(t.openPalette).toHaveBeenCalledWith("copy path");
  expect(t.input().value).toBe("");
  expect(t.dispatchInScope).toHaveBeenCalledTimes(1);
});

it("5.1 walks both history key pairs and restores the unfinished line", async () => {
  const t = mount();
  t.dock.focus();
  type(t.input(), "unfinished");
  key("ArrowUp");
  await settle();
  expect(t.input().value).toBe("cargo test");
  key("e", { ctrlKey: true });
  expect(t.input().value).toBe("git status");
  key("x", { ctrlKey: true });
  expect(t.input().value).toBe("cargo test");
  key("ArrowDown");
  expect(t.input().value).toBe("unfinished");
});

it("5.1 ignores late confirmation after an edit or a move of focus", async () => {
  const t = mount();
  t.dock.focus();
  type(t.input(), "rm -rf build");
  const receipt = deferred<QueryResult>();
  t.dispatchInScope.mockReturnValueOnce(receipt.promise);
  key("Enter");
  type(t.input(), "safer line");
  t.pane.focus();
  receipt.resolve({ CmdlineSubmitted: { kind: "palette_handoff", query: "stale" } });
  await settle();
  expect(t.input().value).toBe("safer line");
  expect(t.openPalette).not.toHaveBeenCalled();
  expect(document.activeElement).toBe(t.pane);
});

it("5.2 cycles quoted completion in the core UTF-8 byte range without reading or writing history", async () => {
  const t = mount();
  t.dock.focus();
  type(t.input(), "echo č rep tail", 10);
  expect(key("Tab").defaultPrevented).toBe(true);
  await settle();
  expect(t.query).toHaveBeenCalledWith({ CmdlineCompletion: { pane: "left", line: "echo č rep tail", caret: 11 } });
  expect(t.input().value).toBe("echo č 'report final.csv' tail");
  key("Tab");
  expect(t.input().value).toBe("echo č 'report folder' tail");
  expect(t.query.mock.calls.filter(([query]) => typeof query !== "string" && "CmdlineHistory" in query)).toEqual([]);
  expect(t.dispatch).not.toHaveBeenCalled();
  expect(key("Escape").defaultPrevented).toBe(true);
  expect(document.activeElement).toBe(t.input());
  expect(t.host.querySelector("#command-dock-suggestions")).toBeNull();
  key("Escape");
  expect(document.activeElement).toBe(t.pane);
});

it("5.2 drops stale completion when switching tabs or moving the caret", async () => {
  const t = mount();
  t.dock.focus();
  type(t.input(), "echo č rep tail", 10);
  const stale = deferred<QueryResult>();
  t.query.mockReturnValueOnce(stale.promise);
  key("Tab");
  t.setScope(right);
  type(t.input(), "other");
  stale.resolve({ CmdlineCompletion: { replace_start: 0, replace_end: 5, candidates: [
    { label: "stale", text: "stale", is_directory: false },
  ] } });
  await settle();
  expect(t.input().value).toBe("other");
  expect(t.host.querySelector("#command-dock-suggestions")).toBeNull();
});

it("5.2 shows ranked history metadata and typed recovery warnings, and forgets without running", async () => {
  const t = mount();
  t.setWarning("malformed_store");
  t.click('[data-testid="command-dock-history"]');
  await settle();
  const popover = t.host.querySelector("#command-dock-suggestions")!;
  expect(popover.textContent).toContain("history is unreadable");
  expect(popover.querySelector("li")?.textContent).toContain("cargo testHereExit 32 min ago");
  t.setWarning("store_unavailable");
  t.dock.handleEntry("cmdline.history_open");
  await settle();
  expect(t.host.querySelector("#command-dock-suggestions")?.textContent).toContain("reopen History to retry saving");
  t.click('[aria-label="Forget git status"]');
  await settle();
  expect(t.dispatch).toHaveBeenCalledWith({ CmdlineHistoryForget: { line: "git status" } });
  expect(t.host.querySelector("#command-dock-suggestions")?.textContent).not.toContain("git status");
  t.click("#command-dock-suggestions li button");
  expect(t.input().value).toBe("cargo test");
  expect(t.dispatchInScope).not.toHaveBeenCalled();
  expect(document.activeElement).toBe(t.input());
});

it("5.2 shows the failing run, bounded output and actions, re-querying only on fresh events", async () => {
  vi.useFakeTimers();
  const t = mount();
  await t.runs.refresh();
  await t.showRun({ kind: "running" }, 1);
  expect(t.host.textContent).toContain("fixture command");
  const counts = () => t.query.mock.calls.filter(([q]) => q === "CmdlineRuns" || (typeof q !== "string" && "CmdlineOutputWindow" in q)).length;
  const idle = counts();
  await vi.advanceTimersByTimeAsync(5000);
  expect(counts()).toBe(idle);
  t.dock.focus();
  await t.showRun({ kind: "exited", code: 1 }, 2, 2);
  expect(t.host.querySelector("#command-dock-drawer")?.textContent).toContain("Exit 1");
  expect(t.host.querySelector("#command-dock-drawer")?.textContent).toContain("Earlier output was dropped");
  expect(t.host.querySelector('[data-stream="stderr"]')?.textContent).toContain("fixture failure");
  expect(t.query).toHaveBeenCalledWith({ CmdlineOutputWindow: { run: 7, offset: 0, limit: 1000 } });
  expect(document.activeElement).toBe(t.input());
  const done = counts();
  t.runs.onRunUpdated(7, 2);
  await vi.advanceTimersByTimeAsync(5000);
  expect(counts()).toBe(done);
  const writeText = vi.fn(async () => {});
  vi.stubGlobal("navigator", { clipboard: { writeText } });
  const buttons = [...t.host.querySelectorAll<HTMLButtonElement>("#command-dock-drawer button")];
  buttons.find(button => button.textContent === "Copy")!.click();
  buttons.find(button => button.textContent === "Open in terminal")!.click();
  expect(writeText).toHaveBeenCalledWith("hello\nfixture failure");
  expect(t.openTerminal).toHaveBeenCalledWith(left);
});

it("5.2 opens the exit badge for a silent failure", async () => {
  const t = mount();
  await t.runs.refresh();
  await t.showRun({ kind: "running" }, 1);
  await t.showRun({ kind: "exited", code: 1 }, 2, 0);
  expect(t.host.querySelector("#command-dock-drawer")?.textContent).toContain("Exit 1");
  expect(t.host.textContent).not.toContain("Done in");
});

it("5.2 lets Stop address a live run and keeps silent success compact", async () => {
  vi.useFakeTimers();
  const t = mount();
  await t.runs.refresh();
  await t.showRun({ kind: "running" }, 1);
  [...t.host.querySelectorAll("button")].find(button => button.textContent === "Stop")!.click();
  expect(t.dispatch).toHaveBeenCalledWith({ CmdlineStop: { run: 7 } });
  await t.showRun({ kind: "exited", code: 0 }, 2);
  expect(t.host.textContent).toContain("Done in 1.0 s");
  expect(t.host.querySelector("#command-dock-drawer")).toBeNull();
  await vi.advanceTimersByTimeAsync(3500);
  expect(t.host.textContent).not.toContain("Done in");
});

it("5.3 reveals the hidden dock on command until focus returns to the pane", async () => {
  const t = mount({ visible: false });
  expect(t.input()).toBeNull();
  t.dock.handleEntry("cmdline.focus");
  expect(document.activeElement).toBe(t.input());
  type(t.input(), "git log --one");
  key("Escape");
  expect(document.activeElement).toBe(t.pane);
  expect(t.input()).toBeNull();
  t.dock.handleEntry("cmdline.focus");
  expect(t.input().value).toBe("git log --one");
});

it("focuses the dock when a shortcut's clicked pane becomes active before core replies", async () => {
  const ui = mount();
  ui.pane.focus();
  // Pointer focus moves immediately. The workspace still reports the old side
  // until the panel.switch response and workspace query have landed.
  const current = ui.dock.entryGuard();
  ui.setScope(right);
  if (current(right)) ui.dock.handleEntry("cmdline.focus");

  expect(document.activeElement).toBe(ui.input());
  expect(ui.dock.scope()).toEqual(right);
});

it("drops a pending dock focus when DOM focus leaves the clicked list", () => {
  const ui = mount();
  const toolbar = document.createElement("button");
  document.body.append(toolbar);
  ui.pane.focus();
  const current = ui.dock.entryGuard();
  toolbar.focus();
  ui.setScope(right);
  if (current(right)) ui.dock.handleEntry("cmdline.focus");

  expect(document.activeElement).toBe(toolbar);
});

it.each([
  { id: "cmdline.history_open", key: "F8", modifiers: { altKey: true } },
  { id: "cmdline.recall_previous", key: "ArrowUp", modifiers: { ctrlKey: true } },
  { id: "cmdline.insert_name", key: "Enter", modifiers: { ctrlKey: true }, inserted: "clicked.txt" },
  { id: "cmdline.insert_path", key: "F9", modifiers: { altKey: true }, inserted: "/C/Users/clicked.txt" },
])("5.1 pointer chord $id waits through the clicked row landing", async ({ id, key, modifiers, inserted }) => {
  const ui = mount();
  ui.pane.focus();
  const current = ui.dock.entryGuard();
  const click = deferred<boolean>();
  let rightCursor = "previous.txt";
  chordQuery.mockReset().mockResolvedValue({ ChordResolution: { Command: { id } } });
  chordExecute.mockReset().mockImplementation(async () => inserted === undefined ? null : {
    CmdlineInsertText: inserted.replace("clicked.txt", rightCursor),
  });

  const delivered = new ChordResolver().feed(new KeyboardEvent("keydown", { key, ...modifiers }),
    async () => await click.promise && current(right)).then(outcome => {
      if (outcome.kind === "executed" && current(right)) ui.dock.handleEntry(outcome.id, outcome.dockInsert);
    });

  await settle();
  const callsBeforeSwitch = chordExecute.mock.calls.length;
  ui.setScope(right);
  await settle();
  const callsBeforeCursor = chordExecute.mock.calls.length;
  rightCursor = "clicked.txt";
  click.resolve(true);
  await delivered;
  await settle();

  expect([callsBeforeSwitch, callsBeforeCursor]).toEqual([0, 0]);
  expect(chordExecute).toHaveBeenCalledTimes(1);
  expect(document.activeElement).toBe(ui.input());
  if (id === "cmdline.history_open") expect(ui.host.querySelector('[aria-label="Command history"]')).not.toBeNull();
  if (id === "cmdline.recall_previous") expect(ui.input().value).toBe("cargo test");
  if (inserted !== undefined) expect(ui.input().value).toBe(inserted);
});

it.each(["failed click", "another folder", "focus moved"])("5.1 pointer chord skips core execution after %s", async reason => {
  const ui = mount();
  ui.pane.focus();
  const current = ui.dock.entryGuard();
  const click = deferred<boolean>();
  chordQuery.mockReset().mockResolvedValue({ ChordResolution: { Command: { id: "cmdline.insert_name" } } });
  chordExecute.mockReset().mockResolvedValue({ CmdlineInsertText: "wrong.txt" });
  const result = new ChordResolver().feed(new KeyboardEvent("keydown", { key: "Enter", ctrlKey: true }),
    async () => await click.promise && current(right));
  await settle();

  ui.setScope(reason === "another folder" ? { ...right, folder: "/other" } : right);
  if (reason === "focus moved") ui.pane.blur();
  click.resolve(reason !== "failed click");
  expect(await result).toEqual({ kind: "ignored" });
  expect(chordExecute).not.toHaveBeenCalled();
});
