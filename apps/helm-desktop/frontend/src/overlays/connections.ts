/**
 * Pure connection-manager controller — Query::Connections list, save/edit/
 * delete, connect routing (keychain vs first-time password → locations.connect
 * + store_password), TOFU / mismatch prompts keyed off typed ApiErrorKind.
 * No DOM; overlay chrome is ConnectionsOverlay.tsx (task 6.2).
 */
import { CoreError } from "../api";
import type {
  ApiErrorKind,
  Command,
  ConnectionInfo,
  Query,
  QueryResult,
} from "../generated/api";

export interface ConnectionFormState {
  nickname: string;
  host: string;
  port: number;
  username: string;
  remote_root: string;
  auto_reconnect: boolean;
  kind: "sftp";
}

/** First-time password entry — never persisted into the form/store. */
export interface PasswordPrompt {
  nickname: string;
  host: string;
  port: number;
  username: string;
  remote_root: string;
}

export type HostKeyPrompt =
  | { kind: "untrusted"; host: string; port: number }
  | { kind: "mismatch"; host: string; port: number };

export interface ConnectionsSnapshot {
  connectSucceeded: boolean;
  connections: ConnectionInfo[];
  form: ConnectionFormState;
  /** Nickname being edited, or null when the form is for create. */
  editingNickname: string | null;
  loading: boolean;
  /** Load/mutation failure reason — never silently empty on malformed store. */
  error: string | null;
  open: boolean;
  passwordPrompt: PasswordPrompt | null;
  hostKeyPrompt: HostKeyPrompt | null;
  deleteConfirmNickname: string | null;
}

export type ConnectionsQueryFn = (q: Query) => Promise<QueryResult>;
export type ConnectionsDispatchFn = (
  command: Command,
) => Promise<QueryResult | null>;

export interface ConnectionsController {
  snapshot: () => ConnectionsSnapshot;
  setOpen: (open: boolean) => void;
  setForm: (partial: Partial<ConnectionFormState>) => void;
  editConnection: (nickname: string) => void;
  clearForm: () => void;
  setDeleteConfirm: (nickname: string | null) => void;
  /**
   * Optional OpenSSH known_hosts path for connect/TOFU (autorun / tests).
   * Omitted → core default (`~/.ssh/known_hosts`).
   */
  setKnownHostsPath: (path: string | null) => void;
  refresh: () => Promise<void>;
  save: () => Promise<void>;
  delete: (nickname: string) => Promise<void>;
  connect: (nickname: string) => Promise<void>;
  connectEndpoint: (endpoint: ConnectionFormState, pane?: "left" | "right") => Promise<void>;
  submitPassword: (password: string, storePassword?: boolean) => Promise<void>;
  abortPassword: () => void;
  acceptHostKey: () => Promise<void>;
  abortHostKey: () => void;
  disconnect: (nickname: string) => Promise<void>;
}

/** Secret-free values handed from a discovered SFTP service to a new form. */
export type ConnectionFormPrefill = ConnectionFormState;

/** Start from the create defaults so an older edit cannot leak into a discovery handoff. */
export function applyConnectionPrefill(
  controller: ConnectionsController,
  prefill: ConnectionFormPrefill,
): void {
  controller.clearForm();
  controller.setForm(prefill);
}

export function defaultConnectionForm(): ConnectionFormState {
  return {
    nickname: "",
    host: "",
    port: 22,
    username: "",
    remote_root: "/",
    auto_reconnect: false,
    kind: "sftp",
  };
}

export function formFromConnection(c: ConnectionInfo): ConnectionFormState {
  return {
    nickname: c.nickname,
    host: c.host,
    port: c.port,
    username: c.username,
    remote_root: c.remote_root ?? "/",
    auto_reconnect: c.auto_reconnect,
    kind: "sftp",
  };
}

/** Mirror of `helm_core::sftp_location_id` for disconnect args. */
export function sftpLocationId(
  username: string,
  host: string,
  port: number,
  remoteRoot: string,
): string {
  const root = normalizeRemoteRoot(remoteRoot);
  return `loc:sftp:${username}@${host}:${port}${root}`;
}

function normalizeRemoteRoot(root: string): string {
  if (root === "" || root === "/") return "/";
  const trimmed = root.startsWith("/") ? root : `/${root}`;
  return trimmed.length > 1 && trimmed.endsWith("/")
    ? trimmed.slice(0, -1)
    : trimmed;
}

