/**
 * Connection manager overlay — saved-connection list with connected /
 * credential badges, secret-free form, delete confirm, first-time password
 * prompt, TOFU accept / host-key-mismatch refusal, disconnect.
 */
import {
  createMemo,
  createSignal,
  For,
  onCleanup,
  onMount,
  Show,
  type Accessor,
} from "solid-js";

import { query } from "../api";
import { dispatch } from "../coreCommandGateway";
import { closeShellDialog } from "./dialog";
import {
  applyConnectionPrefill,
  canAcceptHostKey,
  createConnectionsController,
  type ConnectionFormPrefill,
  type ConnectionsController,
  type ConnectionsSnapshot,
} from "./connections";

export interface ConnectionsOverlayProps {
  onClose: () => void;
  onMutation?: (commandId:
    | "connections.save"
    | "connections.connect"
    | "connections.delete"
    | "locations.connect"
    | "locations.disconnect") => void;
  /** Injected controller (tests / parent). When omitted, builds via factory. */
  controller?: ConnectionsController;
  /** One-shot, secret-free values from a discovered SFTP candidate. */
  prefill?: ConnectionFormPrefill | null;
  onPrefillConsumed?: () => void;
  /** When true, mount refreshes the list from Query::Connections. */
  resumeOnMount?: boolean;
}

