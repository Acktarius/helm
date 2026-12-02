// Drive a fresh helm-tui.exe in a Windows ConPTY, with isolated stores.
// Set HELM_NODE_PTY_MODULE to an installed node-pty package directory when
// the package is outside Node's normal lookup paths.
import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { setTimeout as delay } from "node:timers/promises";

const require = createRequire(import.meta.url);
const [exePath, receiptPath] = process.argv.slice(2);
const cols = 110;
const rows = 26;
const ctrlO = "\x0f";
const ctrlP = "\x10";
const esc = "\x1b";
const enter = "\r";

function loadModules() {
  assert.equal(process.platform, "win32", "Native Windows ConPTY is required");
  assert(exePath && receiptPath, "Usage: node command-dock-conpty.mjs HELM_TUI_EXE EVIDENCE_DIR");
  const ptyLocation = process.env.HELM_NODE_PTY_MODULE;
  const xtermOverride = process.env.HELM_XTERM_HEADLESS_MODULE;
  const xtermLocation = xtermOverride ? resolve(xtermOverride) :
    ptyLocation ? join(dirname(resolve(ptyLocation)), "@xterm", "headless") : "@xterm/headless";
  try {
    return {
      pty: require(ptyLocation ? resolve(ptyLocation) : "node-pty"),
      Terminal: require(xtermLocation).Terminal,
    };
  } catch (error) {
    throw new Error("ConPTY journey unavailable. Set HELM_NODE_PTY_MODULE and HELM_XTERM_HEADLESS_MODULE to installed modules.", { cause: error });
  }
}

async function nativeJourney(name, root, shell, action) {
  const { pty, Terminal } = loadModules();
  const evidence = resolve(receiptPath);
  await mkdir(evidence, { recursive: true });
  const dir = join(root, name);
  await mkdir(dir);
  const stores = join(dir, "stores");
  const cwd = join(dir, "workspace");
  await mkdir(stores);
  await mkdir(join(cwd, "right-dock-folder"), { recursive: true });
  const left = join(cwd, "left-dock-folder");
  await mkdir(left);
  await writeFile(join(left, "left-marker.txt"), "");
  await writeFile(join(cwd, "right-dock-folder", "right-marker.txt"), "");
  const env = {
    ...process.env,
    HELM_SHELL: shell,
    HELM_QUEUE_DIR: join(stores, "queue"),
    HELM_SETTINGS_FILE: join(stores, "settings.toml"),
    HELM_KEYMAP_FILE: join(stores, "keymap.toml"),
    HELM_HOTLIST_FILE: join(stores, "hotlist.toml"),
    HELM_CONNECTIONS_FILE: join(stores, "connections.toml"),
    HELM_SAVED_SEARCHES_FILE: join(stores, "saved-searches.json"),
    HELM_FOLDER_SUGGESTIONS_FILE: join(stores, "folder-suggestions.toml"),
    HELM_SFTP_KNOWN_HOSTS: join(stores, "known_hosts"),
  };
  const screen = new Terminal({ cols, rows, allowProposedApi: true });
  const term = pty.spawn(resolve(exePath), [left], { cols, rows, cwd, env, useConpty: true });
  const raw = [];
  let exit;
  let painted = Promise.resolve();
  const data = term.onData((chunk) => {
    raw.push(chunk);
    // Write directly to xterm's queue. In particular, preserve alternate
    // screen transitions and erase sequences in the Windows console stream.
    painted = new Promise((done) => screen.write(chunk, done));
  });
  const status = term.onExit((event) => { exit = event; });

  const text = () => Array.from({ length: rows }, (_, y) =>
    screen.buffer.active.getLine(screen.buffer.active.viewportY + y)?.translateToString(true) ?? ""
  ).join("\n");
  async function waitFor(label, ready) {
    for (let i = 0; i < 600; i += 1) {
      await painted;
      if (ready(text())) return;
      if (exit) throw new Error(label + ": exited " + JSON.stringify(exit) + "\n" + text());
      await delay(50);
    }
    throw new Error(label + ": timeout\n" + text());
  }
  async function capture(label) {
    await painted;
    await writeFile(join(evidence, name + "-" + label + ".txt"), text() + "\n");
    const buffer = screen.buffer.active;
    await writeFile(join(evidence, name + "-" + label + ".cells.json"), JSON.stringify({
      cols, rows, screen: buffer.type, cursor: [buffer.cursorX, buffer.cursorY],
      lines: text().split("\n"),
      reverseVideoRows: Array.from({ length: rows }, (_, y) => y).filter((y) => {
        const line = buffer.getLine(buffer.viewportY + y);
        return line && Array.from({ length: cols }, (_, x) => line.getCell(x)?.isInverse()).some(Boolean);
      }),
    }, null, 2) + "\n");
  }
  function send(input) {
    term.write(input);
  }
  async function focus() {
    send(ctrlO);
    await waitFor("Ctrl+O entered dock", (s) => s.includes("Esc  Pane"));
  }
  async function sendLine(line) {
    send(line);
    await waitFor("typed dock line", (s) => s.includes(line.slice(-25)));
  }
  async function runAttached() {
    send(esc);
    await waitFor("left dock editor before opening Commands", (s) => !s.includes("Esc  Pane"));
    send(ctrlP);
    await waitFor("opened Commands", (s) => s.includes("Commands"));
    send("cmdline.run_in_terminal");
    await waitFor("found attached command", (s) => s.includes("cmdline.run_in_terminal"));
    send(enter);
  }
  try {
    await waitFor("both file panes", (s) => s.includes("left-marker.txt"));
    await action({ capture, waitFor, send, focus, sendLine, runAttached, cwd });
    send("q");
    for (let i = 0; i < 100 && !exit; i += 1) await delay(30);
    assert.equal(exit?.exitCode, 0, "Helm quit through its pane shortcut");
  } finally {
    if (!exit) {
      term.kill();
      for (let i = 0; i < 200 && !exit; i += 1) await delay(30);
    }
    data.dispose();
    status.dispose();
    screen.dispose();
    await writeFile(join(evidence, name + ".ansi"), raw.join(""));
  }
}