/** Kind-specific list subtitle: SFTP endpoint vs SMB host + share. */
export function connectionRowSubtitle(c: ConnectionInfo): string {
  if (c.kind === "smb") {
    const share = c.share?.trim();
    return share
      ? `${c.kind} · ${c.host} · ${share}`
      : `${c.kind} · ${c.host}`;
  }
  const extra = c.remote_root ? ` · ${c.remote_root}` : "";
  return `${c.kind} · ${c.username}@${c.host}:${c.port}${extra}`;
}

/** Helm keychain badge is SFTP-only; SMB never shows one. */
export function showsCredentialBadge(c: ConnectionInfo): boolean {
  return c.kind !== "smb" && c.credential_present;
}

/** First-time SFTP needs a password prompt; SMB Open does not. */
export function connectNeedsPassword(c: ConnectionInfo): boolean {
  return c.kind !== "smb" && !c.credential_present;
}

function kindObject(
  kind: ApiErrorKind,
): Record<string, { host: string; port: number }> | null {
  if (kind == null || typeof kind !== "object") return null;
  return kind as Record<string, { host: string; port: number }>;
}

export function isHostKeyUntrusted(
  err: unknown,
): { host: string; port: number } | null {
  if (!(err instanceof CoreError)) return null;
  const obj = kindObject(err.api.kind);
  if (obj == null || !("HostKeyUntrusted" in obj)) return null;
  const body = obj.HostKeyUntrusted;
  if (body == null || typeof body.host !== "string") return null;
  return { host: body.host, port: body.port };
}

export function isHostKeyMismatch(
  err: unknown,
): { host: string; port: number } | null {
  if (!(err instanceof CoreError)) return null;
  const obj = kindObject(err.api.kind);
  if (obj == null || !("HostKeyMismatch" in obj)) return null;
  const body = obj.HostKeyMismatch;
  if (body == null || typeof body.host !== "string") return null;
  return { host: body.host, port: body.port };
}

export function hostKeyPromptFromError(err: unknown): HostKeyPrompt | null {
  const untrusted = isHostKeyUntrusted(err);
  if (untrusted) {
    return { kind: "untrusted", host: untrusted.host, port: untrusted.port };
  }
  const mismatch = isHostKeyMismatch(err);
  if (mismatch) {
    return { kind: "mismatch", host: mismatch.host, port: mismatch.port };
  }
  return null;
}

/** Mismatch must never offer accept; untrusted may. */
export function canAcceptHostKey(prompt: HostKeyPrompt): boolean {
  return prompt.kind === "untrusted";
}

function errorMessage(err: unknown): string {
  if (err instanceof Error) return err.message;
  return String(err);
}

function emptySnapshot(): ConnectionsSnapshot {
  return {
    connectSucceeded: false,
    connections: [],
    form: defaultConnectionForm(),
    editingNickname: null,
    loading: false,
    error: null,
    open: false,
    passwordPrompt: null,
    hostKeyPrompt: null,
    deleteConfirmNickname: null,
  };
}

type PendingConnect =
  | { mode: "keychain"; nickname: string }
  | {
      mode: "password";
      nickname: string;
      host: string;
      port: number;
      username: string;
      remote_root: string;
      password: string;
      direct?: boolean;
      pane?: "left" | "right";
      storePassword?: boolean;
    };

/**
 * Stateful connection-manager machine over injected query/dispatch.
 */