export function ConnectionsOverlay(props: ConnectionsOverlayProps) {
  const controller =
    props.controller ?? createConnectionsController({ query, dispatch });
  const initialPrefill = props.prefill;
  if (initialPrefill != null) {
    applyConnectionPrefill(controller, initialPrefill);
    queueMicrotask(() => props.onPrefillConsumed?.());
  }

  const [tick, setTick] = createSignal(0);
  const [busy, setBusy] = createSignal(false);
  const [passwordDraft, setPasswordDraft] = createSignal("");
  const [selected, setSelected] = createSignal(0);
  let dialogRef: HTMLDialogElement | undefined;
  let nicknameInputRef: HTMLInputElement | undefined;
  let passwordInputRef: HTMLInputElement | undefined;

  const snap: Accessor<ConnectionsSnapshot> = createMemo(() => {
    tick();
    return controller.snapshot();
  });

  onMount(() => {
    dialogRef?.showModal();
    if (props.resumeOnMount) {
      void run(() => controller.refresh());
    }
    queueMicrotask(() => nicknameInputRef?.focus());
  });

  onCleanup(() => {
    controller.setOpen(false);
  });

  async function run(
    op: () => Promise<void>,
    mutation?: "connections.save" | "connections.connect" | "connections.delete" | "locations.connect" | "locations.disconnect",
  ) {
    setBusy(true);
    try {
      await op();
      if (mutation) props.onMutation?.(mutation);
    } finally {
      setTick((n) => n + 1);
      setBusy(false);
    }
  }

  function requestClose() {
    closeShellDialog(dialogRef);
  }

  function onDialogClose() {
    props.onClose();
  }

  function bumpForm() {
    setTick((n) => n + 1);
  }

  function onSave() {
    void run(() => controller.save(), "connections.save");
  }

  function onConnect(nickname: string) {
    void run(async () => {
      await controller.connect(nickname);
      if (controller.snapshot().passwordPrompt) {
        queueMicrotask(() => passwordInputRef?.focus());
      } else if (controller.snapshot().hostKeyPrompt == null) {
        props.onMutation?.("connections.connect");
      }
    });
  }

  function onSubmitPassword() {
    const password = passwordDraft();
    setPasswordDraft("");
    void run(async () => {
      await controller.submitPassword(password);
      if (controller.snapshot().hostKeyPrompt == null) {
        props.onMutation?.("locations.connect");
      }
    });
  }

  function onAcceptHostKey() {
    const commandId = controller.snapshot().passwordPrompt
      ? "locations.connect" as const
      : "connections.connect" as const;
    void run(() => controller.acceptHostKey(), commandId);
  }

  function onDisconnect(nickname: string) {
    void run(() => controller.disconnect(nickname), "locations.disconnect");
  }

  function onConfirmDelete() {
    const nick = snap().deleteConfirmNickname;
    if (nick == null) return;
    void run(() => controller.delete(nick), "connections.delete");
  }

  function list() {
    return snap().connections;
  }

  function highlight(): number {
    const n = list().length;
    if (n === 0) return 0;
    const i = selected();
    return i < 0 ? 0 : i >= n ? n - 1 : i;
  }

  function onKeyDown(event: KeyboardEvent) {
    if (snap().hostKeyPrompt || snap().passwordPrompt || snap().deleteConfirmNickname) {
      return;
    }
    if (event.key === "ArrowDown") {
      event.preventDefault();
      setSelected(highlight() + 1);
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      setSelected(highlight() - 1);
      return;
    }
  }

  const hostKey = () => snap().hostKeyPrompt;
  const password = () => snap().passwordPrompt;
  const form = () => snap().form;

  return (
    <dialog
      ref={dialogRef}
      class="shell-overlay connections-overlay"
      data-testid="connections-overlay"
      aria-label="Connection manager"
      onClose={onDialogClose}
      onKeyDown={onKeyDown}
    >
      <header class="shell-overlay__header">
        <h2 class="shell-overlay__title">Connections</h2>
        <p class="shell-overlay__hint">
          Saved remotes — secrets stay in the keychain, never in this form.
        </p>
      </header>

      <div class="shell-overlay__body">
        <Show when={snap().error}>
          <p
            class="shell-overlay__error"
            data-testid="connections-error"
            role="alert"
          >
            {snap().error}
          </p>
        </Show>

        <Show when={hostKey()}>
          {(prompt) => (
            <div
              class="connections-prompt"
              data-testid={
                prompt().kind === "mismatch"
                  ? "connections-hostkey-mismatch"
                  : "connections-hostkey-tofu"
              }
              role="alertdialog"
              aria-label={
                prompt().kind === "mismatch"
                  ? "Host key mismatch"
                  : "Untrusted host key"
              }
            >
              <Show
                when={prompt().kind === "mismatch"}
                fallback={
                  <>
                    <p class="shell-overlay__hint">
                      First-seen host key for {prompt().host}:{prompt().port}.
                      Accept to learn it into known_hosts and retry.
                    </p>
                    <div class="shell-overlay__actions">
                      <button
                        type="button"
                        class="shell-overlay__btn"
                        data-testid="connections-hostkey-abort"
                        onClick={() => {
                          controller.abortHostKey();
                          bumpForm();
                        }}
                      >
                        Abort
                      </button>
                      <Show when={canAcceptHostKey(prompt())}>
                        <button
                          type="button"
                          class="shell-overlay__btn shell-overlay__btn--primary"
                          data-testid="connections-hostkey-accept"
                          disabled={busy()}
                          onClick={() => onAcceptHostKey()}
                        >
                          Accept and retry
                        </button>
                      </Show>
                    </div>
                  </>
                }
              >
                <p
                  class="shell-overlay__error"
                  data-testid="connections-hostkey-mismatch-reason"
                >
                  Host key for {prompt().host}:{prompt().port} changed relative
                  to known_hosts. Connection refused — there is no accept
                  action.
                </p>
                <div class="shell-overlay__actions">
                  <button
                    type="button"
                    class="shell-overlay__btn shell-overlay__btn--primary"
                    data-testid="connections-hostkey-mismatch-dismiss"
                    onClick={() => {
                      controller.abortHostKey();
                      bumpForm();
                    }}
                  >
                    Dismiss
                  </button>
                </div>
              </Show>
            </div>
          )}
        </Show>

        <Show when={password()}>
          {(prompt) => (
            <form
              class="connections-password"
              data-testid="connections-password-prompt"
              onSubmit={(e) => {
                e.preventDefault();
                onSubmitPassword();
              }}
            >
              <p class="shell-overlay__hint">
                Password for {prompt().username}@{prompt().host}:{prompt().port}
                — stored in the keychain on success, never in connections.toml.
              </p>
              <label class="shell-overlay__hint" for="connections-password">
                Password
              </label>
              <input
                id="connections-password"
                ref={passwordInputRef}
                class="shell-overlay__filter"
                type="password"
                autocomplete="off"
                data-testid="connections-password-input"
                value={passwordDraft()}
                disabled={busy()}
                onInput={(e) => setPasswordDraft(e.currentTarget.value)}
              />
              <div class="shell-overlay__actions">
                <button
                  type="button"
                  class="shell-overlay__btn"
                  data-testid="connections-password-abort"
                  onClick={() => {
                    setPasswordDraft("");
                    controller.abortPassword();
                    bumpForm();
                  }}
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  class="shell-overlay__btn shell-overlay__btn--primary"
                  data-testid="connections-password-submit"
                  disabled={busy() || passwordDraft() === ""}
                >
                  Connect
                </button>
              </div>
            </form>
          )}
        </Show>

        <Show when={snap().deleteConfirmNickname}>
          {(nick) => (
            <div
              class="connections-prompt"
              data-testid="connections-delete-confirm"
              role="alertdialog"
            >
              <p class="shell-overlay__hint">
                Delete saved connection “{nick()}”? This does not remove
                keychain credentials.
              </p>
              <div class="shell-overlay__actions">
                <button
                  type="button"
                  class="shell-overlay__btn"
                  data-testid="connections-delete-cancel"
                  onClick={() => {
                    controller.setDeleteConfirm(null);
                    bumpForm();
                  }}
                >
                  Cancel
                </button>
                <button
                  type="button"
                  class="shell-overlay__btn shell-overlay__btn--primary"
                  data-testid="connections-delete-confirm-btn"
                  disabled={busy()}
                  onClick={() => onConfirmDelete()}
                >
                  Delete
                </button>
              </div>
            </div>
          )}
        </Show>

        <form
          class="connections-form"
          data-testid="connections-form"
          onSubmit={(e) => {
            e.preventDefault();
            onSave();
          }}
        >
          <label class="shell-overlay__hint" for="connections-nickname">
            Nickname
          </label>
          <input
            id="connections-nickname"
            ref={nicknameInputRef}
            class="shell-overlay__filter"
            type="text"
            data-testid="connections-nickname"
            value={form().nickname}
            disabled={busy()}
            onInput={(e) => {
              controller.setForm({ nickname: e.currentTarget.value });
              bumpForm();
            }}
          />
          <label class="shell-overlay__hint" for="connections-host">
            Host
          </label>
          <input
            id="connections-host"
            class="shell-overlay__filter"
            type="text"
            data-testid="connections-host"
            value={form().host}
            disabled={busy()}
            onInput={(e) => {
              controller.setForm({ host: e.currentTarget.value });
              bumpForm();
            }}
          />
          <label class="shell-overlay__hint" for="connections-port">
            Port
          </label>
          <input
            id="connections-port"
            class="shell-overlay__filter"
            type="number"
            min="1"
            data-testid="connections-port"
            value={form().port}
            disabled={busy()}
            onInput={(e) => {
              const n = Number.parseInt(e.currentTarget.value, 10);
              if (!Number.isFinite(n) || n <= 0) return;
              controller.setForm({ port: n });
              bumpForm();
            }}
          />
          <label class="shell-overlay__hint" for="connections-username">
            Username
          </label>
          <input
            id="connections-username"
            class="shell-overlay__filter"
            type="text"
            data-testid="connections-username"
            value={form().username}
            disabled={busy()}
            onInput={(e) => {
              controller.setForm({ username: e.currentTarget.value });
              bumpForm();
            }}
          />
          <label class="shell-overlay__hint" for="connections-remote-root">
            Remote root
          </label>
          <input
            id="connections-remote-root"
            class="shell-overlay__filter"
            type="text"
            data-testid="connections-remote-root"
            value={form().remote_root}
            disabled={busy()}
            onInput={(e) => {
              controller.setForm({ remote_root: e.currentTarget.value });
              bumpForm();
            }}
          />
          <label class="connections-form__check" for="connections-auto-reconnect">
            <input
              id="connections-auto-reconnect"
              type="checkbox"
              data-testid="connections-auto-reconnect"
              checked={form().auto_reconnect}
              disabled={busy()}
              onChange={(e) => {
                controller.setForm({ auto_reconnect: e.currentTarget.checked });
                bumpForm();
              }}
            />
            Auto-reconnect
          </label>
          {/* No persisted password field — secrets stay keychain-only. */}
          <div class="shell-overlay__actions">
            <Show when={snap().editingNickname}>
              <button
                type="button"
                class="shell-overlay__btn"
                data-testid="connections-form-clear"
                onClick={() => {
                  controller.clearForm();
                  bumpForm();
                }}
              >
                New
              </button>
            </Show>
            <button
              type="submit"
              class="shell-overlay__btn shell-overlay__btn--primary"
              data-testid="connections-save"
              disabled={
                busy() ||
                form().nickname === "" ||
                form().host === "" ||
                form().username === ""
              }
            >
              Save
            </button>
          </div>
        </form>

        <Show
          when={list().length > 0}
          fallback={
            <Show when={!snap().error && !snap().loading}>
              <p
                class="shell-overlay__loading"
                data-testid="connections-empty"
              >
                No saved connections.
              </p>
            </Show>
          }
        >
          <ul
            class="shell-overlay__list"
            role="listbox"
            data-testid="connections-list"
            aria-activedescendant={
              list().length > 0
                ? `connections-row-${highlight()}`
                : undefined
            }
          >
            <For each={list()}>
              {(entry, index) => (
                <li
                  id={`connections-row-${index()}`}
                  class="shell-overlay__row"
                  classList={{
                    "shell-overlay__row--active": index() === highlight(),
                  }}
                  role="option"
                  aria-selected={index() === highlight()}
                  data-testid={`connections-row-${entry.nickname}`}
                  data-nickname={entry.nickname}
                  data-connected={entry.connected ? "true" : "false"}
                  data-credential={entry.credential_present ? "true" : "false"}
                  onClick={() => setSelected(index())}
                >
                  <span class="shell-overlay__row-main">
                    <span class="shell-overlay__row-title">{entry.nickname}</span>
                    <span class="shell-overlay__row-id">
                      {entry.kind} · {entry.username}@{entry.host}:{entry.port}
                      {entry.remote_root ? ` · ${entry.remote_root}` : ""}
                    </span>
                  </span>
                  <span class="connections-badges">
                    <Show when={entry.connected}>
                      <span
                        class="connections-badge connections-badge--connected"
                        data-testid={`connections-badge-connected-${entry.nickname}`}
                      >
                        connected
                      </span>
                    </Show>
                    <Show when={entry.credential_present}>
                      <span
                        class="connections-badge connections-badge--credential"
                        data-testid={`connections-badge-credential-${entry.nickname}`}
                      >
                        keychain
                      </span>
                    </Show>
                  </span>
                  <span class="connections-row-actions">
                    <button
                      type="button"
                      class="shell-overlay__btn"
                      data-testid={`connections-edit-${entry.nickname}`}
                      disabled={busy()}
                      onClick={(e) => {
                        e.stopPropagation();
                        controller.editConnection(entry.nickname);
                        bumpForm();
                      }}
                    >
                      Edit
                    </button>
                    <Show
                      when={entry.connected}
                      fallback={
                        <button
                          type="button"
                          class="shell-overlay__btn"
                          data-testid={`connections-connect-${entry.nickname}`}
                          disabled={busy()}
                          onClick={(e) => {
                            e.stopPropagation();
                            onConnect(entry.nickname);
                          }}
                        >
                          Connect
                        </button>
                      }
                    >
                      <button
                        type="button"
                        class="shell-overlay__btn"
                        data-testid={`connections-disconnect-${entry.nickname}`}
                        disabled={busy()}
                        onClick={(e) => {
                          e.stopPropagation();
                          onDisconnect(entry.nickname);
                        }}
                      >
                        Disconnect
                      </button>
                    </Show>
                    <button
                      type="button"
                      class="shell-overlay__btn"
                      data-testid={`connections-delete-${entry.nickname}`}
                      disabled={busy()}
                      onClick={(e) => {
                        e.stopPropagation();
                        controller.setDeleteConfirm(entry.nickname);
                        bumpForm();
                      }}
                    >
                      Delete
                    </button>
                  </span>
                </li>
              )}
            </For>
          </ul>
        </Show>

        <Show when={snap().loading}>
          <p class="shell-overlay__hint" data-testid="connections-loading">
            Loading…
          </p>
        </Show>
      </div>

      <div class="shell-overlay__actions">
        <button
          type="button"
          class="shell-overlay__btn"
          data-testid="connections-close"
          onClick={() => requestClose()}
        >
          Close
        </button>
      </div>
    </dialog>
  );
}
