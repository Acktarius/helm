/** @vitest-environment jsdom */
import { expect, it, vi } from "vitest";
import { createComponent, createSignal } from "solid-js";
import { CoreError } from "./coreError";
import { TransferDetails } from "./queue/TransferDetails.tsx";
import { TransferSettingsGroup } from "./overlays/TransferSettingsGroup";
import { searchSettings } from "./overlays/settingsSearch";
import { updateSettings } from "./overlays/setting-controls";
import { parseSpeedLimit } from "./transferOptions";
import { render } from "solid-js/web";
import { TransferRequests } from "./transferRequest";
import { TransferRequestDialog } from "./keys/TransferRequestDialog";
import type { Command, JobInfo, Observation, SettingsSnapshot, TransferValidation } from "./generated/api";

vi.mock("./overlays/setting-controls", () => ({ updateSettings: vi.fn() }));

it("keeps an invalid filter in the dialog and submits the interpreted options once fixed", async () => {
  const commands: Command[] = [];
  let verifyAvailability: TransferValidation["verify"] = { Unavailable: { reason: "StagedReadbackUnsupported" } };
  const filter = { include: ["*.rs"], exclude_folders: ["target"] };
  const requests = new TransferRequests(read => read(), async query => {
    if (query === "Settings") return { Settings: { transfer: { verify: false } } } as never;
    if (typeof query !== "string" && "PrepareTransfer" in query) {
      return { TransferDraft: { capture: 1, count: 2, operation: "Copy", destination: "/out", origin: { kind: "pane", pane: "left" } } };
    }
    if (typeof query !== "string" && "ValidateTransfer" in query) {
      return { TransferValidation: { capture: 1, destination: "/out", interpretation: "Directory", verify: verifyAvailability, destination_remote: true } };
    }
    if (typeof query !== "string" && "ParseTransferFilter" in query) {
      if (query.ParseTransferFilter.text.includes("bad")) throw new CoreError({
        kind: { InvalidTransferFilter: { index: 1, problem: "extra_separator" } },
        reason: "Filter has an extra separator |.",
      });
      return { TransferFilter: filter };
    }
    return { TransferReleased: { capture: 1 } };
  }, async command => {
    commands.push(command);
    return { TransferConfirmation: { validation: { capture: 1, destination: "/out", interpretation: "Directory" }, job: 1 } };
  });
  HTMLDialogElement.prototype.showModal = function () { this.setAttribute("open", ""); };
  HTMLDialogElement.prototype.close = function () { this.removeAttribute("open"); };
  const host = document.createElement("div");
  document.body.append(host);
  const flush = async () => { for (let i = 0; i < 12; i++) await Promise.resolve(); };
  await requests.open("Copy");
  const dispose = render(() => TransferRequestDialog({ requests }), host);
  const edit = (name: string, value: string) => {
    const input = host.querySelector<HTMLInputElement>(`input[aria-label="${name}"]`)!;
    input.value = value;
    input.dispatchEvent(new Event("input", { bubbles: true }));
  };
  try {
    await flush();
    const checkbox = host.querySelector<HTMLInputElement>('input[type="checkbox"]')!;
    expect(checkbox.disabled).toBe(true);
    expect(host.textContent).toContain("This destination cannot read a staged copy back.");
    verifyAvailability = "Available";
    requests.edit("/ready");
    requests.edit("/out");
    await flush();
    edit("Filter", "bad");
    await flush();
    await requests.confirm();
    expect(commands).toEqual([]);
    expect(host.textContent).toContain("extra separator");
    edit("Filter", "*.rs | target\\");
    edit("Speed limit", "1K");
    await flush();
    await requests.confirm();
    expect(commands).toEqual([]);
    expect(host.textContent).toContain("64 KB/s");
    edit("Speed limit", "10M");
    host.querySelector<HTMLInputElement>('input[type="checkbox"]')!.click();
    await flush();
    expect(host.textContent).toContain("Exclude folders: target");
    expect(host.textContent).toContain("before filtering");
    expect(host.textContent).toContain("over the connection");
    await requests.confirm();
    expect(commands).toEqual([{ ConfirmTransfer: { capture: 1, destination: "/out", interpretation: "Directory",
      options: { filter, verify: true, speed_limit: 10 * 1024 ** 2 } } }]);
  } finally { dispose(); host.remove(); }
});

