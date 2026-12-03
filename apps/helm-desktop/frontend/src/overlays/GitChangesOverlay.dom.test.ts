/** @vitest-environment jsdom */
import { createComponent } from "solid-js";
import { render } from "solid-js/web";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { GitChangesOverlay } from "./GitChangesOverlay";

const { query, dispatch } = vi.hoisted(() => ({ query: vi.fn(), dispatch: vi.fn() }));
vi.mock("../api", () => ({ query }));
vi.mock("../coreCommandGateway", () => ({ coreCommands: { dispatch } }));

let dispose: (() => void) | undefined;

beforeEach(() => {
  query.mockReset();
  dispatch.mockReset().mockResolvedValue(null);
  Object.defineProperty(HTMLDialogElement.prototype, "showModal", { configurable: true, value: () => {} });
});

afterEach(() => {
  dispose?.();
  document.body.replaceChildren();
});

function ready(path: string, generation: number, refreshing = false, error: string | null = null, canJump = true) {
  return { GitChanges: { Ready: {
    branch: "main", total: 26, generation, refreshing, error,
    rows: [{ path, original: null, staged: "M", unstaged: ".", conflict: false, can_jump: canJump }],
  } } };
}

function mount() {
  dispose = render(() => createComponent(GitChangesOverlay, { onClose: () => {}, onJump: () => {} }), document.body);
}

function button(label: string) {
  const match = [...document.querySelectorAll("button")].find(node => node.textContent === label);
  expect(match).toBeDefined();
  return match!;
}

it("keeps the painted page and disables its actions until a delayed page arrives", async () => {
  let deliver!: (answer: ReturnType<typeof ready>) => void;
  query.mockResolvedValueOnce(ready("first", 1))
    .mockImplementationOnce(() => new Promise(resolve => { deliver = resolve; }));
  dispatch.mockImplementation(() => new Promise(() => {}));
  mount();
  await vi.waitFor(() => button("first"));
  button("Next").click();
  expect(button("first").disabled).toBe(true);
  expect(button("Previous").disabled).toBe(true);
  button("first").click();
  expect(dispatch).not.toHaveBeenCalled();

  deliver(ready("second", 2));
  await vi.waitFor(() => button("second").click());
  expect(dispatch).toHaveBeenCalledWith({ JumpGitChange: { generation: 2, index: 25 } });
});

it("announces refresh and failure with nonempty stale rows and clears errors on retry", async () => {
  query.mockResolvedValueOnce(ready("old", 1))
    .mockResolvedValueOnce(ready("old", 0, true))
    .mockRejectedValueOnce(new Error("query interrupted"))
    .mockResolvedValueOnce(ready("old", 2, false, "Git timed out"))
    .mockResolvedValueOnce(ready("unrepresentable", 3, false, null, false));
  mount();
  await vi.waitFor(() => button("old"));
  button("Refresh").click();
  await vi.waitFor(() => expect(document.querySelector('[role="status"]')?.textContent).toMatch(/Refreshing/));
  expect(button("old").disabled).toBe(true);
  await vi.waitFor(() => expect(document.querySelector('[role="alert"]')?.textContent).toMatch(/query interrupted/));
  button("Refresh").click();
  await vi.waitFor(() => expect(document.querySelector('[role="alert"]')?.textContent).toMatch(/Git timed out/));
  expect(button("old").disabled).toBe(true);
  button("Refresh").click();
  expect(document.querySelector('[role="alert"]')).toBeNull();
  await vi.waitFor(() => expect(button("unrepresentable").disabled).toBe(true));
  expect(document.querySelector('[role="alert"]')).toBeNull();
});
