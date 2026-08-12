import type { Page } from "@playwright/test";

export interface RegistryRow {
  id: string;
  title: string;
  bindings: string[];
  category: string;
}

function splitBindings(text: string): string[] {
  const value = text.trim();
  return value.toLocaleLowerCase() === "unbound"
    ? []
    : value.split(",").map((binding) => binding.trim()).filter(Boolean);
}

/** Read the complete, non-virtualized palette list after its fresh registry query lands. */
export async function readPaletteRegistry(page: Page): Promise<RegistryRow[]> {
  const rows = await page.evaluate(`Array.from(document.querySelectorAll(
    'dialog[aria-label="Command palette"] .shell-overlay__row'
  )).map((row) => ({
    id: row.querySelector('.shell-overlay__row-id')?.textContent?.trim() ?? '',
    title: row.querySelector('.shell-overlay__row-title')?.textContent?.trim() ?? '',
    category: row.getAttribute('data-command-category') ?? '',
    visibleCategory: row.querySelector('.shell-overlay__row-category')?.textContent?.trim() ?? '',
    bindings: row.querySelector('.shell-overlay__row-meta')?.textContent?.trim() ?? '',
  }))`) as Array<{
    id: string;
    title: string;
    category: string;
    visibleCategory: string;
    bindings: string;
  }>;
  return rows.map((row) => {
    if (row.category !== row.visibleCategory) {
      throw new Error(
        `palette category metadata differs from visible text for ${row.id}: ` +
          `${JSON.stringify(row.category)} versus ${JSON.stringify(row.visibleCategory)}`,
      );
    }
    return {
      id: row.id,
      title: row.title,
      category: row.category,
      bindings: splitBindings(row.bindings),
    };
  });
}

/** Read Help's complete visible projection, including the category shown per row. */
export async function readHelpRegistry(page: Page): Promise<RegistryRow[]> {
  return await page.evaluate(`Array.from(document.querySelectorAll(
    '.help-overlay__command[data-testid^="help-command-"]'
  )).map((row) => ({
    id: row.querySelector('.help-overlay__command-id')?.textContent?.trim() ?? '',
    title: row.querySelector('.help-overlay__command-title')?.textContent?.trim() ?? '',
    category: row.querySelector('.help-overlay__category-context')?.textContent?.trim() ?? '',
    bindings: Array.from(row.querySelectorAll('.help-overlay__binding-cap'))
      .map((cap) => cap.textContent?.trim() ?? '')
      .filter((binding) => binding.toLocaleLowerCase() !== 'unbound'),
  }))`) as RegistryRow[];
}

export function canonicalRegistry(rows: readonly RegistryRow[]) {
  return [...rows]
    .map((row) => ({
      id: row.id,
      title: row.title,
      category: row.category,
      bindings: [...row.bindings].sort(),
    }))
    .sort((left, right) => left.id.localeCompare(right.id));
}

/** Replace Help search through its visible text field and wait for projection. */
export async function replaceSearch(page: Page, value: string): Promise<void> {
  await page.getByTestId("help-search").fill(value);
}
