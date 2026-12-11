/** @vitest-environment jsdom */
import { afterEach, expect, it, vi } from "vitest";
import { createComponent } from "solid-js";
import { render } from "solid-js/web";
import { ArchivePasswordDialog } from "./ArchivePasswordDialog";
import { CoreError } from "../coreError";
import { archivePasswordGate, answerArchiveJob } from "./archivePasswords";

let dispose: (() => void) | undefined;
afterEach(() => { dispose?.(); document.body.replaceChildren(); });

const archive = "/fixtures/sealed.zip";
const rejected = new CoreError({ kind: { archive_password_rejected: { archive } }, reason: "Rejected" });
const required = new CoreError({ kind: { archive_password_required: { archive, method: "ZipAes", scope: "Members" } }, reason: "Required" });

it("masks a password, clears a rejected attempt, and retries the original action", async () => {
  const execute = vi.fn().mockRejectedValueOnce(rejected).mockResolvedValue(null);
  const original = vi.fn().mockRejectedValueOnce(required).mockResolvedValue("view opened");
  const gate = archivePasswordGate(execute);
  const pending = gate.run(original);
  await vi.waitFor(() => expect(gate.prompt()).toBeTruthy());
  const prompt = gate.prompt()!;
  dispose = render(() => createComponent(ArchivePasswordDialog, prompt), document.body);
  const input = document.querySelector("input")!;
  expect(input.type).toBe("password");
  expect(document.body.textContent).toContain("sealed.zip");
  expect(document.body.textContent).toContain("only in memory");
  const submit = (value: string) => {
    input.value = value;
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }));
  };
  submit("wrong-fixture");
  await vi.waitFor(() => expect(document.querySelector('[role="alert"]')?.textContent).toMatch(/password.*incorrect/i));
  expect(input.value).toBe("");
  expect(original).toHaveBeenCalledTimes(1);
  submit("right-fixture");
  await expect(pending).resolves.toBe("view opened");
  expect(execute).toHaveBeenLastCalledWith("archive.unlock", { archive, password: "right-fixture" });
  expect(original).toHaveBeenCalledTimes(2);
});

it("answers a parked job using its observed generation", async () => {
  const execute = vi.fn().mockResolvedValue(null);
  const dispatch = vi.fn().mockResolvedValue(null);
  const answer = answerArchiveJob(execute, dispatch, { id: 8, generation: 12 }, { archive, method: "ZipAes", purpose: "Read", attempt: 1 });
  dispose = render(() => createComponent(ArchivePasswordDialog, { archive, skip: true, answer }), document.body);
  ([...document.querySelectorAll("button")].find(button => button.textContent === "Skip encrypted files"))!.click();
  await vi.waitFor(() => expect(dispatch).toHaveBeenLastCalledWith({ ResolveArchivePassword: { job: 8, expected_generation: 12, decision: "SkipEncrypted" } }));
  const cancel = [...document.querySelectorAll("button")].find(button => button.textContent === "Cancel")!;
  await vi.waitFor(() => expect(cancel.disabled).toBe(false));
  cancel.click();
  await vi.waitFor(() => expect(dispatch).toHaveBeenLastCalledWith({ ResolveArchivePassword: { job: 8, expected_generation: 12, decision: "Cancel" } }));
  await answer("Retry", "right-fixture");
  expect(execute).toHaveBeenCalledWith("archive.unlock", { archive, password: "right-fixture" });
  expect(dispatch).toHaveBeenLastCalledWith({ ResolveArchivePassword: { job: 8, expected_generation: 12, decision: "Retry" } });
});


it("retries interrupted encrypted creation with a replacement password and offers no skip", async () => {
  const execute = vi.fn().mockResolvedValue(null);
  const dispatch = vi.fn().mockResolvedValue(null);
  const answer = answerArchiveJob(execute, dispatch, { id: 9, generation: 3 }, { archive, method: "ZipAes", purpose: "Create", attempt: 1 });
  dispose = render(() => createComponent(ArchivePasswordDialog, { archive, create: true, answer }), document.body);
  expect(document.body.textContent).not.toContain("Skip encrypted files");
  expect(document.body.textContent).toContain("Password for new archive");
  document.querySelector("input")!.value = "replacement-fixture";
  ([...document.querySelectorAll("button")].find(button => button.textContent?.trim() === "Continue packing"))!.click();
  await vi.waitFor(() => expect(dispatch).toHaveBeenCalledWith({ ResolveArchivePassword: {
    job: 9, expected_generation: 3, decision: "Retry", password: "replacement-fixture",
  } }));
  expect(execute).not.toHaveBeenCalled();
});


it("keeps the original request available when rejection is only found during the retry", async () => {
  const execute = vi.fn().mockResolvedValue(null);
  const original = vi.fn().mockRejectedValueOnce(required).mockRejectedValueOnce(rejected).mockResolvedValue("view opened");
  const gate = archivePasswordGate(execute);
  const pending = gate.run(original);
  await vi.waitFor(() => expect(gate.prompt()).toBeTruthy());
  const prompt = gate.prompt()!;
  await expect(prompt.answer("Retry", "wrong-fixture")).rejects.toBe(rejected);
  expect(gate.prompt()).toBe(prompt);
  await prompt.answer("Retry", "right-fixture");
  await expect(pending).resolves.toBe("view opened");
});
