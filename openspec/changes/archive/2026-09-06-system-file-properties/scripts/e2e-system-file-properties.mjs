#!/usr/bin/env node
/**
 * Product loop for `system-file-properties`, driven through the shipped CLI.
 *
 * `helm-cli workspace --root DIR` opens one real `helm_core::Workspace` and
 * routes every directive through `helm_core::dispatch` — the same gateway the
 * desktop shell uses. `query properties-route <pane>` is the production
 * `Query::PropertiesRoute` the desktop asks before it opens anything, so the
 * decision under test here is the shipped one, not a description of it.
 *
 * Nothing is stubbed. The route the loop asserts comes from a real chosen set
 * over real files, a real archive mount for the entries that have no OS path,
 * and the real `org.freedesktop.FileManager1` availability probe against
 * whatever session bus the process was given.
 *
 * Loop:
 *   1. system    — an all-local chosen set routes to the OS dialog, and the
 *                  handed-over paths are exactly the chosen files' OS paths;
 *   2. no-path   — a set whose entries live inside a mounted archive has no OS
 *                  path to hand over, so it routes to Helm's dialog and says
 *                  why;
 *   3. mixed     — a set with some entries that have OS paths and some that do
 *                  not falls back *whole*: nothing is split off, nothing is
 *                  dropped to make the system route apply;
 *   4. unreachable — with the session bus gone the route is not promised; the
 *                  probe is a runtime check, not a compile-time assumption;
 *   5. inert     — asking opens no window and changes nothing on disk.
 *
 * Requires a session bus with an `org.freedesktop.FileManager1` implementation
 * running or activatable (step 1 asserts the *system* route). Step 5's window
 * check needs `wmctrl` and an X display; without them it still asserts the
 * filesystem is untouched and says the window half was skipped.
 */
import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = resolve(here, "../../../..");

function cliBinary() {
  const explicit = process.env.HELM_CLI_BIN;
  if (explicit) return resolve(explicit);
  for (const profile of ["debug", "release"]) {
    const candidate = resolve(REPO_ROOT, `target/${profile}/helm-cli`);
    if (existsSync(candidate)) return candidate;
  }
  throw new Error("no helm-cli binary — build with: cargo build -p helm-cli");
}

/** Every fallback reason opens with this — `FALLBACK_REASON` in core. */
const FALLBACK_SENTENCE = "System dialog unavailable for these files";

/** Names a naive shell pipeline would mangle; the route must keep them exact. */
const LOCAL_FILES = new Map([
  ["exact ü & name.txt", "one — a space and non-ASCII in the name\n"],
  ["r&d 'notes'.txt", "two — an ampersand and quotes in the name\n"],
]);
/** The archive's single member — no OS path exists for it, by construction. */
const ARCHIVE_MEMBER = "inside ü & name.txt";
const ARCHIVE_NAME = "bundle.zip";

function fail(message) {
  throw new Error(message);
}

function assertEqual(actual, expected, what) {
  const a = JSON.stringify(actual);
  const e = JSON.stringify(expected);
  if (a !== e) fail(`${what}: expected ${e}, got ${a}`);
}

function assertTrue(condition, what) {
  if (!condition) fail(what);
}

// ---- fixture ---------------------------------------------------------------

const CRC_TABLE = (() => {
  const table = new Int32Array(256);
  for (let n = 0; n < 256; n += 1) {
    let c = n;
    for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c;
  }
  return table;
})();