async function main() {
  loadModules();
  const root = await mkdtemp(join(tmpdir(), "helm-dock-"));
  const shell = join(process.env.SystemRoot, "System32", "cmd.exe");
  try {
    await nativeJourney("dock", root, shell, async ({ capture, waitFor, send, focus, sendLine, runAttached, cwd }) => {
      send("\t");
      await focus();
      await sendLine("cd ../right-dock-folder");
      send(enter);
      await waitFor("right pane navigated", (s) => s.includes("right-marker.txt") && !s.includes("Esc  Pane"));
      await capture("panes-before");
      await focus();
      await sendLine("echo hello");
      await capture("draft");
      send(enter);
      await waitFor("captured output and exit", (s) =>
        s.includes("Command Output") && s.includes("Exited 0") && s.split("\n").some((line) => line.trim() === "hello"));
      await capture("output");
      send(esc);
      await waitFor("Esc restored panes", (s) =>
        s.includes("left-marker.txt") && s.includes("right-marker.txt") &&
        s.includes("right-dock-folder >") && !s.includes("Command Output"));
      await capture("panes-after");
      await focus();
      await sendLine('set /p "answer=interactive-ready:" & if defined answer echo accepted>interactive-result.txt');
      await runAttached();
      await waitFor("attached child receives a real terminal", (s) => s.includes("interactive-ready:") && !s.includes("Esc  Pane"));
      await capture("attached-input");
      send("reply\r");
      await waitFor("attached success restored panes", (s) => s.includes("interactive-result.txt") && !s.includes("interactive-ready:"));
      assert.match(await readFile(join(cwd, "right-dock-folder", "interactive-result.txt"), "utf8"), /^accepted/);
      await capture("attached-return");
      await focus();
      await sendLine("ping -n 45 127.0.0.1");
      await runAttached();
      await waitFor("interrupt fixture running", (s) => s.includes("127.0.0.1") && !s.includes("left-marker.txt"));
      send("\x03");
      await waitFor("Ctrl+C stopped child and restored Helm", (s) => s.includes("left-marker.txt") && !s.includes("127.0.0.1"));
      await capture("attached-interrupted");
      await focus();
      await sendLine("cd ..");
      send(enter);
      await waitFor("returned to pane on the right", (s) => !s.includes("right-marker.txt") && !s.includes("Esc  Pane"));
    });

    const badShell = join(root, "unlaunchable", "cmd.exe");
    await mkdir(dirname(badShell));
    await writeFile(badShell, "not a Windows executable");
    await nativeJourney("failed-launch", root, badShell, async ({ capture, waitFor, send, focus, sendLine, runAttached }) => {
      await focus();
      await sendLine("echo never-started");
      await runAttached();
      const launchError = /cannot spawn terminal|launch failed/;
      await waitFor("failed launch restored TUI and reported the error", (s) => launchError.test(s));
      await capture("restore");
      send(esc);
      await waitFor("Esc returned to working panes", (s) => s.includes("left-marker.txt") && !launchError.test(s));
    });
    const binary = resolve(exePath);
    const hash = createHash("sha256");
    for await (const chunk of createReadStream(binary)) hash.update(chunk);
    await writeFile(join(resolve(receiptPath), "result.json"), JSON.stringify({
      transport: "Windows ConPTY", binary, sha256: hash.digest("hex"),
      capturedHello: true, returnedToRightPane: true,
      interactiveInput: true, cwdSideEffect: true, restoredAfterCtrlC: true, restoredAfterLaunchFailure: true,
    }, null, 2) + "\n");
    console.log("Native ConPTY Command Dock journey passed");
  } finally {
    await rm(root, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 });
  }
}

main().then(() => process.exit(0), (error) => {
  console.error(error);
  process.exit(1);
});
