/** @vitest-environment jsdom */
// General → Version control: the Git switch exists only when Git is installed,
// a failed write rolls the switch back and says why, and search lands on the row.
import { afterEach, expect, it, vi } from "vitest";
import { createComponent } from "solid-js";
import { render } from "solid-js/web";

import { VcsSettingsGroup, type VcsSettingsProps } from "./VcsSettingsGroup";
import { searchSettings } from "./settingsSearch";

let dispose: (() => void) | undefined;
afterEach(() => { dispose?.(); document.body.innerHTML = ""; });

async function settle() { for (let i = 0; i < 20; i++) await Promise.resolve(); }
function mount(props: VcsSettingsProps) {
  const host = document.createElement("div");
  document.body.append(host);
  dispose = render(() => createComponent(VcsSettingsGroup, props), host);
  return host;
}
const q = (host: HTMLElement, id: string) => host.querySelector<HTMLElement>(`[data-testid="${id}"]`);

it("shows a labelled switch when Git is installed and writes the new value", async () => {
  const onGitChange = vi.fn(async () => {});
  const host = mount({ git: { installed: true, enabled: false }, onGitChange });
  const input = q(host, "general-vcs-git") as HTMLInputElement;
  expect(input.checked).toBe(false);
  expect(host.querySelector('label[for="general-vcs-git"]')?.textContent).toBe("Git integration");
  input.click();
  await settle();
  expect(onGitChange).toHaveBeenCalledWith(true);
  expect(q(host, "general-vcs-error")).toBeNull();
});

it("explains a missing Git instead of offering a switch", () => {
  const host = mount({ git: { installed: false, enabled: false } });
  expect(q(host, "general-vcs-git")).toBeNull();
  expect(q(host, "general-vcs-git-missing")?.textContent).toBe("Not installed");
  expect(host.textContent).toContain("Install Git, then restart Helm.");
});

it("rolls the switch back and shows core's reason when the write fails", async () => {
  const host = mount({
    git: { installed: true, enabled: false },
    onGitChange: async () => { throw new Error("another settings update is in progress"); },
  });
  const input = q(host, "general-vcs-git") as HTMLInputElement;
  input.click();
  await settle();
  expect(input.checked).toBe(false);
  expect(input.disabled).toBe(false);
  expect(q(host, "general-vcs-error")?.textContent).toBe("another settings update is in progress");
});

it("renders nothing until the Git settings query answers", () => {
  expect(mount({}).textContent).toBe("");
});

it("search finds the row by its common names, and the row hands focus to the switch", () => {
  for (const text of ["git", "version control", "source control"]) {
    expect(searchSettings(text).map(entry => entry.id)).toContain("general.vcs-git");
  }
  const host = mount({ git: { installed: true, enabled: true } });
  host.querySelector<HTMLElement>('[data-setting-id="general.vcs-git"]')!.focus();
  expect(document.activeElement).toBe(q(host, "general-vcs-git"));
});
