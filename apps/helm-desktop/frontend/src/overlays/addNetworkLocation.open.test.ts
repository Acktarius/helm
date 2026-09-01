import { describe, expect, it, vi } from "vitest";

import type { Query, QueryResult, SmbMountAssistance } from "../generated/api";
import {
  createAddNetworkLocationDialogController,
  type NetworkLocationDraft,
} from "./addNetworkLocation";
import {
  createSmbMountActionGate,
  createSmbMountAssistanceController,
} from "./smbMount";

function missingLocationMessage(host: string, share: string): string {
  return `SMB share \`${share}\` on \`${host}\` did not appear as a network Location`;
}

describe("add network location SMB Open controller", () => {
  const host = "nas.local";
  const share = "Team Files";
  const pane = "right" as const;
  const plan: SmbMountAssistance = {
    command: `gio mount 'smb://${host}/Team%20Files'`,
    os: "linux",
    url: `smb://${host}/Team%20Files`,
  };

  function harness(initial: NetworkLocationDraft = { host: "", share: "", type: "smb" }) {
    const query = vi.fn<(request: Query) => Promise<QueryResult>>();
    const writeClipboard = vi.fn<(text: string) => Promise<void>>(
      async () => undefined,
    );
    const executeCommand = vi.fn<
      (id: string, args?: Record<string, unknown>) => Promise<unknown>
    >(async () => null);
    const connections = {
      clearForm: vi.fn(),
      setForm: vi.fn(),
      save: vi.fn(async () => undefined),
    };
    const onMutation = vi.fn();
    const onOpened = vi.fn();
    const controller = createAddNetworkLocationDialogController(initial, {
      connections,
      createSmbActionGate: createSmbMountActionGate,
      createSmbController: (hostName) =>
        createSmbMountAssistanceController(hostName, query),
      executeCommand,
      onMutation,
      onOpened,
      pane,
      writeClipboard,
    });
    return {
      connections,
      controller,
      executeCommand,
      onMutation,
      onOpened,
      query,
      writeClipboard,
    };
  }

  async function settlePlan(test: ReturnType<typeof harness>) {
    await vi.waitFor(() => {
      expect(test.controller.snapshot().plan).toEqual(plan);
    });
  }

  it("auto-queries the plan once host and share are valid, without Preview", async () => {
    const test = harness();
    test.query.mockResolvedValue({ SmbMountAssistance: plan });

    test.controller.setSmb({ host });
    expect(test.query).not.toHaveBeenCalled();

    test.controller.setSmb({ share });
    expect(test.query).toHaveBeenCalledWith({
      SmbMountAssistance: { host, share },
    });
    await settlePlan(test);
    expect(test.executeCommand).not.toHaveBeenCalled();
  });

  it("opens without a Preview click, passes the pane, and does not claim the file manager opened", async () => {
    const test = harness();
    test.query.mockResolvedValue({ SmbMountAssistance: plan });
    test.controller.setSmb({ host, share });

    await test.controller.openSmb();

    expect(test.executeCommand).toHaveBeenCalledTimes(1);
    expect(test.executeCommand).toHaveBeenCalledWith("locations.open_smb_assist", {
      host,
      share,
      pane,
    });
    expect(test.connections.save).not.toHaveBeenCalled();
    expect(test.controller.snapshot().announcement).not.toBe(
      "System file manager opened.",
    );
    expect(test.controller.snapshot().announcement).toBe("");
    expect(test.controller.snapshot().error).toBeNull();
    expect(test.onOpened).toHaveBeenCalledTimes(1);
  });

  it("saves kind=smb before Open when the nickname is set, and skips save when it is empty", async () => {
    const nickname = "media";
    const test = harness();
    test.query.mockResolvedValue({ SmbMountAssistance: plan });

    test.controller.setSmb({ host, share });
    await test.controller.openSmb();
    expect(test.executeCommand.mock.calls).toEqual([
      ["locations.open_smb_assist", { host, share, pane }],
    ]);

    test.executeCommand.mockClear();
    test.onMutation.mockClear();
    test.onOpened.mockClear();
    test.controller.setSmb({
      auto_reconnect: true,
      nickname,
    });
    await test.controller.openSmb();

    expect(test.connections.save).not.toHaveBeenCalled();
    expect(test.connections.setForm).not.toHaveBeenCalled();
    expect(test.executeCommand.mock.calls).toEqual([
      [
        "connections.save",
        {
          auto_reconnect: true,
          host,
          kind: "smb",
          nickname,
          share,
        },
      ],
      ["locations.open_smb_assist", { host, share, pane }],
    ]);
    expect(JSON.stringify(test.executeCommand.mock.calls)).not.toMatch(/password/i);
    expect(test.onMutation).toHaveBeenCalledWith("connections.save");
    expect(test.onOpened).toHaveBeenCalledTimes(1);
  });

  it("keeps the dialog open and shows opener or missing-Location errors instead of a success line", async () => {
    const openerReason = "Error mounting location: volume doesn't exist";
    const missing = missingLocationMessage(host, share);
    const test = harness();
    test.query.mockResolvedValue({ SmbMountAssistance: plan });
    test.controller.setSmb({ host, share });

    test.executeCommand.mockRejectedValueOnce(new Error(openerReason));
    await test.controller.openSmb();
    expect(test.controller.snapshot()).toMatchObject({
      announcement: "",
      error: openerReason,
    });
    expect(test.onOpened).not.toHaveBeenCalled();

    test.executeCommand.mockRejectedValueOnce(new Error(missing));
    await test.controller.openSmb();
    expect(test.controller.snapshot()).toMatchObject({
      announcement: "",
      error: missing,
    });
    expect(test.onOpened).not.toHaveBeenCalled();
  });

  it("does not open when a named save is refused", async () => {
    const test = harness();
    test.query.mockResolvedValue({ SmbMountAssistance: plan });
    test.controller.setSmb({
      auto_reconnect: false,
      host,
      nickname: "media",
      share,
    });
    test.executeCommand.mockRejectedValueOnce(new Error("save refused"));

    await test.controller.openSmb();

    expect(test.executeCommand).toHaveBeenCalledTimes(1);
    expect(test.executeCommand).toHaveBeenCalledWith(
      "connections.save",
      expect.objectContaining({ kind: "smb", nickname: "media" }),
    );
    expect(test.controller.snapshot().error).toBe("save refused");
    expect(test.onOpened).not.toHaveBeenCalled();
  });
});
