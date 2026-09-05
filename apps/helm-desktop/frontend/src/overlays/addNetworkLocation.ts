import type {
  ConnectionFormState,
  ConnectionsController,
} from "./connections";
import {
  copySmbMountCommand,
  openSmbMountAssistance,
  type ClipboardWrite,
  type SmbMountAction,
  type SmbMountActionGate,
  type SmbMountAssistanceController,
  type SmbMountAssistanceStatus,
  type SmbMountExecute,
} from "./smbMount";

export type NetworkLocationType = "sftp" | "smb";

export interface SftpNetworkLocationDraft {
  type: "sftp";
  nickname: string;
  host: string;
  port: number;
  username: string;
  remote_root: string;
  auto_reconnect: boolean;
}

export interface SmbNetworkLocationDraft {
  intent?: "connect" | "save" | "edit";
  savedNickname?: string;
  focusField?: "share";
  type: "smb";
  host: string;
  share: string;
  nickname?: string;
  auto_reconnect?: boolean;
}

export type NetworkLocationDraft =
  | SftpNetworkLocationDraft
  | SmbNetworkLocationDraft;

export type NetworkLocationParseResult =
  | { ok: true; draft: NetworkLocationDraft }
  | { ok: false; error: string };

export type NetworkLocationField =
  | "nickname"
  | "host"
  | "port"
  | "username"
  | "share";

export interface NetworkLocationValidationError {
  field: NetworkLocationField;
  message: string;
}

export type SftpSaveController = Pick<
  ConnectionsController,
  "clearForm" | "setForm" | "save"
>;

const INVALID_ENCODING = "The address contains invalid percent encoding.";
const INVALID_PORT = "The SFTP port must be a number from 1 to 65535.";
const MISSING_HOST = "The address must include a host.";
const INVALID_SMB_PATH =
  "An SMB address must contain exactly one share name.";

export function defaultSftpNetworkLocationDraft(): SftpNetworkLocationDraft {
  return {
    auto_reconnect: false,
    host: "",
    nickname: "",
    port: 22,
    remote_root: "/",
    type: "sftp",
    username: "",
  };
}

export function defaultSmbNetworkLocationDraft(): SmbNetworkLocationDraft {
  return { host: "", share: "", type: "smb" };
}

export function deriveSftpNickname(
  draft: SftpNetworkLocationDraft,
): SftpNetworkLocationDraft {
  if (draft.nickname.trim() !== "" || draft.host === "") return draft;
  return { ...draft, nickname: draft.host };
}

export function switchNetworkLocationType(
  draft: NetworkLocationDraft,
  type: NetworkLocationType,
): NetworkLocationDraft {
  if (draft.type === type) return draft;
  return type === "sftp"
    ? defaultSftpNetworkLocationDraft()
    : defaultSmbNetworkLocationDraft();
}

export function validateNetworkLocationDraft(
  draft: NetworkLocationDraft,
): NetworkLocationValidationError | null {
  if (draft.type === "sftp") {
    if (draft.nickname.trim() === "") {
      return { field: "nickname", message: "Enter a nickname." };
    }
    if (draft.host.trim() === "") {
      return { field: "host", message: "Enter an SFTP host." };
    }
    if (!Number.isInteger(draft.port) || draft.port < 1 || draft.port > 65_535) {
      return { field: "port", message: INVALID_PORT };
    }
    if (draft.username.trim() === "") {
      return { field: "username", message: "Enter an SFTP username." };
    }
    return null;
  }
  if (draft.host.trim() === "") {
    return { field: "host", message: "Enter an SMB host." };
  }
  if (draft.share.trim() === "") {
    return { field: "share", message: "Enter an SMB share." };
  }
  return null;
}

export async function saveSftpNetworkLocation(
  draft: SftpNetworkLocationDraft,
  controller: SftpSaveController,
  onSaved: () => void,
): Promise<void> {
  const invalid = validateNetworkLocationDraft(draft);
  if (invalid != null) throw new Error(invalid.message);

  const form: ConnectionFormState = {
    auto_reconnect: draft.auto_reconnect,
    host: draft.host,
    kind: "sftp",
    nickname: draft.nickname,
    port: draft.port,
    remote_root: draft.remote_root,
    username: draft.username,
  };
  controller.clearForm();
  controller.setForm(form);
  await controller.save();
  onSaved();
}

export interface AddNetworkLocationDialogSnapshot {
  address: string;
  announcement: string;
  busyAction: SmbMountAction | null;
  draft: NetworkLocationDraft;
  error: string | null;
  plan: ReturnType<SmbMountAssistanceController["snapshot"]>["plan"];
  saving: boolean;
  smbStatus: SmbMountAssistanceStatus;
}

