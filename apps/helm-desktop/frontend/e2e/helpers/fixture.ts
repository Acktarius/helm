/**
 * Temp fixture directory for the desktop smoke.
 *
 * Expected row counts are derived from the files we create here — never from
 * a number typed into a brief (Forge TDD: expected values come from the fixture).
 */
import { mkdtemp, writeFile, mkdir } from "node:fs/promises";
import { randomBytes, randomUUID } from "node:crypto";
import { tmpdir } from "node:os";
import { join } from "node:path";

export interface SmokeFixture {
  /** Directory opened by both panes at launch (no session restore). */
  root: string;
  /** Basenames created under `root` — drives the ≥1 row assertion. */
  entryNames: string[];
  /** Scratch dir for HELM_QUEUE_DIR / HELM_SESSION_FILE / HELM_SETTINGS_FILE. */
  isolation: string;
  /** Absolute path written for HELM_SETTINGS_FILE (intro dismissed). */
  settingsFile: string;
}

export interface LivePaneChromeFixture extends SmokeFixture {
  nestedDir: string;
  nestedEntryNames: string[];
  filterNeedle: string;
  filterMatches: string[];
  filesByAscendingSize: string[];
  namesByAscendingName: string[];
  namesByDescendingName: string[];
}

export interface DragDropFixture extends SmokeFixture {
  sourceDir: string;
  destinationDir: string;
  destinationName: string;
  sourceFiles: Array<{ name: string; contents: Buffer }>;
}

/**
 * Create a listing with at least two real files so each pane has rows after open.
 */
export async function createSmokeFixture(): Promise<SmokeFixture> {
  const isolation = await mkdtemp(join(tmpdir(), "helm-pw-iso-"));
  const root = join(isolation, "listing");
  await mkdir(root);

  // Distinct names so a buggy assertion that counted wrong can't hide behind
  // identical candidates (Forge discriminating-fixture rule).
  const entryNames = ["alpha.txt", "beta.txt", "gamma-dir-marker.txt"];
  for (const name of entryNames) {
    await writeFile(join(root, name), `${name}\n`, "utf8");
  }

  // Skip the first-run intro so the smoke exercises panes, not onboarding.
  const settingsFile = join(isolation, "settings.toml");
  await writeFile(
    settingsFile,
    'version = 1\n[ui]\ntheme = "dark"\nfirst_run_seen = true\n',
    "utf8",
  );

  return { root, entryNames, isolation, settingsFile };
}

/** Discriminating names, sizes, and nesting for the live pane-chrome loop. */
export async function createLivePaneChromeFixture(): Promise<LivePaneChromeFixture> {
  const isolation = await mkdtemp(join(tmpdir(), "helm-pw-chrome-"));
  const root = join(isolation, "listing");
  const nestedDir = join(root, "nested-place");
  await mkdir(nestedDir, { recursive: true });

  const fileContents: Record<string, string> = {
    "amber-small.txt": "a",
    "cobalt-large.bin": "c".repeat(41),
    "amber-medium.md": "m".repeat(17),
  };
  for (const [name, contents] of Object.entries(fileContents)) {
    await writeFile(join(root, name), contents, "utf8");
  }
  const nestedEntryNames = ["inside-nested.txt"];
  await writeFile(join(nestedDir, nestedEntryNames[0]!), "nested\n", "utf8");

  const settingsFile = join(isolation, "settings.toml");
  await writeFile(
    settingsFile,
    'version = 1\n[ui]\ntheme = "dark"\nfirst_run_seen = true\n',
    "utf8",
  );

  const entryNames = [...Object.keys(fileContents), "nested-place"];
  const filesByAscendingSize = Object.entries(fileContents)
    .sort(([, left], [, right]) => left.length - right.length)
    .map(([name]) => name);
  const filterNeedle = "amber";
  const filterMatches = entryNames.filter((name) => name.includes(filterNeedle)).sort();
  const namesByAscendingName = ["nested-place", ...Object.keys(fileContents).sort()];
  const namesByDescendingName = ["nested-place", ...Object.keys(fileContents).sort().reverse()];
  return {
    root,
    entryNames,
    isolation,
    settingsFile,
    nestedDir,
    nestedEntryNames,
    filterNeedle,
    filterMatches,
    filesByAscendingSize,
    namesByAscendingName,
    namesByDescendingName,
  };
}

/** Isolated, runtime-discriminating storage for packaged in-app drag proofs. */
export async function createDragDropFixture(): Promise<DragDropFixture> {
  const isolation = await mkdtemp(join(tmpdir(), "helm-pw-drag-"));
  const token = randomUUID().slice(0, 8);
  const sourceDir = join(isolation, `source-${token}`);
  const destinationName = `destination-${token}`;
  const destinationDir = join(sourceDir, destinationName);
  await mkdir(destinationDir, { recursive: true });

  const sourceFiles = [
    "copy",
    "move",
    "chosen-a",
    "chosen-b",
    "unselected",
    "same-pane",
    "stale-tab",
    "drag-end",
  ].map(
    (role, index) => ({
      name: `${role}-${token}.bin`,
      contents: Buffer.concat([
        Buffer.from(`${role}:${token}:${index}:`, "utf8"),
        randomBytes(19 + index),
      ]),
    }),
  );
  for (const file of sourceFiles) {
    await writeFile(join(sourceDir, file.name), file.contents);
  }

  const settingsFile = join(isolation, "settings.toml");
  await writeFile(
    settingsFile,
    'version = 1\n[ui]\ntheme = "dark"\nfirst_run_seen = true\n',
    "utf8",
  );

  return {
    root: sourceDir,
    entryNames: [destinationName, ...sourceFiles.map(({ name }) => name)],
    isolation,
    settingsFile,
    sourceDir,
    destinationDir,
    destinationName,
    sourceFiles,
  };
}

export function expectedMinRows(fixture: SmokeFixture): number {
  return fixture.entryNames.length;
}
