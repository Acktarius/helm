import type { NetworkServer, NetworkShares } from "../generated/api";
import { nextShareBrowseRequestId } from "./networkShares";
import type {
  ConnectionFormState,
  PasswordPrompt,
  HostKeyPrompt,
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
  type SmbOpenOutcomeRead,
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
  SftpNetworkLocationDraft | SmbNetworkLocationDraft;

export type NetworkLocationParseResult =
  { ok: true; draft: NetworkLocationDraft } | { ok: false; error: string };

export type NetworkLocationField =
  "nickname" | "host" | "port" | "username" | "share";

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
const INVALID_SMB_PATH = "An SMB address must contain exactly one share name.";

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
  return {
    ...draft,
    nickname: draft.username ? `${draft.username}@${draft.host}` : draft.host,
  };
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
    if (
      !Number.isInteger(draft.port) ||
      draft.port < 1 ||
      draft.port > 65_535
    ) {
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
  addressError: string | null;
  announcement: string;
  busyAction: SmbMountAction | null;
  draft: NetworkLocationDraft;
  error: string | null;
  plan: ReturnType<SmbMountAssistanceController["snapshot"]>["plan"];
  saving: boolean;
  saveLocation: boolean;
  server: NetworkServer | null;
  browsing: boolean;
  browseError: string | null;
  browseSupported: boolean;
  sharesTruncated: boolean;
  passwordPrompt: PasswordPrompt | null;
  hostKeyPrompt: HostKeyPrompt | null;
  smbStatus: SmbMountAssistanceStatus;
}

export interface AddNetworkLocationDialogController {
  snapshot: () => AddNetworkLocationDialogSnapshot;
  setAddress: (address: string) => void;
  fillFields: () => void;
  switchType: (type: NetworkLocationType) => void;
  setSftp: (partial: Partial<Omit<SftpNetworkLocationDraft, "type">>) => void;
  setSmb: (partial: Partial<Omit<SmbNetworkLocationDraft, "type">>) => void;
  setSaveLocation: (save: boolean) => void;
  saveOnly: () => Promise<void>;
  loadSaved: () => Promise<void>;
  refreshShares: () => Promise<void>;
  browseShares: () => Promise<void>;
  connectOpen: () => Promise<void>;
  submitPassword: (password: string, storePassword: boolean) => Promise<void>;
  acceptHostKey: () => Promise<void>;
  abortAuth: () => void;
  saveSftp: () => Promise<void>;
  previewSmb: () => Promise<void>;
  copySmbCommand: () => Promise<void>;
  openSmb: () => Promise<void>;
  dispose: () => void;
}

export interface AddNetworkLocationDialogDependencies {
  connections: SftpSaveController & Partial<ConnectionsController>;
  createSmbController: (host: string) => SmbMountAssistanceController;
  createSmbActionGate: () => SmbMountActionGate;
  writeClipboard?: ClipboardWrite;
  executeCommand: SmbMountExecute;
  onMutation?: (commandId: "connections.save") => void;
  onOpened?: () => void;
  readShares?: () => Promise<NetworkShares>;
  /// Reads finished opens so a refused OS mount is still surfaced as an error.
  readOpenOutcomes?: SmbOpenOutcomeRead;
  pane?: "left" | "right";
}

export function createAddNetworkLocationDialogController(
  initialDraft: NetworkLocationDraft,
  deps: AddNetworkLocationDialogDependencies,
): AddNetworkLocationDialogController {
  let shares: NetworkShares | null = null;
  let browseHost: string | null = null;
  let browseError: string | null = null;
  let view = 0;
  let shareRead = 0;
  let alive = true;
  let address = initialDraft.host;
  let draft: NetworkLocationDraft = { ...initialDraft };
  const drafts: Partial<Record<NetworkLocationType, NetworkLocationDraft>> = {};
  const customNames: Partial<Record<NetworkLocationType, boolean>> = {
    [initialDraft.type]: Boolean(initialDraft.nickname?.trim()),
  };
  let saveLocation =
    initialDraft.type === "smb" &&
    (initialDraft.intent === "save" || initialDraft.intent === "edit");
  let announcement = "";
  const savedNickname =
    initialDraft.type === "smb" && initialDraft.intent === "edit"
      ? initialDraft.savedNickname
      : undefined;
  let formError: string | null = null;
  let addressError: string | null = null;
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
    view += 1;
    browseHost = null;
    browseError = null;
    smbController.dispose();
    smbActionGate.dispose();
    smbController = deps.createSmbController(
      next.type === "smb" ? next.host : "",
    );
    smbActionGate = deps.createSmbActionGate();
    seedSmbShare(next);
  }

  function validationError(): NetworkLocationValidationError | null {
    const invalid = addressError
      ? { field: "host" as const, message: addressError }
      : validateNetworkLocationDraft(draft);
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

  function fillFields() {
    const parsed = parseNetworkLocationAddress(address);
    if (!parsed.ok) {
      addressError = parsed.error;
      formError = parsed.error;
      if (parsed.error.includes("Passwords")) address = "";
      return;
    }
    addressError = null;
    const parsedDraft = parsed.draft;
    const previous =
      draft.type === parsedDraft.type ? draft : drafts[parsedDraft.type];
    const nextDraft: NetworkLocationDraft = {
      ...previous,
      ...parsedDraft,
      ...(previous?.auto_reconnect !== undefined
        ? { auto_reconnect: previous.auto_reconnect }
        : {}),
      ...(customNames[parsedDraft.type] && previous?.nickname
        ? { nickname: previous.nickname }
        : {}),
      ...(parsedDraft.type === "smb" && savedNickname
        ? { nickname: savedNickname }
        : {}),
    };
    drafts[draft.type] = { ...draft };
    draft = nextDraft;
    formError = null;
    resetSmbRuntime(nextDraft);
    maybeAutoQuery();
  }
  async function saveDraft() {
    if (addressError) throw new Error(addressError);
    formError = null;
    const nickname =
      savedNickname ??
      ((draft.nickname ?? "").trim() ||
        (draft.type === "smb"
          ? `${draft.host}/${draft.share}`
          : draft.username
            ? `${draft.username}@${draft.host}`
            : draft.host));
    const named = { ...draft, nickname };
    const invalid = validateNetworkLocationDraft(named);
    if (invalid) throw new Error(invalid.message);
    if (named.type === "sftp") {
      await saveSftpNetworkLocation(named, deps.connections, () =>
        deps.onMutation?.("connections.save"),
      );
    } else {
      await deps.executeCommand("connections.save", {
        kind: "smb",
        host: named.host,
        share: named.share,
        nickname,
        auto_reconnect: named.auto_reconnect ?? false,
      });
      deps.onMutation?.("connections.save");
    }
  }

  async function refreshShares() {
    if (!deps.readShares || !alive) return;
    const currentView = view;
    const read = ++shareRead;
    try {
      const result = await deps.readShares();
      if (alive && view === currentView && read === shareRead) shares = result;
    } catch (reason) {
      if (alive && view === currentView && read === shareRead)
        browseError = String(reason);
    }
  }
  function currentServer() {
    return draft.type === "smb"
      ? (shares?.servers.find((server) => server.host === draft.host) ?? null)
      : null;
  }
  async function authAction(operation: () => Promise<void>) {
    if (saving) return;
    saving = true;
    formError = null;
    announcement = "";
    try {
      await operation();
      if (alive && deps.connections.snapshot?.().connectSucceeded)
        deps.onOpened?.();
    } catch (reason) {
      if (alive)
        formError = reason instanceof Error ? reason.message : String(reason);
    } finally {
      saving = false;
    }
  }
  const controller: AddNetworkLocationDialogController = {
    snapshot: () => {
      const smb = smbController.snapshot();
      const action = smbActionGate.snapshot();
      return {
        address,
        addressError,
        announcement: announcement || action.announcement,
        busyAction: action.busyAction,
        draft: { ...draft },
        error: formError ?? action.error ?? smb.error,
        plan: smb.plan,
        saving,
        saveLocation,
        server: currentServer(),
        browsing: browseHost === draft.host,
        browseError:
          browseError ??
          currentServer()?.browse?.error ??
          shares?.browse_reason ??
          null,
        browseSupported: shares?.browse_supported ?? true,
        sharesTruncated: Boolean(
          shares?.truncated ||
          currentServer()?.truncated ||
          currentServer()?.browse?.truncated,
        ),
        passwordPrompt: deps.connections.snapshot?.().passwordPrompt ?? null,
        hostKeyPrompt: deps.connections.snapshot?.().hostKeyPrompt ?? null,
        smbStatus: smb.status,
      };
    },
    setAddress: (nextAddress) => {
      address = nextAddress;
      addressError = null;
      formError = null;
      if (
        !/^[a-z][a-z\d+.-]*:\/\//i.test(address) &&
        !address.startsWith("\\\\")
      ) {
        draft = { ...draft, host: address.trim() };
        if (draft.type === "sftp" && !customNames.sftp)
          draft = deriveSftpNickname({ ...draft, nickname: "" });
        resetSmbRuntime(draft);
        return;
      }
      fillFields();
    },
    fillFields,
    setSaveLocation: (save) => {
      saveLocation = save;
      announcement = "";
      if (!save) draft = { ...draft, auto_reconnect: false };
    },
    loadSaved: async () => {
      if (!savedNickname || !deps.connections.refresh) return;
      saving = true;
      try {
        await deps.connections.refresh();
        if (!alive) return;
        const snapshot = deps.connections.snapshot?.();
        if (snapshot?.error) throw new Error(snapshot.error);
        const saved = snapshot?.connections.find(
          (entry) => entry.nickname === savedNickname && entry.kind === "smb",
        );
        if (!saved)
          throw new Error(
            "This saved location no longer exists. Close and choose it again.",
          );
        if (draft.type === "smb") {
          draft = {
            ...draft,
            host: saved.host,
            share: saved.share ?? "",
            nickname: savedNickname,
            auto_reconnect: saved.auto_reconnect,
          };
          address = saved.host;
          resetSmbRuntime(draft);
        }
      } catch (reason) {
        if (alive)
          formError = reason instanceof Error ? reason.message : String(reason);
      } finally {
        saving = false;
      }
    },
    refreshShares,
    browseShares: async () => {
      if (addressError) {
        formError = addressError;
        return;
      }
      if (
        draft.type !== "smb" ||
        !draft.host.trim() ||
        browseHost === draft.host
      )
        return;
      const host = draft.host;
      const currentView = view;
      browseHost = host;
      browseError = null;
      const server = currentServer() ?? {
        host,
        address: `smb://${host}`,
        label: host,
        shares: [],
        truncated: false,
      };
      try {
        await deps.executeCommand("locations.browse_shares", {
          host,
          request_id: nextShareBrowseRequestId(server),
          timeout_ms: 5000,
          max_results: 128,
        });
        if (alive && view === currentView) await refreshShares();
      } catch (reason) {
        if (alive && view === currentView)
          browseError =
            reason instanceof Error ? reason.message : String(reason);
      } finally {
        if (alive && view === currentView) browseHost = null;
      }
    },
    connectOpen: async () => {
      if (addressError) {
        formError = addressError;
        return;
      }
      if (draft.type === "smb") return controller.openSmb();
      const named = deriveSftpNickname(draft);
      const invalid = validateNetworkLocationDraft(named);
      if (invalid) {
        formError = invalid.message;
        return;
      }
      await authAction(async () => {
        if (!deps.connections.connectEndpoint)
          throw new Error("SFTP connection is unavailable.");
        if (saveLocation) await saveDraft();
        await deps.connections.connectEndpoint(
          { ...named, kind: "sftp" },
          deps.pane,
        );
      });
    },
    submitPassword: (password, storePassword) =>
      authAction(async () => {
        if (!deps.connections.submitPassword)
          throw new Error("Password entry is unavailable.");
        await deps.connections.submitPassword(password, storePassword);
      }),
    acceptHostKey: () =>
      authAction(async () => {
        if (!deps.connections.acceptHostKey)
          throw new Error("Host key confirmation is unavailable.");
        await deps.connections.acceptHostKey();
      }),
    abortAuth: () => {
      deps.connections.abortHostKey?.();
      deps.connections.abortPassword?.();
      formError = null;
    },
    saveOnly: async () => {
      if (!saveLocation) {
        formError = "Check Save this location first.";
        return;
      }
      saving = true;
      announcement = "";
      try {
        await saveDraft();
        announcement = "Saved. Not connected.";
      } catch (reason) {
        formError = reason instanceof Error ? reason.message : String(reason);
      } finally {
        saving = false;
      }
    },
    switchType: (type) => {
      if (draft.type === type) return;
      drafts[draft.type] = { ...draft };
      draft = drafts[type] ?? switchNetworkLocationType(draft, type);
      address = draft.host;
      addressError = null;
      formError = null;
      resetSmbRuntime(draft);
    },
    setSftp: (partial) => {
      if (draft.type !== "sftp") return;
      if (partial.nickname !== undefined) customNames.sftp = true;
      draft = { ...draft, ...partial };
      if (!customNames.sftp)
        draft = deriveSftpNickname({ ...draft, nickname: "" });
      formError = null;
    },
    setSmb: (partial) => {
      if (draft.type !== "smb") return;
      if (partial.nickname !== undefined) customNames.smb = true;
      const previous = draft;
      const next: SmbNetworkLocationDraft = {
        ...previous,
        ...partial,
        ...(savedNickname ? { nickname: savedNickname } : {}),
      };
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
          if (saveLocation) await saveDraft();
          await openSmbMountAssistance(
            draft.host,
            draft.share,
            deps.executeCommand,
            deps.pane,
            deps.readOpenOutcomes,
          );
          if (alive) deps.onOpened?.();
        },
        "",
      );
    },
    dispose: () => {
      alive = false;
      deps.connections.abortHostKey?.();
      deps.connections.abortPassword?.();
      smbController.dispose();
      smbActionGate.dispose();
    },
  };
  return controller;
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
  if (extra.length > 0) {
    return { error: INVALID_SMB_PATH, ok: false };
  }
  const host = decoded(rawHost);
  const share = decoded(rawShare ?? "");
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
    if (
      address.toLowerCase().startsWith("sftp://") &&
      hasExplicitInvalidSftpPort(address)
    ) {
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
    return {
      error: "Network addresses cannot include a query or fragment.",
      ok: false,
    };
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
  if (extra.length > 0) {
    return { error: INVALID_SMB_PATH, ok: false };
  }
  const share = decoded(rawShare ?? "");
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
