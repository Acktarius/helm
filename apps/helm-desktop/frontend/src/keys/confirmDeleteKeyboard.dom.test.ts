/** @vitest-environment jsdom */
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { createComponent } from "solid-js";
import { render } from "solid-js/web";
import { ConfirmDeletePrompt } from "./ConfirmDeletePrompt";

let dispose: (() => void) | undefined;
beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
});
afterEach(() => {
  dispose?.();
  document.body.innerHTML = "";
  vi.restoreAllMocks();
});

function mount(commandId = "file.trash") {
  const host = document.createElement("div");
  document.body.append(host);
  const callbacks = { onAccept: vi.fn(), onAcceptPermanent: vi.fn(), onDismiss: vi.fn() };
  dispose = render(() => createComponent(ConfirmDeletePrompt, {
    request: { commandId, target: "/owned/delete-me.txt" }, ...callbacks,
  }), host);
  const dialog = host.querySelector("dialog")!;
  const button = (name: string) => host.querySelector<HTMLButtonElement>(`[data-testid="confirm-delete-${name}"]`)!;
  return { host, dialog, button, callbacks };
}
function key(key: string, options: KeyboardEventInit = {}) {
  const event = new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...options });
  document.activeElement!.dispatchEvent(event);
  return event;
}

it("F8 delete prompt arrows reach every action from the default and wrap without deciding", () => {
  const { dialog, button, callbacks } = mount();
  const escaped = vi.fn();
  window.addEventListener("keydown", escaped);
  expect(document.activeElement).toBe(dialog);
  for (const [arrow, action] of [
    ["ArrowLeft", "permanent"], ["ArrowLeft", "cancel"],
    ["ArrowRight", "permanent"], ["ArrowRight", "accept"],
    ["ArrowRight", "cancel"], ["ArrowLeft", "accept"],
  ] as const) {
    expect(key(arrow).defaultPrevented).toBe(true);
    expect(document.activeElement).toBe(button(action));
  }
  expect(escaped).not.toHaveBeenCalled();
  Object.values(callbacks).forEach(callback => expect(callback).not.toHaveBeenCalled());
  window.removeEventListener("keydown", escaped);
});

it("permanent-delete prompt arrows cycle only its two actions", () => {
  const { button } = mount("file.delete_permanent");
  key("ArrowRight");
  expect(document.activeElement).toBe(button("cancel"));
  key("ArrowLeft");
  expect(document.activeElement).toBe(button("accept"));
  key("ArrowLeft");
  expect(document.activeElement).toBe(button("cancel"));
});

it.each(["cancel", "permanent", "accept"])("arrow-selected %s keeps native button activation and answers once", action => {
  const { button, callbacks } = mount();
  for (let step = 0; step < { permanent: 1, cancel: 2, accept: 3 }[action]!; step++) key("ArrowLeft");
  expect(document.activeElement).toBe(button(action));
  // jsdom does not synthesize the native Enter click; leave Enter unconsumed
  // and exercise the click callback separately. Native acceptance covers both.
  expect(key("Enter").defaultPrevented).toBe(false);
  button(action).click();
  button(action).click();
  const selected = { cancel: "onDismiss", permanent: "onAcceptPermanent", accept: "onAccept" }[action] as keyof typeof callbacks;
  for (const [name, callback] of Object.entries(callbacks)) expect(callback).toHaveBeenCalledTimes(name === selected ? 1 : 0);
});

it("retains long-list scrolling, Tab, modified arrows and initial Enter", () => {
  const { host, dialog, callbacks } = mount();
  const body = host.querySelector<HTMLElement>(".shell-overlay__body")!;
  body.focus();
  for (const arrow of ["ArrowUp", "ArrowDown"]) expect(key(arrow).defaultPrevented).toBe(false);
  expect(document.activeElement).toBe(body);
  expect(key("Tab").defaultPrevented).toBe(false);
  for (const options of [{ ctrlKey: true }, { altKey: true }, { metaKey: true }, { isComposing: true }]) {
    expect(key("ArrowLeft", options).defaultPrevented).toBe(false);
    expect(document.activeElement).toBe(body);
  }
  dialog.focus();
  expect(key("Enter").defaultPrevented).toBe(true);
  expect(callbacks.onAccept).toHaveBeenCalledOnce();
  expect(callbacks.onAcceptPermanent).not.toHaveBeenCalled();
  expect(callbacks.onDismiss).not.toHaveBeenCalled();
});
