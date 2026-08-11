/**
 * Pure helpers for the command palette overlay — query/execute only.
 * Fuzzy ranking stays in core (`Query::Commands`); the shell never invents it.
 */
import { query } from "../api";
import { execute } from "../coreCommandGateway";
import type { CommandInfo, QueryResult } from "../generated/api";
import { formatBindingsForIntro } from "../intro/registry";

/** Load the (optionally filtered) command registry for the palette. */
export async function loadPaletteCommands(filter: string): Promise<CommandInfo[]> {
  const trimmed = filter.trim();
  const result: QueryResult = await query({
    Commands: { query: trimmed.length === 0 ? null : trimmed },
  });
  if (!("Commands" in result)) {
    throw new Error(`expected a Commands result, got ${Object.keys(result)[0]}`);
  }
  return result.Commands;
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
