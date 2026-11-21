/** @vitest-environment jsdom */
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { createComponent } from "solid-js";
import { render } from "solid-js/web";

import type { Command, QueryResult } from "../generated/api";

vi.mock("../api", () => ({ query: vi.fn() }));
vi.mock("../coreCommandGateway", () => ({ dispatch: vi.fn() }));

const { MultiRenameOverlay } = await import("./MultiRenameOverlay");
const { createMultiRenameController } = await import("./multirename");

let dispose: (() => void) | undefined;
beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  HTMLDialogElement.prototype.close = function () { this.open = false; };
});
afterEach(() => { dispose?.(); document.body.replaceChildren(); });

async function settle() {
  for (let count = 0; count < 20; count++) await Promise.resolve();
}

async function mount() {
  const commands: Command[] = [];
  const controller = createMultiRenameController({
    query: async (q): Promise<QueryResult> =>
      q === "Jobs"
        ? { Jobs: [] }
        : {
            MultiRenamePreview: {
              rows: Array.from({ length: 12 }, (_, i) => ({
                source: `file${i}.txt`,
                destination: `file${i}_${i + 1}.txt`,
                status: "ok" as const,
              })),
              apply_job_id: null,
              undo_slot_armed: false,
              apply_job_completed: false,
            },
          },
    dispatch: async (c) => {
      commands.push(c);
      return null;
    },
    undo: () => undefined,
    refreshUndo: async () => ({ state: "Empty", source_job_id: null, operation_label: null, disabled_reason: null }),
  });
  await controller.preview();
  const host = document.createElement("div");
  document.body.append(host);
  dispose = render(
    () => createComponent(MultiRenameOverlay, {
      onClose: vi.fn(),
      undo: () => undefined,
      refreshUndo: async () => ({ state: "Empty", source_job_id: null, operation_label: null, disabled_reason: null }),
      controller,
    }),
    host,
  );
  await settle();
  return { host, commands };
}

it("UX-11 previews every row in an Old name | New name | Status table", async () => {
  const { host } = await mount();
  const table = host.querySelector('[data-testid="multi-rename-rows"]')!;
  expect(table.tagName).toBe("TABLE");
  expect([...table.querySelectorAll("th")].map(th => th.textContent)).toEqual(["Old name", "New name", "Status"]);
  expect(table.querySelectorAll("tbody tr")).toHaveLength(12);
  const first = host.querySelector('[data-testid="multi-rename-row-0"]')!;
  expect([...first.querySelectorAll("td")].map(td => td.textContent)).toEqual(["file0.txt", "file0_1.txt", "ok"]);
});

it("UX-11 a token pill inserts at the mask caret and re-previews with the mask", async () => {
  const { host, commands } = await mount();
  const mask = host.querySelector<HTMLInputElement>('[data-testid="multi-rename-mask"]')!;
  mask.value = "[N].[E]";
  mask.dispatchEvent(new InputEvent("input", { bubbles: true }));
  await settle();
  mask.setSelectionRange(3, 3);
  host.querySelector<HTMLButtonElement>('[data-testid="multi-rename-token-C"]')!.click();
  await settle();

  expect(mask.value).toBe("[N][C].[E]");
  const last = commands.at(-1) as { Execute: { id: string; args: Record<string, unknown> } };
  expect(last.Execute.id).toBe("file.multi_rename.preview");
  expect(last.Execute.args.mask).toBe("[N][C].[E]");
});

it("UX-11 the Regex toggle sends regex search", async () => {
  const { host, commands } = await mount();
  const toggle = host.querySelector<HTMLInputElement>('[data-testid="multi-rename-regex"]')!;
  toggle.click();
  await settle();
  const last = commands.at(-1) as { Execute: { args: Record<string, unknown> } };
  expect(last.Execute.args.regex).toBe(true);
});
