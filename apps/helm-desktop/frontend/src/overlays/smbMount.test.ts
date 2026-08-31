import { describe, expect, it, vi } from "vitest";

import type { Query, QueryResult, SmbMountAssistance } from "../generated/api";
import {
  copySmbMountCommand,
  createSmbMountActionGate,
  createSmbMountAssistanceController,
  openSmbMountAssistance,
} from "./smbMount";

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((accept, refuse) => {
    resolve = accept;
    reject = refuse;
  });
  return { promise, reject, resolve };
}

const plan = (share: string): SmbMountAssistance => ({
  command: `gio mount 'smb://nas.local/${share}'`,
  os: "linux",
  url: `smb://nas.local/${share}`,
});

describe("SMB mount assistance controller", () => {
  it("queries only after a non-empty share and preserves the complete plan state", async () => {
    const query = vi.fn<(request: Query) => Promise<QueryResult>>()
      .mockResolvedValue({ SmbMountAssistance: plan("Team%20Files") });
    const controller = createSmbMountAssistanceController("nas.local", query);

    await controller.preview();
    expect(query).not.toHaveBeenCalled();
    expect(controller.snapshot()).toMatchObject({
      error: "Enter a share name to preview assistance.",
      host: "nas.local",
      plan: null,
      share: "",
      status: "error",
    });

    controller.setShare("Team Files");
    await controller.preview();

    expect(query).toHaveBeenCalledWith({
      SmbMountAssistance: { host: "nas.local", share: "Team Files" },
    });
    expect(controller.snapshot()).toEqual({
      error: null,
      host: "nas.local",
      plan: plan("Team%20Files"),
      share: "Team Files",
      status: "ready",
    });
  });

  it("lets only the newest preview response update the visible plan", async () => {
    const older = deferred<QueryResult>();
    const newer = deferred<QueryResult>();
    const query = vi.fn<(request: Query) => Promise<QueryResult>>()
      .mockReturnValueOnce(older.promise)
      .mockReturnValueOnce(newer.promise);
    const controller = createSmbMountAssistanceController("nas.local", query);

    controller.setShare("Old");
    const oldRequest = controller.preview();
    controller.setShare("Current");
    const currentRequest = controller.preview();
    newer.resolve({ SmbMountAssistance: plan("Current") });
    await currentRequest;
    older.resolve({ SmbMountAssistance: plan("Old") });
    await oldRequest;

    expect(controller.snapshot()).toEqual({
      error: null,
      host: "nas.local",
      plan: plan("Current"),
      share: "Current",
      status: "ready",
    });
  });

  it("keeps host and share visible when the current preview fails", async () => {
    const query = vi.fn<(request: Query) => Promise<QueryResult>>()
      .mockRejectedValue(new Error("share was refused"));
    const controller = createSmbMountAssistanceController("nas.local", query);
    controller.setShare("Private");

    await controller.preview();

    expect(controller.snapshot()).toEqual({
      error: "share was refused",
      host: "nas.local",
      plan: null,
      share: "Private",
      status: "error",
    });
  });
});

describe("SMB mount assistance actions", () => {
  it("copies the exact core-owned command text", async () => {
    const writeText = vi.fn<(text: string) => Promise<void>>().mockResolvedValue();
    const command = "gio mount 'smb://nas.local/Team%20Files'";

    await copySmbMountCommand(command, writeText);

    expect(writeText).toHaveBeenCalledOnce();
    expect(writeText).toHaveBeenCalledWith(command);
  });

  it("opens through the registered host/share-only command", async () => {
    const execute = vi.fn<(id: string, args?: Record<string, unknown>) => Promise<unknown>>()
      .mockResolvedValue(null);

    await openSmbMountAssistance("nas.local", "Team Files", execute);

    expect(execute).toHaveBeenCalledWith("locations.open_smb_assist", {
      host: "nas.local",
      share: "Team Files",
    });
    expect(execute.mock.calls.flat()).not.toContain("smb://nas.local/Team%20Files");
  });

  it("drops an old success after the share changes and allows the new action", async () => {
    const older = deferred<void>();
    const gate = createSmbMountActionGate();
    gate.setShare("Old");

    const pending = gate.run("copy", () => older.promise, "Old copied.");
    expect(gate.snapshot()).toMatchObject({ busyAction: "copy", share: "Old" });
    gate.setShare("Current");
    older.resolve();
    await pending;

    expect(gate.snapshot()).toEqual({
      announcement: "",
      busyAction: null,
      error: null,
      share: "Current",
    });
    await gate.run("copy", async () => undefined, "Current copied.");
    expect(gate.snapshot()).toEqual({
      announcement: "Current copied.",
      busyAction: null,
      error: null,
      share: "Current",
    });
  });

  it("drops an old failure after the share changes and reports a current failure", async () => {
    const older = deferred<void>();
    const gate = createSmbMountActionGate();
    gate.setShare("Old");

    const pending = gate.run("open", () => older.promise, "Old opened.");
    gate.setShare("Current");
    older.reject(new Error("old open refused"));
    await pending;

    expect(gate.snapshot()).toEqual({
      announcement: "",
      busyAction: null,
      error: null,
      share: "Current",
    });
    await gate.run("open", async () => {
      throw new Error("current open refused");
    }, "Current opened.");
    expect(gate.snapshot()).toEqual({
      announcement: "",
      busyAction: null,
      error: "current open refused",
      share: "Current",
    });
  });
});
