import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const frontend = fileURLToPath(new URL("..", import.meta.url));
const sourceRoot = join(frontend, "src");
const audit = join(frontend, "scripts/core-command-boundary-audit.mjs");
const expected = join(sourceRoot, "core-command-boundary.inventory.json");
// Each test spawns the full TypeScript-AST audit as a child process (~2 s alone, 5 s+ under a
// loaded full-suite run), so the default 5 s vitest timeout is sized for in-process tests only.
vi.setConfig({ testTimeout: 60_000 });
const temporary: string[] = [];

function run(root = sourceRoot) {
  return spawnSync(process.execPath, [audit, "--check", "--root", root, "--expected", expected], {
    cwd: frontend,
    encoding: "utf8",
  });
}
function mutatedRoot(): string {
  const parent = mkdtempSync(join(tmpdir(), "helm-command-audit-"));
  temporary.push(parent);
  const root = join(parent, "src");
  cpSync(sourceRoot, root, { recursive: true });
  return root;
}
function add(root: string, name: string, text: string): void {
  writeFileSync(join(root, name), text);
}
function expectRejected(root: string, diagnostic?: string): void {
  const result = run(root);
  expect(result.status, "a production mutation unexpectedly passed the AST audit").toBe(1);
  if (diagnostic !== undefined) expect(`${result.stdout}${result.stderr}`).toContain(diagnostic);
}
afterEach(() => temporary.splice(0).forEach((path) => rmSync(path, { recursive: true, force: true })));

