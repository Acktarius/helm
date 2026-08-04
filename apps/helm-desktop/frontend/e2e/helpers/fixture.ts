/**
 * Temp fixture directory for the desktop smoke.
 *
 * Expected row counts are derived from the files we create here — never from
 * a number typed into a brief (Forge TDD: expected values come from the fixture).
 */
import { mkdtemp, writeFile, mkdir } from "node:fs/promises";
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

export function expectedMinRows(fixture: SmokeFixture): number {
  return fixture.entryNames.length;
}
