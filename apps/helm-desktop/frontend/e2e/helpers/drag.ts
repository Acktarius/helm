import type { TauriPage } from "@srsholmes/tauri-playwright";
import {nativeDragInput} from "./nativeInput.ts";
export interface DragModifiers {ctrlKey?: boolean; shiftKey?: boolean}
const gestures = new WeakMap<TauriPage, {target: number[]; scale: number}>();
export async function beginInAppDrag(page: TauriPage, sourceSelector: string, targetSelector: string, modifiers: DragModifiers = {}): Promise<void> {
  const script = `JSON.stringify((() => {
    const point = selector => {
      const element = document.querySelector(selector);
      if (!(element instanceof HTMLElement)) throw Error("Drag source or destination is unavailable");
      const rect = element.getBoundingClientRect();
      return [rect.left + Math.min(90, rect.width / 2), rect.top + rect.height / 2];
    };
    return {source: point(${JSON.stringify(sourceSelector)}), target: point(${JSON.stringify(targetSelector)}), scale: window.devicePixelRatio};
  })())`;
  const geometry = JSON.parse(await page.evaluate<string>(script)) as {source: number[]; target: number[]; scale: number};
  gestures.set(page, geometry);
  await nativeDragInput({phase: "begin", ...geometry, ...modifiers});
}
export async function updateInAppDrag(page: TauriPage, modifiers: DragModifiers): Promise<void> {
  const gesture = gestures.get(page);
  if (gesture == null) throw Error("No native drag gesture is active");
  await nativeDragInput({phase: "over", ...gesture, ...modifiers});
}
export async function dropInAppDrag(page: TauriPage, modifiers: DragModifiers = {}): Promise<void> {
  const gesture = gestures.get(page);
  if (gesture == null) throw Error("No native drag gesture is active");
  await nativeDragInput({phase: "drop", ...gesture, ...modifiers});
  gestures.delete(page);
}
export async function endInAppDrag(page: TauriPage): Promise<void> {
  await nativeDragInput({phase: "end"});
  gestures.delete(page);
}
export async function dragInApp(page: TauriPage, sourceSelector: string, targetSelector: string, modifiers: DragModifiers = {}): Promise<void> {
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
      candidate.getAttribute("aria-label") === ${JSON.stringify(name)}
    );
  })()`;
  await page.waitForFunction(findExpression, 20_000);
  const id = await page.evaluate<string | null>(`(() => {
    const rows = document.querySelector('[data-testid="pane-${side}-rows"]');
    const row = Array.from(rows?.querySelectorAll('.row') ?? []).find((candidate) =>
      candidate.getAttribute("aria-label") === ${JSON.stringify(name)}
    );
    return row?.id || null;
  })()`);
  if (id == null) throw new Error(`rendered ${side} row missing: ${name}`);
  return id;
}
