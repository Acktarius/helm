// @vitest-environment jsdom
import { createComponent } from "solid-js";
import { render } from "solid-js/web";
import { afterEach, expect, it, vi } from "vitest";
import { query } from "../api";
import { DeveloperStorage } from "./DeveloperStorage";

vi.mock("../api", () => ({ query: vi.fn(), pickFolder: vi.fn(async () => "S:\\Projects") }));
let dispose: () => void;
afterEach(() => { dispose?.(); document.body.replaceChildren(); vi.clearAllMocks(); });
function mount(enabled = false) {
  vi.mocked(query).mockImplementation(async q => {
    if (typeof q !== "object" || !("DeveloperStorage" in q)) throw Error("Unexpected request");
    const r = q.DeveloperStorage.request;
    return { DeveloperStorage: {
      enabled: enabled || r.action === "configure", scheduled: false, scheduledRequested: true, automatic: !!r.automatic,
      health: enabled ? "Schedule needs repair" : "Off",
      drives: [{ volume: "S", folders: ["S:\\Projects"], reserve: 100, free: 50, shortfall: 50 }],
      items: [], total: 0, pendingCount: 0, estimated: 20, incomplete: false, measured: 40,
      removed: 0, recovered: 0, notes: [], plan: r.action === "clean" ? "review" : null,
    } };
  });
  dispose = render(() => createComponent(DeveloperStorage, {}), document.body);
}
function click(label: string) {
  const button = Array.from(document.querySelectorAll("button")).find(b => b.textContent?.trim() === label);
  expect(button, label).toBeDefined();
  button!.click();
}
it("reviews protection before enabling without any wiring request", async () => {
  mount();
  await vi.waitFor(() => click("Choose folder"));
  await vi.waitFor(() => expect(document.querySelector<HTMLInputElement>(".storage-folder")?.value).toBe("S:\\Projects"));
  click("Review settings");
  await vi.waitFor(() => click("Enable protection"));
  await vi.waitFor(() => expect(query).toHaveBeenCalledWith({ DeveloperStorage: { request: expect.objectContaining({ action: "configure", yes: true, watch: ["S:\\Projects"] }) } }));
  expect(vi.mocked(query).mock.calls.every(([q]) => typeof q === "object" && "DeveloperStorage" in q)).toBe(true);
});
it("keeps Stop cleanup reachable during a confirmed deletion", async () => {
  mount(true);
  await vi.waitFor(() => click("Free space now"));
  await vi.waitFor(() => expect(document.body.textContent).toContain("cannot be undone"));
  vi.mocked(query).mockImplementationOnce(() => new Promise(() => {}));
  click("Delete permanently");
  await vi.waitFor(() => click("Stop cleanup"));
  await vi.waitFor(() => expect(query).toHaveBeenCalledWith({ DeveloperStorage: { request: { action: "cancel", yes: true } } }));
});

it("shows the shortfall and cancels permanent cleanup without applying it", async () => {
  mount(true);
  await vi.waitFor(() => expect(document.body.textContent).toContain("Schedule needs repair"));
  expect(document.body.textContent).toContain("short");
  click("Free space now");
  await vi.waitFor(() => expect(document.body.textContent).toContain("cannot be undone"));
  click("Cancel");
  expect(JSON.stringify(vi.mocked(query).mock.calls)).not.toContain('"yes":true');
});
