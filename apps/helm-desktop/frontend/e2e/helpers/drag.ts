import type { TauriPage } from "@srsholmes/tauri-playwright";

export interface DragModifiers {
  ctrlKey?: boolean;
  shiftKey?: boolean;
}

function dispatchScript(
  phase: "begin" | "over" | "drop" | "end",
  sourceSelector?: string,
  targetSelector?: string,
  modifiers: DragModifiers = {},
): string {
  return `(() => {
    const phase = ${JSON.stringify(phase)};
    const sourceSelector = ${JSON.stringify(sourceSelector ?? null)};
    const targetSelector = ${JSON.stringify(targetSelector ?? null)};
    const ctrlKey = ${Boolean(modifiers.ctrlKey)};
    const shiftKey = ${Boolean(modifiers.shiftKey)};
    const stateKey = "__helmPlaywrightDragState";
    const fire = (target, type, dataTransfer) => target.dispatchEvent(new DragEvent(type, {
      bubbles: true,
      cancelable: true,
      dataTransfer,
      ctrlKey,
      shiftKey,
    }));
    if (phase === "begin") {
      const source = document.querySelector(sourceSelector);
      const target = document.querySelector(targetSelector);
      if (!(source instanceof HTMLElement) || !(target instanceof HTMLElement)) {
        throw new Error("drag source or target missing from production DOM");
      }
      const dataTransfer = new DataTransfer();
      window[stateKey] = { source, target, dataTransfer };
      fire(source, "dragstart", dataTransfer);
      fire(target, "dragenter", dataTransfer);
      fire(target, "dragover", dataTransfer);
      return { types: Array.from(dataTransfer.types), dropEffect: dataTransfer.dropEffect };
    }
    const state = window[stateKey];
    if (!state) throw new Error("no active in-app drag lifecycle");
    if (phase === "over") {
      fire(state.target, "dragover", state.dataTransfer);
      return { types: Array.from(state.dataTransfer.types), dropEffect: state.dataTransfer.dropEffect };
    }
    if (phase === "drop") fire(state.target, "drop", state.dataTransfer);
    if (phase === "end") {
      fire(state.source, "dragend", state.dataTransfer);
      delete window[stateKey];
    }
    return null;
  })()`;
}

export async function beginInAppDrag(
  page: TauriPage,
  sourceSelector: string,
  targetSelector: string,
  modifiers: DragModifiers = {},
): Promise<void> {
  await page.evaluate(dispatchScript("begin", sourceSelector, targetSelector, modifiers));
}

export async function updateInAppDrag(
  page: TauriPage,
  modifiers: DragModifiers,
): Promise<void> {
  await page.evaluate(dispatchScript("over", undefined, undefined, modifiers));
}

export async function dropInAppDrag(
  page: TauriPage,
  modifiers: DragModifiers = {},
): Promise<void> {
  await page.evaluate(dispatchScript("drop", undefined, undefined, modifiers));
  await page.evaluate(dispatchScript("end", undefined, undefined, modifiers));
}

export async function endInAppDrag(page: TauriPage): Promise<void> {
  await page.evaluate(dispatchScript("end"));
}

export async function dragInApp(
  page: TauriPage,
  sourceSelector: string,
  targetSelector: string,
  modifiers: DragModifiers = {},
): Promise<void> {
  await beginInAppDrag(page, sourceSelector, targetSelector, modifiers);
  await dropInAppDrag(page, modifiers);
}

/** Navigate one pane through the row users see, then wait for its live breadcrumb. */
export async function navigatePaneToChild(
  page: TauriPage,
  side: "left" | "right",
  childName: string,
  destinationPath: string,
): Promise<void> {
  const id = await exactRowId(page, side, childName);
  await page.dblclick(`#${id}`);
  const current = `[data-testid="pane-${side}-breadcrumbs"] button[aria-current="location"]`;
  await page.waitForFunction(
    `document.querySelector(${JSON.stringify(current)})?.getAttribute("data-target") === ${JSON.stringify(destinationPath)}`,
    20_000,
  );
}

/** Resolve by exact rendered name; the Tauri adapter's hasText filter is substring-only. */
export async function exactRowId(
  page: TauriPage,
  side: "left" | "right",
  name: string,
): Promise<string> {
  const findExpression = `(() => {
    const rows = document.querySelector('[data-testid="pane-${side}-rows"]');
    return Array.from(rows?.querySelectorAll('.row') ?? []).some((candidate) =>
      candidate.querySelector('.row__name')?.textContent === ${JSON.stringify(name)}
    );
  })()`;
  await page.waitForFunction(findExpression, 20_000);
  const id = await page.evaluate<string | null>(`(() => {
    const rows = document.querySelector('[data-testid="pane-${side}-rows"]');
    const row = Array.from(rows?.querySelectorAll('.row') ?? []).find((candidate) =>
      candidate.querySelector('.row__name')?.textContent === ${JSON.stringify(name)}
    );
    return row?.id || null;
  })()`);
  if (id == null) throw new Error(`rendered ${side} row missing: ${name}`);
  return id;
}
