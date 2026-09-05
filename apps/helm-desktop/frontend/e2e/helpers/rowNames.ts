import type { Page } from "@playwright/test";

/** Full filenames remain authoritative when visible name and suffix are split. */
export async function rowNames(page: Page, selector: string): Promise<string[]> {
  return JSON.parse(await page.evaluate(`JSON.stringify(Array.from(
    document.querySelectorAll(${JSON.stringify(selector)}),
    (row) => row.getAttribute("aria-label") ?? ""
  ))`));
}
