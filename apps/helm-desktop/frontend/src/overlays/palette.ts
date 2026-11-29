/**
 * Pure helpers for the command palette overlay — query/execute only.
 * Fuzzy ranking stays in core (`Query::Commands`); the shell only filters
 * what it cannot run and lifts recent / bound commands for an empty filter.
 */
import { query } from "../api";
import { isComparisonControl } from "./routing";
import { execute } from "../coreCommandGateway";
import type { CommandInfo, QueryResult } from "../generated/api";
import { formatBindingsForIntro } from "../intro/registry";
import { requiresInlineRename, requiresNamePrompt } from "../keys/namePrompt";

/** How many recently run commands the palette lifts to the top. */
export const PALETTE_RECENT_LIMIT = 8;

/** Most recent first; this app session only. */
let recentIds: string[] = [];

/** Remember a command the palette ran, most recent first. */
export function recordPaletteUse(id: string): void {
  recentIds = [id, ...recentIds.filter((known) => known !== id)].slice(0, PALETTE_RECENT_LIMIT);
}

/** Commands the palette ran this session, most recent first. */
export function recentPaletteIds(): readonly string[] {
  return recentIds;
}

/** Test seam: forget the session's recent commands. */
export function resetPaletteRecent(): void {
  recentIds = [];
}

/**
 * Whether running `command` from the palette can work (UX-16, K4). The
 * palette sends no arguments, so it hides frontend plumbing and commands
 * whose arguments only a caller can supply — unless the shell collects them
 * in its own prompt (inline rename, name / pack / pattern dialogs).
 */
export function paletteCanRun(command: CommandInfo): boolean {
  if (command.internal || isComparisonControl(command.id)) return false;
  if (!command.requires_arguments) return true;
  return requiresInlineRename(command.id) || requiresNamePrompt(command.id);
}

/**
 * Palette order. With no filter: recently run commands first (most recent
 * first), then bound commands, then the rest, each in core's order. A typed
 * filter keeps core's fuzzy rank — relevance beats habit once you search.
 */
export function rankPaletteCommands(
  commands: readonly CommandInfo[],
  filter: string,
  recent: readonly string[] = recentIds,
): CommandInfo[] {
  const runnable = commands.filter(paletteCanRun);
  if (filter.trim().length > 0) return runnable;
  const recentRank = (command: CommandInfo) => {
    const index = recent.indexOf(command.id);
    return index < 0 ? recent.length : index;
  };
  const tier = (command: CommandInfo) =>
    recent.includes(command.id) ? 0 : command.bindings.length > 0 ? 1 : 2;
  return runnable
    .map((command, order) => ({ command, order }))
    .sort(
      (a, b) =>
        tier(a.command) - tier(b.command) ||
        recentRank(a.command) - recentRank(b.command) ||
        a.order - b.order,
    )
    .map((entry) => entry.command);
}

/**
 * Load the (optionally filtered) command registry for the palette, minus
 * what it cannot run, in palette order ({@link rankPaletteCommands}).
 */
export async function loadPaletteCommands(filter: string): Promise<CommandInfo[]> {
  const trimmed = filter.trim();
  const result: QueryResult = await query({
    Commands: { query: trimmed.length === 0 ? null : trimmed },
  });
  if (!("Commands" in result)) {
    throw new Error(`expected a Commands result, got ${Object.keys(result)[0]}`);
  }
  return rankPaletteCommands(result.Commands, trimmed);
}

/** Execute a palette-confirmed command through the normal shell path. */
export async function executePaletteCommand(id: string): Promise<void> {
  await execute(id);
}

/** Keep the highlight index inside `[0, count)` (or `0` when empty). */
export function clampPaletteIndex(index: number, count: number): number {
  if (count <= 0) return 0;
  if (index < 0) return 0;
  if (index >= count) return count - 1;
  return index;
}

/** Binding label — same wording as the intro for unbound commands. */
export function formatPaletteBindings(bindings: readonly string[]): string {
  return formatBindingsForIntro(bindings);
}
