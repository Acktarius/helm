#!/usr/bin/env node
/**
 * Product loop for `desktop-file-tools`, driven through the shipped CLI.
 *
 * `helm-cli workspace --root DIR` opens one real `helm_core::Workspace` and
 * routes every directive through `helm_core::dispatch` — the same gateway the
 * desktop shell uses for Copy/Cut/Paste, drag-out, external drops and
 * Properties. Nothing here is a stub: the assertions are bytes on disk, the
 * exact chosen set the export query hands a native clipboard or drag, and the
 * metadata a Properties panel would show.
 *
 * Loop:
 *   1. produce  — select awkwardly named files in a source directory and
 *                 export the chosen set (what a copy/drag-out hands the OS);
 *   2. consume  — import those exact native paths into the other pane's
 *                 captured destination through the ordinary operation queue;
 *   3. assert   — the destination holds the expected bytes, the sources are
 *                 untouched, and stale/malformed requests refuse instead of
 *                 silently landing somewhere else;
 *   4. inform   — `PrepareFileTool` for Properties, polled to a terminal
 *                 state, reports the real file's size and name.
 */
import { spawn } from "node:child_process";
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
import { dirname, join, resolve } from "node:path";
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

/** Names a naive shell pipeline would mangle; the loop must keep them exact. */
const FIXTURE = new Map([
  ["exact name.txt", "one — a space in the name\n"],
  ["r&d notes.txt", "two — an ampersand in the name\n"],
  ["ünïcode ✓.txt", "three — non-ASCII in the name\n"],
]);

function seedTree() {
  const root = mkdtempSync(join(tmpdir(), "helm-file-tools-e2e-"));
  const src = join(root, "src");
  const dst = join(root, "dst");
  mkdirSync(src);
  mkdirSync(dst);
  for (const [name, body] of FIXTURE) {
    writeFileSync(join(src, name), body);
  }
  return { root, src, dst };
}

function fail(message) {
  throw new Error(message);
}

function assertEqual(actual, expected, what) {
  const a = JSON.stringify(actual);
  const e = JSON.stringify(expected);
  if (a !== e) fail(`${what}: expected ${e}, got ${a}`);
}

/** One scripted `helm-cli workspace` session, driven directive by directive. */
class Session {
  constructor(root) {
    const store = mkdtempSync(join(tmpdir(), "helm-file-tools-store-"));
    const queue = join(store, "queue");
    mkdirSync(queue);
    this.child = spawn(
      cliBinary(),
      [
        "workspace",
        "--root",
        root,
        "--queue",
        queue,
        "--session-store",
        join(store, "session.toml"),
        "--settings-store",
        join(store, "settings.toml"),
        "--connections-store",
        join(store, "connections.toml"),
        "--hotlist-store",
        join(store, "hotlist.toml"),
      ],
      { cwd: REPO_ROOT, stdio: ["pipe", "pipe", "pipe"] },
    );
    this.stdout = "";
    this.stderr = "";
    this.pending = [];
    this.closed = false;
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
    this.consumed = 0;
  }

