/** Pure projection and search model for the live Keyboard Help registry. */
import type { Category, CommandInfo, Query } from "../generated/api";

const CATEGORY_ORDER: readonly Category[] = [
  "Panel",
  "Navigation",
  "Tabs",
  "History",
  "Hotlist",
  "File",
  "Cursor",
  "Selection",
  "Palette",
  "Ui",
];

export interface HelpCommandRow {
  id: string;
  title: string;
  category: Category;
  bindings: readonly string[];
  bindingCaps: readonly string[];
  unbound: boolean;
  testId: string;
}

export interface HelpCommandGroup {
  category: Category;
  label: string;
  rows: HelpCommandRow[];
}

/** A new full-registry request for each mounted Help dialog. */
export function helpCommandsQuery(): Query {
  return { Commands: { query: null } };
}

export function helpCommandRowTestId(id: string): string {
  return `help-command-${id.replace(/[._]/g, "-")}`;
}

function matches(command: CommandInfo, tokens: readonly string[]): boolean {
  const fields = [
    command.title,
    command.id,
    command.category,
    ...command.bindings,
  ].map((field) => field.toLocaleLowerCase());
  return tokens.every((token) => fields.some((field) => field.includes(token)));
}

function row(command: CommandInfo): HelpCommandRow {
  const bindings = [...command.bindings];
  const unbound = bindings.length === 0;
  return {
    id: command.id,
    title: command.title,
    category: command.category,
    bindings,
    bindingCaps: unbound ? ["Unbound"] : bindings,
    unbound,
    testId: helpCommandRowTestId(command.id),
  };
}

/** Filter all displayed fields, then retain registry order inside enum order. */
export function projectHelpCommands(
  commands: readonly CommandInfo[],
  query: string,
): HelpCommandGroup[] {
  const tokens = query.trim().toLocaleLowerCase().split(/\s+/).filter(Boolean);
  const filtered = commands.filter((command) => matches(command, tokens));
  return CATEGORY_ORDER.flatMap((category) => {
    const rows = filtered.filter((command) => command.category === category).map(row);
    return rows.length === 0 ? [] : [{ category, label: category, rows }];
  });
}