export interface AddNetworkLocationDialogController {
  snapshot: () => AddNetworkLocationDialogSnapshot;
  setAddress: (address: string) => void;
  fillFields: () => void;
  switchType: (type: NetworkLocationType) => void;
  setSftp: (
    partial: Partial<Omit<SftpNetworkLocationDraft, "type">>,
  ) => void;
  setSmb: (partial: Partial<Omit<SmbNetworkLocationDraft, "type">>) => void;
  saveSftp: () => Promise<void>;
  previewSmb: () => Promise<void>;
  copySmbCommand: () => Promise<void>;
  openSmb: () => Promise<void>;
  dispose: () => void;
}

export interface AddNetworkLocationDialogDependencies {
  connections: SftpSaveController;
  createSmbController: (host: string) => SmbMountAssistanceController;
  createSmbActionGate: () => SmbMountActionGate;
  writeClipboard?: ClipboardWrite;
  executeCommand: SmbMountExecute;
  onMutation?: (commandId: "connections.save") => void;
  onOpened?: () => void;
  pane?: "left" | "right";
}

export function createAddNetworkLocationDialogController(
  initialDraft: NetworkLocationDraft,
  deps: AddNetworkLocationDialogDependencies,
): AddNetworkLocationDialogController {
  let address = "";
  let draft: NetworkLocationDraft = { ...initialDraft };
  let formError: string | null = null;
  let saving = false;
  let smbController = deps.createSmbController(
    draft.type === "smb" ? draft.host : "",
  );
  let smbActionGate = deps.createSmbActionGate();

  function seedSmbShare(next: NetworkLocationDraft) {
    if (next.type !== "smb") return;
    smbController.setShare(next.share);
    smbActionGate.setShare(next.share);
  }
  seedSmbShare(draft);

  function maybeAutoQuery() {
    if (draft.type !== "smb") return;
    if (validateNetworkLocationDraft(draft) != null) return;
    void smbController.preview();
  }

  function resetSmbRuntime(next: NetworkLocationDraft) {
    smbController.dispose();
    smbActionGate.dispose();
    smbController = deps.createSmbController(
      next.type === "smb" ? next.host : "",
    );
    smbActionGate = deps.createSmbActionGate();
    seedSmbShare(next);
  }

  function validationError(): NetworkLocationValidationError | null {
    const invalid = validateNetworkLocationDraft(draft);
    formError = invalid?.message ?? null;
    return invalid;
  }

  async function runSmbAction(
    action: SmbMountAction,
    operation: () => Promise<void>,
    success: string,
  ): Promise<void> {
    await smbActionGate.run(action, operation, success);
  }

  return {
    snapshot: () => {
      const smb = smbController.snapshot();
      const action = smbActionGate.snapshot();
      return {
        address,
        announcement: action.announcement,
        busyAction: action.busyAction,
        draft: { ...draft },
        error: formError ?? action.error ?? smb.error,
        plan: smb.plan,
        saving,
        smbStatus: smb.status,
      };
    },
    setAddress: (nextAddress) => {
      address = nextAddress;
      formError = null;
    },
    fillFields: () => {
      const parsed = parseNetworkLocationAddress(address);
      if (!parsed.ok) {
        formError = parsed.error;
        return;
      }
      let nextDraft = parsed.draft;
      if (
        nextDraft.type === "sftp" &&
        draft.type === "sftp" &&
        draft.nickname.trim() !== ""
      ) {
        nextDraft = deriveSftpNickname({
          ...nextDraft,
          nickname: draft.nickname,
        });
      }
      draft = nextDraft;
      formError = null;
      resetSmbRuntime(nextDraft);
      maybeAutoQuery();
    },
    switchType: (type) => {
      if (draft.type === type) return;
      draft = switchNetworkLocationType(draft, type);
      formError = null;
      resetSmbRuntime(draft);
    },
    setSftp: (partial) => {
      if (draft.type !== "sftp") return;
      draft = { ...draft, ...partial };
      formError = null;
    },
    setSmb: (partial) => {
      if (draft.type !== "smb") return;
      const previous = draft;
      const next: SmbNetworkLocationDraft = { ...previous, ...partial };
      draft = next;
      formError = null;
      const endpointChanged =
        next.host !== previous.host || next.share !== previous.share;
      if (next.host !== previous.host) {
        resetSmbRuntime(next);
      } else if (next.share !== previous.share) {
        smbController.setShare(next.share);
        smbActionGate.setShare(next.share);
      }
      if (endpointChanged) maybeAutoQuery();
    },
    saveSftp: async () => {
      if (draft.type !== "sftp" || validationError() != null) return;
      saving = true;
      try {
        await saveSftpNetworkLocation(draft, deps.connections, () => {
          deps.onMutation?.("connections.save");
        });
      } catch (reason) {
        formError = reason instanceof Error ? reason.message : String(reason);
      } finally {
        saving = false;
      }
    },
    previewSmb: async () => {
      if (draft.type !== "smb" || validationError() != null) return;
      await runSmbAction("preview", () => smbController.preview(), "");
    },
    copySmbCommand: async () => {
      const plan = smbController.snapshot().plan;
      if (draft.type !== "smb" || plan == null) return;
      await runSmbAction(
        "copy",
        () => copySmbMountCommand(plan.command, deps.writeClipboard),
        "Command copied.",
      );
    },
    openSmb: async () => {
      if (draft.type !== "smb" || validationError() != null) return;
      await runSmbAction(
        "open",
        async () => {
          if (draft.type !== "smb") return;
          const nickname = (draft.nickname ?? "").trim();
          if (nickname !== "") {
            await deps.executeCommand("connections.save", {
              auto_reconnect: draft.auto_reconnect ?? false,
              host: draft.host,
              kind: "smb",
              nickname,
              share: draft.share,
            });
            deps.onMutation?.("connections.save");
          }
          await openSmbMountAssistance(
            draft.host,
            draft.share,
            deps.executeCommand,
            deps.pane,
          );
          deps.onOpened?.();
        },
        "",
      );
    },
    dispose: () => {
      smbController.dispose();
      smbActionGate.dispose();
    },
  };
}

