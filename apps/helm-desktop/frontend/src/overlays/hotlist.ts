import { query } from "../api";
import { coreCommands, execute } from "../coreCommandGateway";
import { CoreError } from "../coreError";
import type {
  CapturedFolderPane, FolderOpenArgs, FolderOpenContext, FolderOpenResult,
  HotlistEntry, HotlistWindow, PaneSide,
} from "../generated/api";

/**
 * True when a resolved command id must open the hotlist picker instead of
 * Execute (chord bindings omit the entry name). Lives outside `keys/` so the
 * chord-purity guard stays honest — naming `hotlist.*` there would be a
 * keymap decision.
 */
export function requiresHotlistPicker(id: string): boolean {
  return id === "hotlist.go";
}

export async function captureFolderContext(pane?: PaneSide): Promise<FolderOpenContext> {
  return coreCommands.capture(async () => {
    const result = await query({ FolderContext: { pane } });
    if (!("FolderContext" in result)) throw new Error("expected a FolderContext result");
    return result.FolderContext;
  });
}

export async function loadHotlistWindow(offset = 0, revision?: string): Promise<HotlistWindow> {
  const result = await query({ Hotlist: { offset, len: 50, expected_revision: revision } });
  if (!("Hotlist" in result)) {
    throw new Error(`expected a Hotlist result, got ${Object.keys(result)[0]}`);
  }
  return result.Hotlist;
}

/** Compatibility for the existing bounded picker and native smoke harness. */
export async function loadHotlist(): Promise<HotlistEntry[]> {
  return (await loadHotlistWindow()).entries;
}

export async function addCurrentToHotlist(source: CapturedFolderPane): Promise<HotlistEntry[]> {
  await execute("hotlist.add", { source });
  return loadHotlist();
}

/** Wait for acceptance; a remote listing can still fail after this receipt. */
export async function waitForFolderOpen(
  initial: FolderOpenResult,
  signal?: AbortSignal,
  onProgress?: (result: FolderOpenResult) => void,
): Promise<FolderOpenResult> {
  let result = initial;
  let cancellation: Promise<unknown> | undefined;
  const cancel = () => {
    cancellation ??= execute("folders.cancel", { intent: initial.intent });
    void cancellation.catch(() => {}); // Observed below when cancellation is requested.
  };
  signal?.addEventListener("abort", cancel, { once: true });
  try {
    for (;;) {
      if (signal?.aborted) {
        cancel();
        await cancellation;
        throw new DOMException("Folder opening cancelled", "AbortError");
      }
      onProgress?.(result);
      if (result.error) throw new CoreError(result.error);
      if (["opened", "unchanged", "switched"].includes(result.status)) return result;
      if (result.status !== "pending") throw new Error(`Folder opening ${result.status}`);
      await new Promise<void>((resolve) => {
        const finish = () => { clearTimeout(timer); signal?.removeEventListener("abort", finish); resolve(); };
        const timer = setTimeout(finish, 20);
        signal?.addEventListener("abort", finish, { once: true });
      });
      if (signal?.aborted) continue;
      const response = await query({ FolderOpen: { intent: initial.intent } });
      if (!("FolderOpen" in response)) throw new Error("expected a FolderOpen result");
      result = response.FolderOpen;
    }
  } finally {
    signal?.removeEventListener("abort", cancel);
  }
}

export async function openFolder(
  args: FolderOpenArgs,
  signal?: AbortSignal,
  onProgress?: (result: FolderOpenResult) => void,
): Promise<FolderOpenResult> {
  if (signal?.aborted) throw new DOMException("Folder opening cancelled", "AbortError");
  const response = await execute("folders.open", { ...args });
  if (!response || !("FolderOpen" in response)) throw new Error("expected a FolderOpen result");
  return waitForFolderOpen(response.FolderOpen, signal, onProgress);
}

export async function goToHotlistEntry(
  id: string, context: FolderOpenContext, signal?: AbortSignal,
): Promise<FolderOpenResult> {
  if (signal?.aborted) throw new DOMException("Folder opening cancelled", "AbortError");
  const response = await execute("hotlist.go", { id, context });
  if (!response || !("FolderOpen" in response)) throw new Error("expected a FolderOpen result");
  return waitForFolderOpen(response.FolderOpen, signal);
}

/** Keep the highlight index inside `[0, count)` (or `0` when empty). */
export function clampHotlistIndex(index: number, count: number): number {
  if (count <= 0) return 0;
  if (index < 0) return 0;
  if (index >= count) return count - 1;
  return index;
}
