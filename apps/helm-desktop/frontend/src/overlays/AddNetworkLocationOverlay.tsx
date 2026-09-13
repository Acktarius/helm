import { createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { query } from "../api";
import { dispatch, execute } from "../coreCommandGateway";
import {
  createAddNetworkLocationDialogController,
  defaultSftpNetworkLocationDraft,
  deriveSftpNickname,
  validateNetworkLocationDraft,
  type AddNetworkLocationDialogController,
  type NetworkLocationDraft,
  type NetworkLocationType,
  type SftpNetworkLocationDraft,
  type SmbNetworkLocationDraft,
} from "./addNetworkLocation";
import {
  createConnectionsController,
  type ConnectionsController,
} from "./connections";
import { closeShellDialog } from "./dialog";
import { loadNetworkShares, readOpenOutcomes } from "./networkShares";
import {
  createSmbMountActionGate,
  createSmbMountAssistanceController,
  type ClipboardWrite,
  type SmbMountActionGate,
  type SmbMountAssistanceController,
  type SmbMountExecute,
} from "./smbMount";

export interface AddNetworkLocationOverlayProps {
  onClose: () => void;
  onMutation?: (commandId: "connections.save") => void;
  onOpened?: () => void;
  initialDraft?: NetworkLocationDraft;
  controller?: ConnectionsController;
  dialogController?: AddNetworkLocationDialogController;
  createSmbController?: (host: string) => SmbMountAssistanceController;
  createSmbActionGate?: () => SmbMountActionGate;
  writeClipboard?: ClipboardWrite;
  executeCommand?: SmbMountExecute;
  pane?: "left" | "right";
}

export function AddNetworkLocationOverlay(
  props: AddNetworkLocationOverlayProps,
) {
  const connectionsController =
    props.controller ?? createConnectionsController({ query, dispatch });
  const initialDraft = props.initialDraft ?? defaultSftpNetworkLocationDraft();
  const dialogController =
    props.dialogController ??
    createAddNetworkLocationDialogController(initialDraft, {
      connections: connectionsController,
      createSmbActionGate: () =>
        props.createSmbActionGate?.() ?? createSmbMountActionGate(),
      createSmbController: (host) =>
        props.createSmbController?.(host) ??
        createSmbMountAssistanceController(host, query),
      executeCommand: props.executeCommand ?? execute,
      readShares: loadNetworkShares,
      readOpenOutcomes,
      onMutation: props.onMutation,
      onOpened: () => {
        props.onOpened?.();
        closeShellDialog(dialogRef);
      },
      pane: props.pane,
      writeClipboard: props.writeClipboard,
    });
  const [tick, setTick] = createSignal(0);
  const [password, setPassword] = createSignal("");
  const [storePassword, setStorePassword] = createSignal(false);
  const [advanced, setAdvanced] = createSignal(false);
  let dialogRef: HTMLDialogElement | undefined;
  let addressInputRef: HTMLInputElement | undefined;
  let shareInputRef: HTMLInputElement | undefined;
  let usernameInputRef: HTMLInputElement | undefined;
  let portInputRef: HTMLInputElement | undefined;
  let passwordInputRef: HTMLInputElement | undefined;
  let trustButtonRef: HTMLButtonElement | undefined;
  const bump = () => setTick((value) => value + 1);
  const snap = () => {
    tick();
    return dialogController.snapshot();
  };
  const draft = () => snap().draft;
  const sftp = () => draft() as SftpNetworkLocationDraft;
  const smb = () => draft() as SmbNetworkLocationDraft;
  const busy = () => snap().saving || snap().busyAction != null;
  const authenticating = () =>
    snap().passwordPrompt != null || snap().hostKeyPrompt != null;
  const locked = () => busy() || authenticating();
  const name = () =>
    draft().nickname?.trim() ||
    (draft().type === "smb"
      ? `${draft().host}/${smb().share}`
      : deriveSftpNickname(sftp()).nickname);
  const invalid = () =>
    validateNetworkLocationDraft({ ...draft(), nickname: name() });
  const fieldError = (field: string) =>
    snap().error != null && invalid()?.field === field
      ? invalid()?.message
      : null;

  onMount(() => {
    dialogRef?.showModal();
    run(async () => {
      await dialogController.loadSaved();
      await dialogController.refreshShares();
    });
    queueMicrotask(() => {
      if (
        initialDraft.type === "smb" &&
        (initialDraft.focusField === "share" ||
          (initialDraft.host !== "" && initialDraft.share === ""))
      ) {
        shareInputRef?.focus();
      } else if (
        initialDraft.type === "sftp" &&
        initialDraft.host !== "" &&
        initialDraft.username === ""
      ) {
        usernameInputRef?.focus();
      } else addressInputRef?.focus();
    });
  });
  onCleanup(() => {
    setPassword("");
    connectionsController.setOpen(false);
    dialogController.dispose();
  });
  function update(
    partial: Partial<SftpNetworkLocationDraft> &
      Partial<SmbNetworkLocationDraft>,
  ) {
    if (draft().type === "sftp") dialogController.setSftp(partial);
    else dialogController.setSmb(partial);
    bump();
  }
  function run(operation: () => Promise<void>) {
    const pending = operation();
    bump();
    void pending.finally(() => {
      bump();
      queueMicrotask(() => {
        if (snap().hostKeyPrompt) trustButtonRef?.focus();
        else if (snap().passwordPrompt) passwordInputRef?.focus();
        else if (snap().error && invalid()) {
          if (invalid()?.field === "port") {
            setAdvanced(true);
            queueMicrotask(() => portInputRef?.focus());
          } else if (invalid()?.field === "share") shareInputRef?.focus();
          else if (invalid()?.field === "username") usernameInputRef?.focus();
          else addressInputRef?.focus();
        }
      });
    });
  }
  function abortAuth() {
    setPassword("");
    dialogController.abortAuth();
    bump();
    addressInputRef?.focus();
  }

  return (
    <dialog
      ref={dialogRef}
      class="shell-overlay add-network-location-overlay"
      data-testid="add-network-location-overlay"
      aria-labelledby="add-network-location-title"
      onClose={props.onClose}
      onKeyDown={(event) => event.stopPropagation()}
    >
      <header class="shell-overlay__header">
        <h2 id="add-network-location-title" class="shell-overlay__title">
          Connect to server
        </h2>
      </header>
      <div class="shell-overlay__body add-network-location-overlay__body">
        <form
          id="network-location-form"
          onSubmit={(event) => {
            event.preventDefault();
            if (!locked()) run(() => dialogController.connectOpen());
          }}
        >
          <fieldset
            disabled={locked()}
            class="add-network-location-overlay__fieldset"
          >
            <div class="add-network-location-overlay__address">
              <label for="network-location-address">Server or address</label>
              <input
                ref={addressInputRef}
                id="network-location-address"
                data-testid="network-location-address"
                class="shell-overlay__filter"
                value={snap().address}
                aria-describedby="network-location-examples network-location-host-error"
                aria-invalid={Boolean(fieldError("host"))}
                required
                aria-required="true"
                onInput={(event) => {
                  dialogController.setAddress(event.currentTarget.value);
                  bump();
                }}
              />
            </div>
            <p id="network-location-examples" class="shell-overlay__hint">
              smb://atheneum · {String.raw`\\server\share`} · sftp://user@host
            </p>
            <Show when={fieldError("host")}>
              <p id="network-location-host-error" class="shell-overlay__error">
                {fieldError("host")}
              </p>
            </Show>
            <div class="add-network-location-overlay__type-field">
              <label for="network-location-type">Protocol</label>
              <select
                id="network-location-type"
                data-testid="network-location-type"
                class="shell-overlay__filter add-network-location-overlay__select"
                value={draft().type}
                onChange={(event) => {
                  dialogController.switchType(
                    event.currentTarget.value as NetworkLocationType,
                  );
                  bump();
                }}
              >
                <option value="sftp">SFTP</option>
                <option value="smb">SMB</option>
              </select>
            </div>
            <Show when={draft().type === "smb"}>
              <div class="add-network-location-overlay__fields">
                <label for="network-location-share">Share</label>
                <div>
                  <input
                    ref={shareInputRef}
                    id="network-location-share"
                    data-testid="network-location-share"
                    list="network-location-shares"
                    class="shell-overlay__filter"
                    value={smb().share}
                    aria-describedby="network-location-share-hint network-location-share-error"
                    aria-invalid={Boolean(fieldError("share"))}
                    onInput={(event) =>
                      update({ share: event.currentTarget.value })
                    }
                  />
                  <datalist id="network-location-shares">
                    <For each={snap().server?.shares}>
                      {(share) => <option value={share.share} />}
                    </For>
                  </datalist>
                  <p
                    id="network-location-share-hint"
                    class="shell-overlay__hint"
                  >
                    Choose a known share or enter its name.
                  </p>
                  <Show when={fieldError("share")}>
                    <p
                      id="network-location-share-error"
                      class="shell-overlay__error"
                    >
                      {fieldError("share")}
                    </p>
                  </Show>
                  <button
                    type="button"
                    class="shell-overlay__btn"
                    data-testid="network-location-browse"
                    disabled={
                      !draft().host ||
                      snap().browsing ||
                      !snap().browseSupported ||
                      snap().addressError != null
                    }
                    onClick={() => run(() => dialogController.browseShares())}
                  >
                    {snap().browsing
                      ? "Finding shares…"
                      : snap().browseError
                        ? "Retry finding shares"
                        : "Find shares"}
                  </button>
                  <Show when={snap().browseError}>
                    <p class="shell-overlay__hint" role="status">
                      {snap().browseError} You can enter a share manually and
                      connect using system authentication.
                    </p>
                  </Show>
                  <Show when={snap().sharesTruncated}>
                    <p class="shell-overlay__hint">
                      More shares may be available. Enter a share name if it is
                      missing.
                    </p>
                  </Show>
                </div>
              </div>
            </Show>
            <Show when={draft().type === "sftp"}>
              <div class="add-network-location-overlay__fields">
                <label for="network-location-username">Username</label>
                <div>
                  <input
                    ref={usernameInputRef}
                    id="network-location-username"
                    data-testid="network-location-username"
                    class="shell-overlay__filter"
                    value={sftp().username}
                    required
                    aria-required="true"
                    aria-invalid={Boolean(fieldError("username"))}
                    onInput={(event) =>
                      update({ username: event.currentTarget.value })
                    }
                  />
                  <Show when={fieldError("username")}>
                    <p class="shell-overlay__error">{fieldError("username")}</p>
                  </Show>
                </div>
              </div>
              <details
                open={advanced()}
                onToggle={(event) => setAdvanced(event.currentTarget.open)}
              >
                <summary>Advanced</summary>
                <div class="add-network-location-overlay__fields">
                  <label for="network-location-port">Port</label>
                  <div>
                    <input
                      ref={portInputRef}
                      id="network-location-port"
                      data-testid="network-location-port"
                      class="shell-overlay__filter"
                      type="number"
                      min="1"
                      max="65535"
                      value={sftp().port}
                      aria-invalid={Boolean(fieldError("port"))}
                      onInput={(event) =>
                        update({ port: event.currentTarget.valueAsNumber })
                      }
                    />
                    <Show when={fieldError("port")}>
                      <p class="shell-overlay__error">{fieldError("port")}</p>
                    </Show>
                  </div>
                  <label for="network-location-remote-root">
                    Starting folder
                  </label>
                  <input
                    id="network-location-remote-root"
                    data-testid="network-location-remote-root"
                    class="shell-overlay__filter"
                    value={sftp().remote_root}
                    onInput={(event) =>
                      update({ remote_root: event.currentTarget.value })
                    }
                  />
                </div>
              </details>
            </Show>
            <label
              for="network-location-save-location"
              class="add-network-location-overlay__checkbox"
            >
              <input
                id="network-location-save-location"
                data-testid="network-location-save-location"
                type="checkbox"
                checked={snap().saveLocation}
                onChange={(event) => {
                  dialogController.setSaveLocation(event.currentTarget.checked);
                  bump();
                }}
              />
              Save this location
            </label>
            <Show when={snap().saveLocation}>
              <div class="add-network-location-overlay__fields">
                <label for="network-location-nickname">Name</label>
                <input
                  id="network-location-nickname"
                  data-testid="network-location-nickname"
                  class="shell-overlay__filter"
                  value={name()}
                  readonly={
                    initialDraft.type === "smb" &&
                    initialDraft.intent === "edit"
                  }
                  onInput={(event) =>
                    update({ nickname: event.currentTarget.value })
                  }
                />
              </div>
            </Show>
            <label
              for="network-location-auto-reconnect"
              class="add-network-location-overlay__checkbox"
            >
              <input
                id="network-location-auto-reconnect"
                data-testid="network-location-auto-reconnect"
                type="checkbox"
                disabled={!snap().saveLocation}
                checked={snap().saveLocation && draft().auto_reconnect === true}
                onChange={(event) =>
                  update({ auto_reconnect: event.currentTarget.checked })
                }
              />
              Connect at startup
            </label>
          </fieldset>
        </form>
        <Show when={snap().passwordPrompt && !snap().hostKeyPrompt}>
          <form
            class="connections-password"
            data-testid="network-location-password-prompt"
            onSubmit={(event) => {
              event.preventDefault();
              const secret = password();
              setPassword("");
              run(() =>
                dialogController.submitPassword(secret, storePassword()),
              );
            }}
          >
            <p class="shell-overlay__hint">
              Password for {snap().passwordPrompt?.username}@
              {snap().passwordPrompt?.host}
            </p>
            <label for="network-location-password">Password</label>
            <input
              ref={passwordInputRef}
              id="network-location-password"
              data-testid="network-location-password"
              class="shell-overlay__filter"
              type="password"
              autocomplete="off"
              value={password()}
              disabled={busy()}
              onInput={(event) => setPassword(event.currentTarget.value)}
            />
            <label
              for="network-location-store-password"
              class="add-network-location-overlay__checkbox"
            >
              <input
                id="network-location-store-password"
                data-testid="network-location-store-password"
                type="checkbox"
                checked={storePassword()}
                disabled={busy()}
                onChange={(event) =>
                  setStorePassword(event.currentTarget.checked)
                }
              />
              Save password in keychain
            </label>
            <div class="shell-overlay__actions">
              <button
                type="button"
                class="shell-overlay__btn"
                disabled={busy()}
                onClick={abortAuth}
              >
                Back
              </button>
              <button
                type="submit"
                class="shell-overlay__btn shell-overlay__btn--primary"
                data-testid="network-location-password-submit"
                disabled={busy() || !password()}
              >
                Connect and open
              </button>
            </div>
          </form>
        </Show>
        <Show when={snap().hostKeyPrompt}>
          <div
            class="connections-prompt"
            role="alert"
            data-testid="network-location-host-key"
          >
            <Show
              when={snap().hostKeyPrompt?.kind === "untrusted"}
              fallback={
                <p class="shell-overlay__error">
                  Host key changed for {snap().hostKeyPrompt?.host}. Connection
                  refused. Verify the server before trying again.
                </p>
              }
            >
              <p class="shell-overlay__hint">
                This is the first connection to {snap().hostKeyPrompt?.host}:
                {snap().hostKeyPrompt?.port}. Accept this server's key and
                retry?
              </p>
              <button
                type="button"
                class="shell-overlay__btn shell-overlay__btn--primary"
                data-testid="network-location-host-key-accept"
                disabled={busy()}
                onClick={() => run(() => dialogController.acceptHostKey())}
              >
                Accept and retry
              </button>
            </Show>
            <button
              ref={trustButtonRef}
              type="button"
              class="shell-overlay__btn"
              disabled={busy()}
              onClick={abortAuth}
            >
              Back
            </button>
          </div>
        </Show>
        <Show when={draft().type === "smb"}>
          <details
            onToggle={(event) => {
              if (event.currentTarget.open && !snap().plan)
                run(() => dialogController.previewSmb());
            }}
          >
            <summary>Connection details</summary>
            <Show when={snap().plan}>
              {(plan) => (
                <dl
                  class="add-network-location-overlay__plan"
                  data-testid="network-location-smb-plan"
                >
                  <div>
                    <dt>System</dt>
                    <dd>{plan().os}</dd>
                  </div>
                  <div>
                    <dt>Address</dt>
                    <dd
                      class="add-network-location-overlay__plan-value"
                      data-testid="network-location-smb-url"
                    >
                      {plan().url}
                    </dd>
                  </div>
                  <div>
                    <dt>Command</dt>
                    <dd
                      class="add-network-location-overlay__plan-value"
                      data-testid="network-location-smb-command"
                    >
                      {plan().command}
                    </dd>
                  </div>
                </dl>
              )}
            </Show>
            <button
              type="button"
              class="shell-overlay__btn"
              data-testid="network-location-smb-copy"
              disabled={snap().plan == null || busy()}
              onClick={() => run(() => dialogController.copySmbCommand())}
            >
              Copy command
            </button>
          </details>
        </Show>
        <Show when={snap().error}>
          <p class="shell-overlay__error" role="alert">
            {snap().error}
          </p>
        </Show>
        <p
          class="add-network-location-overlay__announcement"
          aria-live="polite"
        >
          {snap().announcement}
        </p>
      </div>
      <div class="shell-overlay__actions add-network-location-overlay__actions">
        <button
          type="button"
          class="shell-overlay__btn"
          data-testid="network-location-close"
          onClick={() => closeShellDialog(dialogRef)}
        >
          Cancel
        </button>
        <button
          type="button"
          class="shell-overlay__btn"
          data-testid="network-location-save-only"
          disabled={locked() || !snap().saveLocation}
          onClick={() => run(() => dialogController.saveOnly())}
        >
          Save only
        </button>
        <button
          type="button"
          class="shell-overlay__btn shell-overlay__btn--primary"
          data-testid="network-location-connect"
          disabled={locked()}
          onClick={() => run(() => dialogController.connectOpen())}
        >
          {busy() ? "Connecting…" : "Connect and open"}
        </button>
      </div>
    </dialog>
  );
}
