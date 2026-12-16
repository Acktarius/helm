// Run against helm-cli on PATH. Only the private fixture is enrolled.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, writeFileSync, readdirSync, rmSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const base = mkdtempSync(join(tmpdir(), "helm-protection-"));
const config = join(base, "private");
const projects = join(base, "projects");
const run = (...args) => JSON.parse(execFileSync("helm-cli", [
  "managed", "--config-dir", config, "--json", "protect", ...args,
], { encoding: "utf8" }));
try {
  mkdirSync(projects);
  const configure = ["configure", "--manual", "--watch", projects, "--keep-free", "15G"];
  const preview = run(...configure, "--dry-run");
  assert.equal(preview.drives[0].reserve, 15 * 2 ** 30);
  assert.equal(existsSync(config), false);
  run(...configure, "--yes");
  assert.equal(run("status").scheduled, false);
  for (const dir of ["target", "node_modules", "npm-cache", "sccache", "user-temp"]) {
    mkdirSync(join(projects, dir));
    writeFileSync(join(projects, dir, "source.txt"), "preserve");
  }
  const report = run("scan");
  assert.ok(report.total >= 5);
  assert.ok(report.items.every(item => !item.eligible));
  assert.equal(run("clean", "--dry-run").removed, 0);
  assert.equal(readdirSync(projects).length, 5);
  assert.equal(existsSync(join(config, "managed.toml")), false);
  assert.equal(run("disable", "--yes").enabled, false);
  console.log("Verified in-place inventory and independent permissions");
} finally {
  rmSync(base, { recursive: true, force: true });
}