export function createConnectionsController(deps: {
  query: ConnectionsQueryFn;
  dispatch: ConnectionsDispatchFn;
}): ConnectionsController {
  let state = emptySnapshot();
  let fetchGeneration = 0;
  let pendingConnect: PendingConnect | null = null;
  let endpointContext: { pane?: "left" | "right" } | null = null;
  let knownHostsPath: string | null = null;

  function hostKeyArgs(acceptNew: boolean): Record<string, unknown> {
    const args: Record<string, unknown> = {
      accept_new_host_key: acceptNew,
    };
    if (knownHostsPath != null) {
      args.known_hosts_path = knownHostsPath;
    }
    return args;
  }

  async function fetchList(opts: { loading: boolean }): Promise<void> {
    const gen = ++fetchGeneration;
    if (opts.loading) {
      state = { ...state, loading: true, error: null };
    }
    try {
      const result = await deps.query("Connections");
      if (gen !== fetchGeneration) return;
      if (!("Connections" in result)) {
        throw new Error(
          `expected a Connections result, got ${Object.keys(result)[0]}`,
        );
      }
      state = {
        ...state,
        connections: [...result.Connections],
        loading: false,
        error: null,
      };
    } catch (err) {
      if (gen !== fetchGeneration) return;
      state = {
        ...state,
        connections: [],
        loading: false,
        error: errorMessage(err),
      };
    }
  }

  async function refresh(): Promise<void> {
    state = { ...state, open: true };
    await fetchList({ loading: true });
  }

  async function save(): Promise<void> {
    const form = state.form;
    state = { ...state, loading: true, error: null };
    try {
      await deps.dispatch({
        Execute: {
          id: "connections.save",
          args: {
            nickname: form.nickname,
            host: form.host,
            port: form.port,
            username: form.username,
            remote_root: form.remote_root,
            auto_reconnect: form.auto_reconnect,
            kind: form.kind,
          },
        },
      });
      state = {
        ...state,
        form: defaultConnectionForm(),
        editingNickname: null,
      };
      await fetchList({ loading: false });
    } catch (err) {
      state = { ...state, loading: false, error: errorMessage(err) };
      throw err;
    }
  }

  async function deleteConnection(nickname: string): Promise<void> {
    state = {
      ...state,
      loading: true,
      error: null,
      deleteConfirmNickname: null,
    };
    try {
      await deps.dispatch({
        Execute: {
          id: "connections.delete",
          args: { nickname },
        },
      });
      await fetchList({ loading: false });
    } catch (err) {
      state = { ...state, loading: false, error: errorMessage(err) };
      throw err;
    }
  }

  function findEntry(nickname: string): ConnectionInfo | undefined {
    return state.connections.find((e) => e.nickname === nickname);
  }

  async function dispatchKeychainConnect(
    nickname: string,
    acceptNew: boolean,
  ): Promise<void> {
    pendingConnect = { mode: "keychain", nickname };
    try {
      await deps.dispatch({
        Execute: {
          id: "connections.connect",
          args: {
            nickname,
            ...hostKeyArgs(acceptNew),
          },
        },
      });
      pendingConnect = null;
      state = { ...state, connectSucceeded: true, hostKeyPrompt: null, passwordPrompt: null };
      await fetchList({ loading: false });
    } catch (err) {
      const prompt = hostKeyPromptFromError(err);
      if (prompt) {
        state = { ...state, loading: false, hostKeyPrompt: prompt, error: null };
        return;
      }
      pendingConnect = null;
      state = { ...state, loading: false, error: errorMessage(err) };
      throw err;
    }
  }

  async function dispatchPasswordConnect(
    pending: Extract<PendingConnect, { mode: "password" }>,
    acceptNew: boolean,
  ): Promise<void> {
    pendingConnect = pending;
    try {
      await deps.dispatch({
        Execute: {
          id: "locations.connect",
          args: {
            host: pending.host,
            port: pending.port,
            username: pending.username,
            password: pending.password,
            remote_root: pending.remote_root,
            store_password: pending.storePassword ?? true,
            ...(pending.pane ? { pane: pending.pane } : {}),
            ...hostKeyArgs(acceptNew),
          },
        },
      });
      // The direct command is the one route allowed to carry the one-shot
      // password and store it. Re-enter through the saved command once that
      // succeeds so core replaces the deterministic mount with the saved
      // nickname as its Location label; otherwise PaneChrome falls back to
      // `user@host` for every first-time saved connection.
      if (!pending.direct) await deps.dispatch({
        Execute: {
          id: "connections.connect",
          args: {
            nickname: pending.nickname,
            ...hostKeyArgs(acceptNew),
          },
        },
      });
      pendingConnect = null;
      state = { ...state, connectSucceeded: true, hostKeyPrompt: null, passwordPrompt: null };
      await fetchList({ loading: false });
    } catch (err) {
      if (pending.direct && pending.password === "" && err instanceof CoreError && err.api.kind === "CredentialMissing") {
        pendingConnect = null;
        state = { ...state, loading: false, error: null, passwordPrompt: {
          nickname: pending.nickname, host: pending.host, port: pending.port,
          username: pending.username, remote_root: pending.remote_root,
        } };
        return;
      }
      const prompt = hostKeyPromptFromError(err);
      if (prompt) {
        state = { ...state, loading: false, hostKeyPrompt: prompt, error: null };
        return;
      }
      pendingConnect = null;
      state = { ...state, loading: false, error: errorMessage(err) };
      throw err;
    }
  }

  async function connectEndpoint(endpoint: ConnectionFormState, pane?: "left" | "right"): Promise<void> {
    endpointContext = { pane };
    state = { ...state, connectSucceeded: false, loading: true, error: null, hostKeyPrompt: null, passwordPrompt: null };
    await dispatchPasswordConnect({ ...endpoint, mode: "password", password: "", direct: true, pane, storePassword: false }, false);
  }

  async function connect(nickname: string): Promise<void> {
    endpointContext = null;
    const entry = findEntry(nickname);
    if (entry == null) {
      throw new Error(`unknown connection: ${nickname}`);
    }
    state = {
      ...state,
      loading: true,
      error: null,
      hostKeyPrompt: null,
      passwordPrompt: null,
    };
    if (connectNeedsPassword(entry)) {
      state = {
        ...state,
        loading: false,
        passwordPrompt: {
          nickname: entry.nickname,
          host: entry.host,
          port: entry.port,
          username: entry.username,
          remote_root: entry.remote_root ?? "/",
        },
      };
      return;
    }
    await dispatchKeychainConnect(nickname, false);
  }

  async function submitPassword(password: string, storePassword = true): Promise<void> {
    const prompt = state.passwordPrompt;
    if (prompt == null) {
      throw new Error("no password prompt open");
    }
    state = { ...state, loading: true, error: null };
    await dispatchPasswordConnect(
      {
        mode: "password",
        nickname: prompt.nickname,
        host: prompt.host,
        port: prompt.port,
        username: prompt.username,
        remote_root: prompt.remote_root,
        password,
        storePassword,
        ...(endpointContext ? { direct: true, pane: endpointContext.pane } : {}),
      },
      false,
    );
  }

  async function acceptHostKey(): Promise<void> {
    const prompt = state.hostKeyPrompt;
    if (prompt == null) {
      throw new Error("no host-key prompt open");
    }
    if (!canAcceptHostKey(prompt)) {
      throw new Error(
        "host-key mismatch cannot be accepted — refuse and verify the host",
      );
    }
    const pending = pendingConnect;
    if (pending == null) {
      throw new Error("no pending connect to retry");
    }
    state = { ...state, loading: true, error: null };
    if (pending.mode === "keychain") {
      await dispatchKeychainConnect(pending.nickname, true);
    } else {
      await dispatchPasswordConnect(pending, true);
    }
  }

  async function disconnect(nickname: string): Promise<void> {
    const entry = findEntry(nickname);
    if (entry == null) {
      throw new Error(`unknown connection: ${nickname}`);
    }
    const id = entry.location_id;
    state = { ...state, loading: true, error: null };
    try {
      await deps.dispatch({
        Execute: {
          id: "locations.disconnect",
          args: { id },
        },
      });
      await fetchList({ loading: false });
    } catch (err) {
      state = { ...state, loading: false, error: errorMessage(err) };
      throw err;
    }
  }

  return {
    snapshot: () => ({
      ...state,
      connections: [...state.connections],
      form: { ...state.form },
      passwordPrompt: state.passwordPrompt
        ? { ...state.passwordPrompt }
        : null,
      hostKeyPrompt: state.hostKeyPrompt ? { ...state.hostKeyPrompt } : null,
    }),
    setOpen: (open) => {
      state = { ...state, open };
    },
    setForm: (partial) => {
      state = { ...state, form: { ...state.form, ...partial } };
    },
    editConnection: (nickname) => {
      const entry = findEntry(nickname);
      if (entry == null) return;
      state = {
        ...state,
        editingNickname: nickname,
        form: formFromConnection(entry),
      };
    },
    clearForm: () => {
      state = {
        ...state,
        form: defaultConnectionForm(),
        editingNickname: null,
      };
    },
    setDeleteConfirm: (nickname) => {
      state = { ...state, deleteConfirmNickname: nickname };
    },
    setKnownHostsPath: (path) => {
      knownHostsPath = path;
    },
    refresh,
    save,
    delete: deleteConnection,
    connect,
    connectEndpoint,
    submitPassword,
    abortPassword: () => {
      state = { ...state, passwordPrompt: null };
      pendingConnect = null;
    },
    acceptHostKey,
    abortHostKey: () => {
      state = { ...state, hostKeyPrompt: null };
      pendingConnect = null;
    },
    disconnect,
  };
}

/** Esc / Close — clear the open signal and restore pane focus. */
export async function dismissConnections(deps: {
  clearOpen: () => void;
  focusPane: () => void;
}): Promise<void> {
  deps.clearOpen();
  deps.focusPane();
}