describe("mandatory TypeScript-AST CoreCommandGateway boundary", () => {
  it("matches the committed exact production inventory", () => {
    const result = run();
    expect(result.status, `${result.stdout}${result.stderr}`).toBe(0);
  });

  it("inventories the shared gateway object and every production addressed call", () => {
    const inventory = JSON.parse(readFileSync(expected, "utf8")) as {
      gatewayImports: Array<{ file: string; imported: string; local: string }>;
      gatewayCalls: Array<{ file: string; imported: string; local: string }>;
      gatewayReferences: Array<{ file: string; imported: string; local: string }>;
    };
    expect(inventory.gatewayImports).toContainEqual(expect.objectContaining({ file: "main.tsx", imported: "coreCommands", local: "coreCommands" }));
    expect(inventory.gatewayReferences).toContainEqual(expect.objectContaining({ file: "main.tsx", imported: "coreCommands", local: "coreCommands" }));
    expect(inventory.gatewayCalls.filter(({ imported }) => imported === "addressed")).toEqual([
      expect.objectContaining({ file: "panel/filePanelSortOrchestrator.ts", local: "options.commandGateway.addressed" }),
      expect.objectContaining({ file: "panel/paneChromeController.ts", local: "gateway.addressed" }),
      expect.objectContaining({ file: "panel/paneChromeController.ts", local: "gateway.addressed" }),
      expect.objectContaining({ file: "panel/paneChromeController.ts", local: "gateway.addressed" }),
    ]);
  });

  it("rejects one additional production addressed call as an exact inventory change", () => {
    const root = mutatedRoot();
    const path = join(root, "panel/paneChromeController.ts");
    const before = readFileSync(path, "utf8");
    const needle = "const outcome = await gateway.addressed({";
    expect(before).toContain(needle);
    writeFileSync(path, before.replace(needle, "void gateway.addressed({} as never);\n  const outcome = await gateway.addressed({"));
    expectRejected(root, basename(expected));
  });

  it("rejects a single-quoted direct raw dispatch", () => {
    const root = mutatedRoot();
    add(root, "bypass.ts", "import { invoke } from '@tauri-apps/api/core';\nvoid invoke('dispatch_command', { command: 'Refresh' });\n");
    expectRejected(root, "dispatch_command is allowed only in coreCommandBridge.ts");
  });

  it("inventories an aliased invoke import and rejects the unapproved call", () => {
    const root = mutatedRoot();
    add(root, "bypass.ts", 'import { invoke as shellCall } from "@tauri-apps/api/core";\nvoid shellCall("workspace");\n');
    expectRejected(root, "production command inventory differs");
  });

  it.each([
    ['const name = "dispatch_command"; void invoke(name, {});'],
    ['void invoke("dispatch_" + "command", {});'],
  ])("fails closed on a dynamic or concatenated invoke first argument", (call) => {
    const root = mutatedRoot();
    add(root, "bypass.ts", `import { invoke } from "@tauri-apps/api/core";\n${call}\n`);
    expectRejected(root, "invoke command must be a string literal");
  });

  it("inventories gateway import aliases and their calls", () => {
    const root = mutatedRoot();
    add(root, "bypass.ts", 'import { dispatch as send } from "./coreCommandGateway";\nvoid send("Refresh");\n');
    expectRejected(root, "production command inventory differs");
  });

  it("rejects a second raw sender import", () => {
    const root = mutatedRoot();
    add(root, "bypass.ts", 'import { sendCoreCommand } from "./coreCommandBridge";\nvoid sendCoreCommand("Refresh");\n');
    expectRejected(root, "raw bridge import is forbidden outside coreCommandGateway.ts");
  });

  it("rejects a second production gateway instance", () => {
    const root = mutatedRoot();
    add(root, "bypass.ts", 'import { CoreCommandGateway } from "./coreCommandGateway";\nconst other = new CoreCommandGateway(async () => null);\nvoid other;\n');
    expectRejected(root, "expected exactly one production new CoreCommandGateway");
  });

  it("rejects a second production gateway instance imported under an alias", () => {
    const root = mutatedRoot();
    add(root, "bypass.ts", 'import { CoreCommandGateway as Gateway } from "./coreCommandGateway";\nconst other = new Gateway(async () => null);\nvoid other;\n');
    expectRejected(root, "expected exactly one production new CoreCommandGateway");
  });

  it.each([
    "@tauri-apps/api/core",
    "./coreCommandBridge",
    "./coreCommandGateway",
  ])("rejects dynamic import of command boundary module %s", (specifier) => {
    const root = mutatedRoot();
    add(root, "bypass.ts", `export async function bypass() { return import("${specifier}"); }\n`);
    expectRejected(root, "dynamic import or require of a command transport boundary is forbidden");
  });

  it("rejects a raw invoke obtained through a dynamic Tauri core import", () => {
    const root = mutatedRoot();
    add(root, "bypass.ts", 'export async function bypass(command: unknown) {\n  const { invoke } = await import("@tauri-apps/api/core");\n  return invoke("dispatch_command", { command });\n}\n');
    expectRejected(root, "dynamic import or require of a command transport boundary is forbidden");
  });

  it.each([
    "@tauri-apps/api/core",
    "./coreCommandBridge",
    "./coreCommandGateway",
  ])("rejects require of command boundary module %s", (specifier) => {
    const root = mutatedRoot();
    add(root, "bypass.ts", `declare function require(name: string): unknown;\nvoid require("${specifier}");\n`);
    expectRejected(root, "dynamic import or require of a command transport boundary is forbidden");
  });

  it("does not reject an unrelated dynamic import", () => {
    const root = mutatedRoot();
    add(root, "utility.ts", 'export async function utility() { return import("./coreError"); }\n');
    const result = run(root);
    expect(result.status, `${result.stdout}${result.stderr}`).toBe(0);
  });

  it("rejects a dispatch_command string literal outside the bridge", () => {
    const root = mutatedRoot();
    add(root, "bypass.ts", 'export const rawCommand = "dispatch_command";\n');
    expectRejected(root, "dispatch_command is allowed only in coreCommandBridge.ts");
  });

  it("rejects deleting or replacing an inventoried gateway dispatch with a no-op", () => {
    const root = mutatedRoot();
    const path = join(root, "overlays/setting-controls.ts");
    const before = readFileSync(path, "utf8");
    const needle = "await dispatch({ UpdateSettings: patch });";
    expect(before).toContain(needle);
    writeFileSync(path, before.replace(needle, "void ({ UpdateSettings: patch });"));
    expectRejected(root, basename(expected));
  });
});