function crc32(buffer) {
  let c = 0xffffffff;
  for (const byte of buffer) c = CRC_TABLE[(c ^ byte) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

/**
 * A real, stored (uncompressed) zip holding one member. Written by hand so the
 * loop needs no `zip` binary and no npm dependency; Helm sniffs the `PK\3\4`
 * magic and mounts it with the shipped `ZipArchiveProvider`.
 */
function storedZip(memberName, body) {
  const name = Buffer.from(memberName, "utf8");
  const data = Buffer.from(body, "utf8");
  const crc = crc32(data);
  // Bit 11 of the general-purpose flags marks the name as UTF-8.
  const local = Buffer.alloc(30);
  local.writeUInt32LE(0x04034b50, 0);
  local.writeUInt16LE(20, 4);
  local.writeUInt16LE(0x0800, 6);
  local.writeUInt16LE(0, 8);
  local.writeUInt32LE(crc, 14);
  local.writeUInt32LE(data.length, 18);
  local.writeUInt32LE(data.length, 22);
  local.writeUInt16LE(name.length, 26);
  const central = Buffer.alloc(46);
  central.writeUInt32LE(0x02014b50, 0);
  central.writeUInt16LE(20, 4);
  central.writeUInt16LE(20, 6);
  central.writeUInt16LE(0x0800, 8);
  central.writeUInt16LE(0, 10);
  central.writeUInt32LE(crc, 16);
  central.writeUInt32LE(data.length, 20);
  central.writeUInt32LE(data.length, 24);
  central.writeUInt16LE(name.length, 28);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(1, 8);
  end.writeUInt16LE(1, 10);
  end.writeUInt32LE(central.length + name.length, 12);
  end.writeUInt32LE(local.length + name.length + data.length, 16);
  return Buffer.concat([local, name, data, central, name, end]);
}

function seedTree() {
  const root = mkdtempSync(join(tmpdir(), "helm-properties-e2e-"));
  const pane = join(root, "pane");
  mkdirSync(pane);
  for (const [name, body] of LOCAL_FILES) writeFileSync(join(pane, name), body);
  writeFileSync(
    join(pane, ARCHIVE_NAME),
    storedZip(ARCHIVE_MEMBER, "a member no OS path can address\n"),
  );
  return { root, pane };
}

/** Every file under `dir`, with its exact bytes — the "nothing changed" proof. */
function snapshotTree(dir) {
  const seen = [];
  const walk = (at) => {
    for (const name of readdirSync(at).sort()) {
      const full = join(at, name);
      const stat = statSync(full);
      if (stat.isDirectory()) {
        seen.push([relative(dir, full), "dir", 0, 0, ""]);
        walk(full);
      } else {
        seen.push([
          relative(dir, full),
          "file",
          stat.size,
          stat.mtimeMs,
          createHash("sha256").update(readFileSync(full)).digest("hex"),
        ]);
      }
    }
  };
  walk(dir);
  return seen;
}

/** Open window titles, or `null` when this host cannot be asked. */
function windowTitles() {
  const result = spawnSync("wmctrl", ["-l"], { encoding: "utf8" });
  if (result.error || result.status !== 0) return null;
  return result.stdout
    .split("\n")
    .filter((line) => line.trim().length > 0)
    .map((line) => line.split(/\s+/).slice(3).join(" "))
    .sort();
}

// ---- one scripted CLI session ----------------------------------------------

class Session {
  constructor(root, env = {}) {
    const store = mkdtempSync(join(tmpdir(), "helm-properties-store-"));
    this.child = spawn(
      cliBinary(),
      [
        "workspace",
        "--root",
        root,
        "--session-store",
        join(store, "session.toml"),
        "--settings-store",
        join(store, "settings.toml"),
        "--connections-store",
        join(store, "connections.toml"),
        "--hotlist-store",
        join(store, "hotlist.toml"),
      ],
      { cwd: REPO_ROOT, stdio: ["pipe", "pipe", "pipe"], env: { ...process.env, ...env } },
    );
    this.stdout = "";
    this.stderr = "";
    this.pending = [];
    this.closed = false;
    this.consumed = 0;
    this.child.stdout.setEncoding("utf8");
    this.child.stderr.setEncoding("utf8");
    this.child.stdout.on("data", (chunk) => {
      this.stdout += chunk;
      this.#drain();
    });
    this.child.stderr.on("data", (chunk) => {
      this.stderr += chunk;
    });
    this.exited = new Promise((resolveExit) => {
      this.child.on("close", (code) => {
        this.closed = true;
        this.code = code ?? 1;
        this.#drain();
        resolveExit(this.code);
      });
    });
  }

  #drain() {
    while (this.pending.length > 0) {
      const waiter = this.pending[0];
      const at = this.stdout.indexOf(waiter.prefix, this.consumed);
      if (at >= 0) {
        const end = this.stdout.indexOf("\n", at);
        if (end < 0 && !this.closed) return;
        const line = this.stdout.slice(at + waiter.prefix.length, end < 0 ? undefined : end);
        this.consumed = end < 0 ? this.stdout.length : end + 1;
        this.pending.shift();
        waiter.resolve(line);
        continue;
      }
      if (this.closed) {
        this.pending.shift();
        waiter.reject(
          new Error(
            `CLI exited (${this.code}) before printing \`${waiter.prefix}\`\n` +
              `stdout:\n${this.stdout}\nstderr:\n${this.stderr}`,
          ),
        );
        continue;
      }
      return;
    }
  }

  send(...directives) {
    if (this.closed) fail("CLI already exited");
    this.child.stdin.write(`${directives.join("\n")}\n`);
  }

  /** The JSON payload of the next `<prefix>: …` record. */
  read(prefix) {
    return new Promise((resolveRead, rejectRead) => {
      this.pending.push({
        prefix: `${prefix}: `,
        resolve: (text) => resolveRead(JSON.parse(text)),
        reject: rejectRead,
      });
      this.#drain();
    });
  }

  /** The raw text of the next `<prefix>: …` record (not every record is JSON). */
  readText(prefix) {
    return new Promise((resolveRead, rejectRead) => {
      this.pending.push({ prefix: `${prefix}: `, resolve: resolveRead, reject: rejectRead });
      this.#drain();
    });
  }

  async finish() {
    this.child.stdin.end();
    const code = await this.exited;
    if (code !== 0) fail(`CLI session exited ${code}\n${this.stderr}\n${this.stdout}`);
    return code;
  }
}

const jsonPath = (path) => JSON.stringify(path);

/** Wait for the pane's listing to be complete before choosing anything. */
async function settled(cli, pane) {
  cli.send(`query window ${pane}`);
  const window = await cli.read("window");
  assertTrue(window.complete, `${pane} listing did not complete: ${JSON.stringify(window)}`);
  return window;
}

async function chosenRoute(cli, pane) {
  cli.send(`query export ${pane}`, `query properties-route ${pane}`);
  const chosen = await cli.read("export");
  const route = await cli.read("properties-route");
  return { chosen, route };
}

// ---- 1: an all-local chosen set takes the system route ----------------------

async function allLocalTakesTheSystemRoute(tree) {
  const cli = new Session(tree.pane);
  await settled(cli, "left");
  cli.send("exec select.all");
  const { chosen, route } = await chosenRoute(cli, "left");

  // Discriminating fixture: the set is all-local only if every entry really
  // carries an OS path. If any were missing this would be the mixed case.
  assertEqual(
    chosen.entries.map((entry) => entry.name).sort(),
    [ARCHIVE_NAME, ...LOCAL_FILES.keys()].sort(),
    "chosen set",
  );
  const osPaths = chosen.entries.map((entry) => entry.os_path);
  assertTrue(
    osPaths.every((path) => typeof path === "string" && path.length > 0),
    `fixture is not all-local: ${JSON.stringify(osPaths)}`,
  );

  if (route.route !== "System") {
    fail(
      "an all-local chosen set did not take the system route — this host needs a " +
        "session bus with an org.freedesktop.FileManager1 implementation running " +
        `or activatable. Got: ${JSON.stringify(route)}`,
    );
  }
  assertEqual(route.reason, null, "system route carries no fallback reason");
  // Exactly the chosen files, byte for byte: no re-resolved, quoted or
  // percent-encoded form, and nothing added or dropped.
  assertEqual([...route.paths].sort(), [...osPaths].sort(), "handed-over OS paths");
  for (const path of route.paths) {
    assertTrue(existsSync(path), `handed-over path does not exist on disk: ${path}`);
  }

  // Asking twice answers twice: the question has no side effect to spend.
  cli.send("query properties-route left");
  assertEqual(await cli.read("properties-route"), route, "repeat answer");
  await cli.finish();
  return route;
}

// ---- 2: entries with no OS path fall back, and say why ----------------------

async function noOsPathFallsBackWithAReason(tree) {
  const cli = new Session(tree.pane);
  await settled(cli, "left");
  // Enter the archive through the shipped navigation path: cursor onto the
  // zip, then `nav.enter`, which sniffs and mounts it.
  cli.send("exec cursor.first", "query cursor left");
  assertEqual(await cli.readText("cursor"), ARCHIVE_NAME, "cursor row before entering");
  cli.send("exec nav.enter", "query path left");
  assertEqual(
    await cli.readText("path"),
    join(tree.pane, ARCHIVE_NAME),
    "pane path after entering the archive",
  );
  await settled(cli, "left");
  cli.send("exec select.all");
  const { chosen, route } = await chosenRoute(cli, "left");

  assertEqual(chosen.entries.map((entry) => entry.name), [ARCHIVE_MEMBER], "archive members");
  assertTrue(
    chosen.entries.every((entry) => entry.os_path === null),
    `archive members must have no OS path: ${JSON.stringify(chosen.entries)}`,
  );
  assertEqual(route.route, "Fallback", "route for a set with no OS paths");
  assertTrue(
    typeof route.reason === "string" && route.reason.startsWith(FALLBACK_SENTENCE),
    `fallback reason must open with the shared sentence: ${JSON.stringify(route.reason)}`,
  );
  assertTrue(
    route.reason.includes(ARCHIVE_MEMBER),
    `fallback reason must name the entry the user can recognise: ${JSON.stringify(route.reason)}`,
  );
  assertEqual(route.paths, [], "a fallback hands over nothing");
  await cli.finish();
}

// ---- 3: a mixed set falls back whole -----------------------------------------

async function aMixedSetFallsBackWhole(tree) {
  const cli = new Session(tree.pane);
  await settled(cli, "left");
  // Left pane sits inside the archive, so the mount stays alive; the right
  // pane then lists the same directory, where `bundle.zip` is now a mount
  // point with no OS path while its neighbours still have theirs.
  cli.send("exec cursor.first", "exec nav.enter", "query path left");
  assertEqual(await cli.readText("path"), join(tree.pane, ARCHIVE_NAME), "left pane inside archive");
  cli.send("exec panel.switch", `navigate ${jsonPath(tree.pane)}`);
  await settled(cli, "right");
  cli.send("exec select.all");
  const { chosen, route } = await chosenRoute(cli, "right");

  // The fixture must actually be mixed — losers differ from winners.
  const withPath = chosen.entries.filter((entry) => typeof entry.os_path === "string");
  const withoutPath = chosen.entries.filter((entry) => entry.os_path === null);
  assertTrue(withPath.length > 0, `no entry has an OS path: ${JSON.stringify(chosen.entries)}`);
  assertTrue(
    withoutPath.length > 0,
    `no entry is missing an OS path: ${JSON.stringify(chosen.entries)}`,
  );
  assertEqual(withoutPath.map((entry) => entry.name), [ARCHIVE_NAME], "the entry with no OS path");

  assertEqual(route.route, "Fallback", "a mixed set must not take the system route");
  assertTrue(
    typeof route.reason === "string" && route.reason.startsWith(FALLBACK_SENTENCE),
    `mixed fallback reason: ${JSON.stringify(route.reason)}`,
  );
  assertTrue(
    route.reason.includes(ARCHIVE_NAME),
    `mixed fallback must name the offending entry: ${JSON.stringify(route.reason)}`,
  );
  // Not one dialog for the local files and another for the rest: the set is
  // never split, and no entry is dropped to make the system route apply.
  assertEqual(route.paths, [], "a mixed set hands over nothing");
  for (const entry of withPath) {
    assertTrue(
      !route.paths.includes(entry.os_path),
      `the local part of a mixed set leaked to the system dialog: ${entry.os_path}`,
    );
  }
  await cli.finish();
}

// ---- 4: availability is a runtime check --------------------------------------

async function anUnreachableRouteIsNotPromised(tree) {
  const cli = new Session(tree.pane, {
    DBUS_SESSION_BUS_ADDRESS: "unix:path=/nonexistent/helm-properties-e2e-bus",
  });
  await settled(cli, "left");
  cli.send("exec select.all");
  const { chosen, route } = await chosenRoute(cli, "left");

  // Same all-local set that took the system route in step 1 — only the
  // session bus changed, so the difference is the runtime probe.
  assertTrue(
    chosen.entries.every((entry) => typeof entry.os_path === "string"),
    `fixture is not all-local: ${JSON.stringify(chosen.entries)}`,
  );
  assertEqual(route.route, "Fallback", "route with no reachable session bus");
  assertTrue(
    typeof route.reason === "string" && route.reason.startsWith(FALLBACK_SENTENCE),
    `unreachable fallback reason: ${JSON.stringify(route.reason)}`,
  );
  assertTrue(
    route.reason.includes("session bus is unreachable"),
    `the reason must say the route is not there: ${JSON.stringify(route.reason)}`,
  );
  assertEqual(route.paths, [], "an unreachable route hands over nothing");
  await cli.finish();
}

// ---- 5: asking opens nothing and changes nothing -------------------------------

async function askingIsInert(tree) {
  const beforeTree = snapshotTree(tree.root);
  const beforeWindows = windowTitles();

  const cli = new Session(tree.pane);
  await settled(cli, "left");
  cli.send("exec select.all");
  const answers = [];
  for (let n = 0; n < 3; n += 1) {
    cli.send("query properties-route left");
    answers.push(await cli.read("properties-route"));
  }
  // …and again for the fallback route, so both branches are exercised inert.
  cli.send("exec cursor.first", "exec nav.enter");
  await settled(cli, "left");
  cli.send("exec select.all", "query properties-route left");
  const fallback = await cli.read("properties-route");
  await cli.finish();

  assertEqual(answers[1], answers[0], "second answer");
  assertEqual(answers[2], answers[0], "third answer");
  assertEqual(answers[0].route, "System", "the inert check must exercise the system route");
  assertEqual(fallback.route, "Fallback", "the inert check must exercise the fallback route too");

  assertEqual(snapshotTree(tree.root), beforeTree, "the tree after asking the route");

  const afterWindows = windowTitles();
  if (beforeWindows === null || afterWindows === null) {
    console.log("note: no wmctrl/X display — window check skipped, disk check still asserted");
    return;
  }
  const opened = afterWindows.filter((title) => !beforeWindows.includes(title));
  assertEqual(opened, [], "windows that appeared while asking the route");
}

async function main() {
  const tree = seedTree();
  await allLocalTakesTheSystemRoute(tree);
  await noOsPathFallsBackWithAReason(tree);
  await aMixedSetFallsBackWhole(tree);
  await anUnreachableRouteIsNotPromised(tree);
  await askingIsInert(tree);
  console.log("SYSTEM_FILE_PROPERTIES_E2E_OK");
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