function decoded(value: string): string | null {
  try {
    return decodeURIComponent(value);
  } catch {
    return null;
  }
}

function parseUncAddress(address: string): NetworkLocationParseResult {
  const [rawHost, rawShare, ...extra] = address.slice(2).split("\\");
  if (rawHost == null || rawHost === "") {
    return { error: MISSING_HOST, ok: false };
  }
  if (rawShare == null || rawShare === "" || extra.length > 0) {
    return { error: INVALID_SMB_PATH, ok: false };
  }
  const host = decoded(rawHost);
  const share = decoded(rawShare);
  if (host == null || share == null) {
    return { error: INVALID_ENCODING, ok: false };
  }
  if (share.includes("/") || share.includes("\\")) {
    return { error: INVALID_SMB_PATH, ok: false };
  }
  return { draft: { host, share, type: "smb" }, ok: true };
}

function hasExplicitInvalidSftpPort(address: string): boolean {
  const authority = address.slice("sftp://".length).split(/[/?#]/, 1)[0] ?? "";
  const hostPart = authority.includes("@")
    ? authority.slice(authority.lastIndexOf("@") + 1)
    : authority;
  if (hostPart.startsWith("[")) {
    const close = hostPart.indexOf("]");
    return close >= 0 && hostPart.slice(close + 1).startsWith(":");
  }
  return hostPart.includes(":");
}

function parseUrlAddress(address: string): NetworkLocationParseResult {
  if (decoded(address) == null) {
    return { error: INVALID_ENCODING, ok: false };
  }

  let url: URL;
  try {
    url = new URL(address);
  } catch {
    if (address.toLowerCase().startsWith("sftp://") && hasExplicitInvalidSftpPort(address)) {
      return { error: INVALID_PORT, ok: false };
    }
    return { error: MISSING_HOST, ok: false };
  }

  if (url.protocol !== "sftp:" && url.protocol !== "smb:") {
    return {
      error: "Only sftp://, smb://, and UNC addresses are supported.",
      ok: false,
    };
  }
  if (url.hostname === "") return { error: MISSING_HOST, ok: false };
  if (url.password !== "") {
    return {
      error: "Passwords are not accepted in network addresses.",
      ok: false,
    };
  }
  if (url.search !== "" || url.hash !== "") {
    return { error: "Network addresses cannot include a query or fragment.", ok: false };
  }

  if (url.protocol === "sftp:") {
    const port = url.port === "" ? 22 : Number(url.port);
    if (!Number.isInteger(port) || port < 1 || port > 65_535) {
      return { error: INVALID_PORT, ok: false };
    }
    const username = decoded(url.username);
    const remoteRoot = decoded(url.pathname);
    if (username == null || remoteRoot == null) {
      return { error: INVALID_ENCODING, ok: false };
    }
    return {
      draft: deriveSftpNickname({
        ...defaultSftpNetworkLocationDraft(),
        host: url.hostname,
        port,
        remote_root: remoteRoot === "" ? "/" : remoteRoot,
        username,
      }),
      ok: true,
    };
  }

  if (url.username !== "") {
    return { error: "SMB addresses cannot include a username.", ok: false };
  }
  if (url.port !== "") {
    return { error: "SMB addresses cannot include a port.", ok: false };
  }
  const [rawShare, ...extra] = url.pathname.slice(1).split("/");
  if (rawShare == null || rawShare === "" || extra.length > 0) {
    return { error: INVALID_SMB_PATH, ok: false };
  }
  const share = decoded(rawShare);
  if (share == null) return { error: INVALID_ENCODING, ok: false };
  if (share.includes("/") || share.includes("\\")) {
    return { error: INVALID_SMB_PATH, ok: false };
  }
  return {
    draft: { host: url.hostname, share, type: "smb" },
    ok: true,
  };
}

export function parseNetworkLocationAddress(
  input: string,
): NetworkLocationParseResult {
  const address = input.trim();
  if (address.startsWith("\\\\")) return parseUncAddress(address);
  if (!/^[a-z][a-z\d+.-]*:\/\//i.test(address)) {
    return {
      error: "Only sftp://, smb://, and UNC addresses are supported.",
      ok: false,
    };
  }
  return parseUrlAddress(address);
}