  #drain() {
    while (this.pending.length > 0) {
      const waiter = this.pending[0];
      const at = this.stdout.indexOf(waiter.prefix, this.consumed);
      if (at >= 0) {
        const end = this.stdout.indexOf("\n", at);
        if (end < 0 && !this.closed) return;
        const line = this.stdout.slice(
          at + waiter.prefix.length,
          end < 0 ? undefined : end,
        );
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

  /** Resolve with the JSON payload of the next `<prefix>: …` record. */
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

  /** Close stdin and wait for the process, returning its exit code. */
  async finish() {
    this.child.stdin.end();
    return this.exited;
  }
}

const jsonPath = (path) => JSON.stringify(path);

/** 1+2+4: export a chosen set, import it, then read its real metadata. */
async function produceConsumeAndInform({ src, dst }) {
  const cli = new Session(src);
  cli.send(`navigate ${jsonPath(src)}`, "exec select.all", "query export left");
  const exported = await cli.read("export");

  const names = exported.entries.map((entry) => entry.name).sort();
  assertEqual(names, [...FIXTURE.keys()].sort(), "exported chosen set");
  const sources = exported.entries.map((entry) => {
    if (typeof entry.os_path !== "string" || entry.os_path.length === 0) {
      fail(`export gave no native path for ${entry.name}`);
    }
    return entry.os_path;
  });
  for (const entry of exported.entries) {
    if (!existsSync(entry.os_path)) {
      fail(`exported native path does not exist: ${entry.os_path}`);
    }
  }

  cli.send("exec panel.switch", `navigate ${jsonPath(dst)}`, "query destination right");
  const destination = await cli.read("destination");
  assertEqual(destination.pane, "right", "captured destination pane");

  cli.send(
    `command ${JSON.stringify({
      ImportFiles: {
        destination,
        sources,
        intent: "Copy",
        conflict: "Fail",
        error: "Stop",
      },
    })}`,
  );

  // The destination now holds the exact bytes under the exact names, and the
  // sources are untouched — a move dressed as a copy would show up here.
  cli.send("exec nav.refresh", "exec cursor.first", "query export right");
  const landed = await cli.read("export");
  // With nothing selected the export is the cursor row alone — one entry, and
  // one of the files that just landed. Which name sorts first is the listing's
  // business, not this loop's.
  assertEqual(landed.entries.length, 1, "cursor fallback exports one entry");
  if (!FIXTURE.has(landed.entries[0].name)) {
    fail(`cursor fallback exported an unexpected file: ${landed.entries[0].name}`);
  }
  assertEqual(readdirSync(dst).sort(), [...FIXTURE.keys()].sort(), "destination listing");
  for (const [name, body] of FIXTURE) {
    assertEqual(readFileSync(join(dst, name), "utf8"), body, `destination bytes for ${name}`);
    assertEqual(readFileSync(join(src, name), "utf8"), body, `source bytes for ${name}`);
  }

  // 4: Properties for the row the cursor addresses, polled to a terminal
  // state, must report what the filesystem actually says.
  const source = {
    source_id: landed.source_id,
    pane: landed.pane,
    tab: landed.tab,
    generation: landed.generation,
    fallback_index: null,
  };
  cli.send(
    `command ${JSON.stringify({ PrepareFileTool: { source, purpose: "Properties" } })}`,
  );
  const started = await cli.read("result");
  const requestId = started?.FileToolStarted?.request_id;
  if (typeof requestId !== "number") {
    fail(`PrepareFileTool did not start a request: ${JSON.stringify(started)}`);
  }
  cli.send(`wait-file-tool ${requestId}`);
  const window = (await cli.read("result")).FileTool;
  assertEqual(window.state, "Ready", "file-tool terminal state");
  const informedName = window.rows[0].file.name;
  assertEqual(informedName, landed.entries[0].name, "reported file name");
  assertEqual(window.rows[0].metadata.kind, "File", "reported file kind");
  assertEqual(
    window.rows[0].metadata.size,
    statSync(join(dst, informedName)).size,
    "reported file size",
  );
  cli.send(`command ${JSON.stringify({ CloseFileTool: { request_id: requestId } })}`);

  const code = await cli.finish();
  if (code !== 0) fail(`loop session exited ${code}\n${cli.stderr}\n${cli.stdout}`);
  return { destination, sources };
}

/** 3: a stale destination and a malformed source must refuse, not redirect. */
async function refusalsDoNotLandFiles({ src, dst }, kind) {
  const cli = new Session(dst);
  cli.send("query destination left");
  const destination = await cli.read("destination");

  const sources =
    kind === "malformed" ?
      ["https://example.test/not-a-file"]
    : [join(src, [...FIXTURE.keys()][0])];
  if (kind === "stale") {
    // The captured destination now names a directory this pane left.
    cli.send(`navigate ${jsonPath(src)}`);
  }
  cli.send(
    `command ${JSON.stringify({
      ImportFiles: {
        destination,
        sources,
        intent: "Copy",
        conflict: "Fail",
        error: "Stop",
      },
    })}`,
  );
  const code = await cli.finish();
  if (code === 0) fail(`${kind} import was accepted (exit 0)`);
  if (cli.stdout.includes("JobQueued")) {
    fail(`${kind} import submitted a job:\n${cli.stdout}`);
  }
  return cli;
}

async function main() {
  const tree = seedTree();
  await produceConsumeAndInform(tree);

  // Both refusals run against a destination that already holds the imported
  // copies: the check is that nothing changed, in either directory.
  const before = {
    dst: readdirSync(tree.dst).sort(),
    src: readdirSync(tree.src).sort(),
  };
  for (const kind of ["stale", "malformed"]) {
    await refusalsDoNotLandFiles(tree, kind);
    assertEqual(readdirSync(tree.dst).sort(), before.dst, `destination after ${kind} refusal`);
    assertEqual(readdirSync(tree.src).sort(), before.src, `source after ${kind} refusal`);
    for (const [name, body] of FIXTURE) {
      assertEqual(
        readFileSync(join(tree.dst, name), "utf8"),
        body,
        `destination bytes after ${kind} refusal`,
      );
    }
  }

  console.log("DESKTOP_FILE_TOOLS_E2E_OK");
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