it("shows bounded Details facts, reports verify issues and waits for a new limit observation", async () => {
  const size = 800;
  const job: JobInfo = {
    id: 8, verb: "copy", state: "Running", generation: 1, failure_count: 1, skipped: 0,
    awaiting_resume: false, progress: { items_done: 2, items_total: 4, bytes_done: size, bytes_total: size * 4 },
    transfer: { filter: { exclude_folders: ["target"] } },
  };
  const [observation, setObservation] = createSignal<Observation>({
    generation: 1, phase: "Transferring", unit: "Bytes", total: { Known: size * 4 },
    route: { Transfer: { sources: { count: 4, representative: "/src/test" }, destination: "/out" } },
    timing: { elapsed: { KnownMs: 300 } },
    file_outcomes: { succeeded: 8, skipped: 9, failed: 1, pending: 3, split_known: true },
    current_item: { path: "/out/test", total: { Known: size }, transferred: { Known: size },
      verification: { bytes_read: size / 4, total_bytes: size } },
    transfer: { filter_counts: { files_excluded: 6, folders_pruned: 7, folders_not_created: 3 }, verified_files: 2, verify_failed_files: 1 },
    job_speed_limit: 2 * 1024 ** 2, effective_speed_limit: 2 * 1024 ** 2, waiting_for_speed_limit: true,
  });
  const errors = { total: 1, errors: [{ path: "/out/corrupt", reason: "Read-back mismatch", kind: "verify_mismatch" as const }] };
  let confirm!: () => void;
  const apply = vi.fn<(id: number, limit: number | null) => Promise<void>>()
    .mockImplementationOnce(() => new Promise(resolve => { confirm = resolve; }))
    .mockRejectedValueOnce(new Error("This transfer has already ended."));
  const noop = () => undefined;
  const host = document.createElement("div");
  document.body.append(host);
  const dispose = render(() => createComponent(TransferDetails, { job, get observation() { return observation(); },
    jobErrors: errors, onClose: noop, onAction: noop, onSetSpeedLimit: apply,
    onLoadFileOutcomes: noop, onNeedJobErrors: noop, onAcknowledgeIssues: noop }), host);
  try {
    expect(host.textContent).toContain("6 files excluded");
    expect(host.textContent).toContain("7 folders pruned");
    expect(host.textContent).toContain("2 files verified");
    expect(host.textContent).toContain("Waiting for speed limit");
    expect(host.querySelector('[role="progressbar"][aria-label="Verifying"]')?.getAttribute("aria-valuenow")).toBe("25");
    Array.from(host.querySelectorAll<HTMLButtonElement>('[role="tab"]')).find(el => /Issues/.test(el.textContent))!.click();
    expect(host.textContent).toContain("/out/corrupt: Read-back mismatch (verify_mismatch)");
    const input = host.querySelector("input")!;
    const submit = (value: string) => {
      input.value = value;
      input.dispatchEvent(new Event("input", { bubbles: true }));
      input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    };
    submit("off");
    expect(apply).toHaveBeenCalledWith(job.id, null);
    expect(host.textContent).toContain("Job speed limit · 2 MB/s");
    setObservation({ ...observation(), job_speed_limit: null, effective_speed_limit: null });
    confirm();
    await vi.waitFor(() => expect(input.disabled).toBe(false));
    expect(host.textContent).toContain("Job speed limit · No limit");
    submit("4M");
    await vi.waitFor(() => expect(host.textContent).toContain("This transfer has already ended."));
    expect(host.textContent).toContain("Job speed limit · No limit");
  } finally { dispose(); host.remove(); }
});

it("searches both transfer settings and resets them through typed settings updates", async () => {
  const ids = ["transfer.verify", "transfer.speed_limit"];
  for (const term of ["check", "bandwidth", "throttle"]) {
    expect(searchSettings(term).map(entry => entry.id)).toEqual(expect.arrayContaining(ids));
  }
  expect(searchSettings(ids[0]!)[0]?.label).toBe("Verify copies");
  expect(searchSettings(ids[1]!)[0]?.label).toBe("Speed limit for all transfers");
  const save = vi.mocked(updateSettings);
  save.mockResolvedValueOnce({ transfer: { verify: false, speed_limit: 2 ** 20 } } as SettingsSnapshot)
    .mockResolvedValueOnce({ transfer: { verify: false } } as SettingsSnapshot);
  const host = document.createElement("div");
  document.body.append(host);
  const dispose = render(() => createComponent(TransferSettingsGroup, { initial: { verify: true, speed_limit: 2 ** 20 } }), host);
  try {
    const checkbox = host.querySelector<HTMLInputElement>('input[type="checkbox"]')!;
    expect(checkbox.checked).toBe(true);
    host.querySelector<HTMLButtonElement>('[aria-label="Reset Verify copies to default"]')!.click();
    await vi.waitFor(() => expect(checkbox.checked).toBe(false));
    expect(save).toHaveBeenLastCalledWith({ transfer: { verify: false } });
    host.querySelector<HTMLButtonElement>('[aria-label="Reset Speed limit for all transfers to default"]')!.click();
    await vi.waitFor(() => expect(host.textContent).toContain("Current limit · No limit"));
    expect(save).toHaveBeenLastCalledWith({ transfer: { speed_limit: null } });
  } finally { dispose(); host.remove(); }
});

it("accepts whole bytes and binary K, M and G suffixes across the allowed range", () => {
  expect(parseSpeedLimit("64k")).toEqual({ value: 64 * 1024 });
  expect(parseSpeedLimit(" 1M ")).toEqual({ value: 1024 ** 2 });
  expect(parseSpeedLimit("100G")).toEqual({ value: 100 * 1024 ** 3 });
  expect(parseSpeedLimit("65537")).toEqual({ value: 65_537 });
  expect(parseSpeedLimit("OFF")).toEqual({ value: null });
  expect(parseSpeedLimit("101G")).toHaveProperty("error");
  expect(parseSpeedLimit("1.2M")).toHaveProperty("error");
});
