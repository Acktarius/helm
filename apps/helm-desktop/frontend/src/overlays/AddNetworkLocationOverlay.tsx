import { createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { query } from "../api";
import { dispatch, execute } from "../coreCommandGateway";
import {
  createAddNetworkLocationDialogController,
  defaultSftpNetworkLocationDraft,
  deriveSftpNickname,
  type AddNetworkLocationDialogController,
  type NetworkLocationDraft,
  type NetworkLocationType,
  type SftpNetworkLocationDraft,
  type SmbNetworkLocationDraft,
} from "./addNetworkLocation";
import {
  createConnectionsController,
  type ConnectionsController,
  type SftpAuthMethod,
} from "./connections";
import {
  createConnectionAttemptController,
  type ConnectionAttemptController,
} from "./connectionAttempt";
import { MountChoiceOverlay } from "./MountChoiceOverlay";
import { closeShellDialog } from "./dialog";
import { trapTabFocus } from "./focusTrap";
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
  onMutation?: (
    commandId: "connections.save" | "connections.create" | "connections.update",
  ) => void;
  onOpened?: () => void;
  /** A shared Save-only receipt; null means saved but stable address unavailable. */
  onSaved?: (id: string | null) => void;
  /** A favorite owns navigation after the shared sign-in/trust flow connects. */
  deferOpen?: boolean;
  initialAttempt?: number;
  initialDraft?: NetworkLocationDraft;
  controller?: ConnectionsController;
  /** Observable attempt coordinator; one is created when absent. */
  attempts?: ConnectionAttemptController;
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
  const attemptsController =
    props.attempts ?? createConnectionAttemptController({ dispatch, query, initialAttempt: props.initialAttempt });
  const initialDraft = props.initialDraft ?? defaultSftpNetworkLocationDraft();
  const dialogController =
    props.dialogController ??
    createAddNetworkLocationDialogController(initialDraft, {
      attempts: attemptsController,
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
      onSaved: props.onSaved,
      deferOpen: props.deferOpen,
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
  /** What the sign-in step asks for: a key connect asks for its passphrase. */
  const secretNoun = () =>
    snap().passwordPrompt?.key_file ? "passphrase" : "password";
  let dialogRef: HTMLDialogElement | undefined;
  let addressInputRef: HTMLInputElement | undefined;
  let shareInputRef: HTMLInputElement | undefined;
  let usernameInputRef: HTMLInputElement | undefined;
  let portInputRef: HTMLInputElement | undefined;
  let passwordInputRef: HTMLInputElement | undefined;
  // Primary action of the active trust step: Trust and connect (untrusted) or
  // Close (mismatch). Focus belongs to whichever decision owns the step.
  let trustButtonRef: HTMLButtonElement | undefined;
  // The editor's primary action, i.e. the invoker a trust/sign-in step returns to.
  let connectButtonRef: HTMLButtonElement | undefined;
  let closeButtonRef: HTMLButtonElement | undefined;
  /**
   * Save only has saved. "Cancel" would then read as undoing the save, so the
   * button says Close and takes focus (review 2026-11-19, NW7).
   */
  const savedOnly = () => snap().announcement.startsWith("Saved");
  const bump = () => setTick((value) => value + 1);
  const snap = () => {
    tick();
    return dialogController.snapshot();
  };
  const step = () => snap().step;
  const surface = () => snap().attempt?.surfaces ?? null;
  const draft = () => snap().draft;
  const sftp = () => draft() as SftpNetworkLocationDraft;
  const smb = () => draft() as SmbNetworkLocationDraft;
  const busy = () => snap().saving || snap().busyAction != null;
  const authenticating = () =>
    snap().passwordPrompt != null || snap().hostKeyPrompt != null;
  const locked = () => busy() || authenticating();
  const title = () =>
    step() === "host_key"
      ? snap().hostKeyPrompt?.kind === "mismatch"
        ? "Server identity changed"
        : "Verify this server"
      : step() === "password"
        ? "Sign in"
        : step() === "connecting"
          ? "Connecting"
          : "Connect to server";
  const name = () =>
    draft().nickname?.trim() ||
    (draft().type === "smb"
      ? `${draft().host}/${smb().share}`
      : deriveSftpNickname(sftp()).nickname);
  const invalid = () => snap().validation;
  const fieldError = (field: string) => {
    const reported = invalid();
    if (reported?.field !== field) return null;
    // The port input always holds a value, so an out-of-range one is marked at once.
    return snap().error != null || field === "port" ? reported.message : null;
  };

  onMount(() => {
    dialogRef?.showModal();
    // The attempt registry publishes `ConnectionAttemptsChanged`; until the
    // shell routes that into this mounted editor, the connecting step re-reads
    // the typed stage and terminal halves on a short poll. The query is
    // authoritative either way.
    const poll = setInterval(() => {
      if (step() !== "connecting") return;
      void dialogController.observeAttempt().then(() => {
        bump();
        // A poll-driven trust or sign-in step is a new step: focus belongs to
        // its primary decision, exactly as the dispatch-driven path does.
        queueMicrotask(() => {
          if (snap().hostKeyPrompt) trustButtonRef?.focus();
          else if (snap().passwordPrompt) passwordInputRef?.focus();
        });
      }, bump);
    }, 200);
    onCleanup(() => clearInterval(poll));
    run(async () => {
      await dialogController.loadSaved();
      await dialogController.refreshShares();
      if (props.initialAttempt !== undefined) await dialogController.observeAttempt();
    });
    queueMicrotask(() => {
      if (
        initialDraft.type === "smb" &&
        (initialDraft.focusField === "share" ||
          (initialDraft.host !== "" && initialDraft.share === ""))
      ) {
        shareInputRef?.focus();
      } else if (
        initialDraft.type !== "smb" &&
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
    if (draft().type !== "smb") dialogController.setSftp(partial);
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
          if (invalid()?.field === "port") portInputRef?.focus();
          else if (invalid()?.field === "share") shareInputRef?.focus();
          else if (invalid()?.field === "username") usernameInputRef?.focus();
          else addressInputRef?.focus();
        }
      });
    });
  }
  function saveOnly() {
    const pending = dialogController.saveOnly();
    bump();
    void pending.finally(() => {
      bump();
      queueMicrotask(() => { if (savedOnly()) closeButtonRef?.focus(); });
    });
  }
  function abortAuth() {
    setPassword("");
    dialogController.abortAuth();
    bump();
    // Escape closes the innermost step and hands focus back to its invoker.
    connectButtonRef?.focus();
  }

  return (
    <>
    <dialog
      ref={dialogRef}
      class="shell-overlay add-network-location-overlay"
      data-testid="add-network-location-overlay"
      aria-labelledby="add-network-location-title"
      onClose={props.onClose}
      onKeyDown={(event) => {
        // The one modal has one focus model: Tab stays inside the active step
        // and hands back to the invoker when the step closes.
        event.stopPropagation();
        trapTabFocus(dialogRef, event);
      }}
      onCancel={(event) => {
        // Escape closes the innermost step. Only the editor step may let the
        // native dialog dismiss; a trust, sign-in or mount-choice step returns
        // to the editor inside the same dialog.
        if (step() === "editor") return;
        event.preventDefault();
        if (step() === "mount_choice") {
          dialogController.dismissMountChoice();
          bump();
          connectButtonRef?.focus();
          return;
        }
        abortAuth();
      }}
    >
      <header class="shell-overlay__header">
        <h2 id="add-network-location-title" class="shell-overlay__title">
          {title()}
        </h2>
        {/* The dialog always opens into the pane it was invoked from, so this
            is a statement, not a field that looks editable (UX-30, NW16). */}
        <Show when={snap().pane}>
          {(pane) => (
            <p class="shell-overlay__hint" data-testid="network-location-pane">
              Opens in the {pane()} pane.
            </p>
          )}
        </Show>
      </header>
      <div class="shell-overlay__body add-network-location-overlay__body">
        <Show when={step() === "editor"}>
        <form
          id="network-location-form"
          onKeyDown={(event) => {
            // Enter in a field connects when the form is complete, like the
            // primary button (review 2026-11-19, NW8).
            if (event.key !== "Enter" || !(event.target instanceof HTMLInputElement)) return;
            if (event.target.type === "checkbox") return;
            event.preventDefault();
            if (!locked() && snap().validation == null) run(() => dialogController.connectOpen());
          }}
          onSubmit={(event) => {
            event.preventDefault();
            if (!locked()) run(() => dialogController.connectOpen());
          }}
        >
          <fieldset
            disabled={locked()}
            class="add-network-location-overlay__fieldset"
          >
            {/* Hint and error sit in the input column, under the field. */}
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
              <p
                id="network-location-examples"
                class="shell-overlay__hint add-network-location-overlay__input-note"
              >
                smb://atheneum · {String.raw`\\server\share`} · sftp://user@host
              </p>
              <Show when={fieldError("host")}>
                <p
                  id="network-location-host-error"
                  class="shell-overlay__error add-network-location-overlay__input-note"
                >
                  {fieldError("host")}
                </p>
              </Show>
            </div>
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
                <option value="ftps">FTPS</option>
                <option value="ftp">FTP (unencrypted)</option>
                <option value="webdav">WebDAV</option>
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
            <Show when={draft().type !== "smb"}>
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
                    aria-describedby="network-location-username-error"
                    onInput={(event) =>
                      update({ username: event.currentTarget.value })
                    }
                  />
                  <Show when={fieldError("username")}>
                    <p
                      id="network-location-username-error"
                      class="shell-overlay__error"
                    >
                      {fieldError("username")}
                    </p>
                  </Show>
                </div>
              </div>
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
                    aria-describedby="network-location-port-error"
                    onInput={(event) =>
                      update({ port: event.currentTarget.valueAsNumber })
                    }
                  />
                  <Show when={fieldError("port")}>
                    <p
                      id="network-location-port-error"
                      class="shell-overlay__error"
                    >
                      {fieldError("port")}
                    </p>
                  </Show>
                </div>
              </div>
              <Show when={sftp().unencrypted || draft().type === "ftp"}>
                <p role="alert" class="shell-overlay__error">Unencrypted connection. Anyone on the network could read your credentials and files.</p>
              </Show>
              <Show when={draft().type === "ftps"}>
                <label>TLS mode
                  <select value={sftp().tls_mode ?? "explicit"} onChange={(e) => {
                    const implicit = e.currentTarget.value === "implicit";
                    update({ tls_mode: implicit ? "implicit" : "explicit", port: implicit ? 990 : 21 });
                  }}>
                    <option value="explicit">Explicit TLS</option>
                    <option value="implicit">Implicit TLS</option>
                  </select>
                </label>
              </Show>
              <Show when={draft().type === "webdav"}>
                <label><input type="checkbox" checked={sftp().unencrypted ?? false}
                  onChange={(e) => update({ unencrypted: e.currentTarget.checked, port: e.currentTarget.checked ? 80 : 443 })} /> Use unencrypted HTTP</label>
                <label><input type="checkbox" checked={sftp().bearer ?? false}
                  onChange={(e) => update({ bearer: e.currentTarget.checked })} /> Use a bearer token in the password field</label>
              </Show>
              <Show when={draft().type === "sftp"}>
              <div class="add-network-location-overlay__fields">
                <label for="network-location-auth">Sign in with</label>
                <select
                  id="network-location-auth"
                  data-testid="network-location-auth"
                  class="shell-overlay__filter add-network-location-overlay__select"
                  value={sftp().auth ?? "password"}
                  onChange={(event) =>
                    update({
                      auth: event.currentTarget.value as SftpAuthMethod,
                    })
                  }
                >
                  <option value="password">Password</option>
                  <option value="key">Key file</option>
                  <option value="agent">SSH agent</option>
                </select>
              </div>
              </Show>
              <Show when={draft().type === "sftp" && sftp().auth === "key"}>
                <div class="add-network-location-overlay__fields">
                  <label for="network-location-key-file">Key file</label>
                  <div>
                    <input
                      id="network-location-key-file"
                      data-testid="network-location-key-file"
                      class="shell-overlay__filter"
                      placeholder="Path of the private key"
                      value={sftp().key_file ?? ""}
                      required
                      aria-required="true"
                      aria-invalid={Boolean(fieldError("key_file"))}
                      aria-describedby="network-location-key-file-error"
                      onInput={(event) =>
                        update({ key_file: event.currentTarget.value })
                      }
                    />
                    <Show when={fieldError("key_file")}>
                      <p
                        id="network-location-key-file-error"
                        class="shell-overlay__error"
                      >
                        {fieldError("key_file")}
                      </p>
                    </Show>
                  </div>
                </div>
              </Show>
              <div class="add-network-location-overlay__fields">
                <label for="network-location-remote-root">Starting folder</label>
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
        </Show>
        <Show when={step() === "connecting"}>
          <div
            class="connections-prompt add-network-location-overlay__connecting"
            data-testid="network-location-connecting"
          >
            <Show when={snap().attempt?.stage}>
              {(stage) => (
                <p
                  class="shell-overlay__hint"
                  role="status"
                  aria-live="polite"
                  data-testid="network-location-stage"
                >
                  {stage().label}
                </p>
              )}
            </Show>
            <Show when={snap().attempt?.canStopWaiting}>
              <p class="shell-overlay__hint">
                The system sign-in or mount window may stay open; Helm will stop
                waiting on it and will not open a late mount in this pane.
              </p>
              <button
                type="button"
                class="shell-overlay__btn"
                data-testid="network-location-stop-waiting"
                onClick={() => run(() => dialogController.stopWaiting())}
              >
                Stop waiting
              </button>
            </Show>
            <Show when={surface()?.connectionFailure}>
              {(failure) => (
                <p
                  class="shell-overlay__error"
                  role="alert"
                  data-testid="network-location-connect-failure"
                >
                  {failure().reason}
                </p>
              )}
            </Show>
            {/* A failed, settled attempt always offers the way back (NW1). */}
            <Show when={surface()?.connectionFailure && !snap().attempt?.pending}>
              <div class="shell-overlay__actions">
                <button
                  type="button"
                  class="shell-overlay__btn shell-overlay__btn--primary"
                  data-testid="network-location-connect-failure-back"
                  onClick={abortAuth}
                >
                  Back
                </button>
              </div>
            </Show>
            <Show when={surface()?.folderDenied}>
              {(denied) => (
                <>
                  <p
                    class="shell-overlay__error"
                    role="alert"
                    data-testid="network-location-folder-denied"
                  >
                    The server is reachable, but {denied().root} is not
                    available: {denied().reason}.
                  </p>
                  <div class="shell-overlay__actions">
                    <button
                      type="button"
                      class="shell-overlay__btn shell-overlay__btn--primary"
                      data-testid="network-location-retry-listing"
                      disabled={busy() || snap().attempt?.pending}
                      onClick={() =>
                        run(() => dialogController.retryAttemptListing())
                      }
                    >
                      Retry listing
                    </button>
                    <button
                      type="button"
                      class="shell-overlay__btn"
                      data-testid="network-location-choose-folder"
                      onClick={() => {
                        dialogController.chooseFolder();
                        bump();
                      }}
                    >
                      Choose folder
                    </button>
                  </div>
                </>
              )}
            </Show>
            <Show
              when={
                surface()?.connectedButNotSaved ? surface()?.saveFailure : null
              }
            >
              {(failure) => (
                <>
                  <p
                    class="shell-overlay__error"
                    role="alert"
                    data-testid="network-location-save-failed"
                  >
                    Connected but not saved: {failure().reason}. The mount stays
                    connected.
                  </p>
                  <div class="shell-overlay__actions">
                    <button
                      type="button"
                      class="shell-overlay__btn shell-overlay__btn--primary"
                      data-testid="network-location-retry-save"
                      onClick={() => run(() => dialogController.retryAttemptSave())}
                    >
                      Retry save
                    </button>
                    <button
                      type="button"
                      class="shell-overlay__btn"
                      data-testid="network-location-continue-without-saving"
                      onClick={() => {
                        dialogController.continueWithoutSaving();
                        bump();
                      }}
                    >
                      Continue without saving
                    </button>
                  </div>
                </>
              )}
            </Show>
            <Show when={surface()?.keychainFailure}>
              {(failure) => (
                <>
                  <p
                    class="shell-overlay__hint"
                    role="status"
                    data-testid="network-location-keychain-failed"
                  >
                    The connection works, but the password was not saved:{" "}
                    {failure().reason}
                  </p>
                  <div class="shell-overlay__actions">
                    <button
                      type="button"
                      class="shell-overlay__btn"
                      data-testid="network-location-retry-keychain"
                      onClick={() =>
                        run(() => dialogController.retryAttemptKeychain(true))
                      }
                    >
                      Try saving the password again
                    </button>
                    <button
                      type="button"
                      class="shell-overlay__btn"
                      data-testid="network-location-continue-without-storing"
                      onClick={() => dialogController.continueWithoutStoring()}
                    >
                      Continue without saving
                    </button>
                  </div>
                </>
              )}
            </Show>
            <Show when={surface()?.canOpen}>
              <button
                type="button"
                class="shell-overlay__btn shell-overlay__btn--primary"
                data-testid="network-location-open"
                onClick={() => run(() => dialogController.openAttempt())}
              >
                Open
              </button>
            </Show>
          </div>
        </Show>
        <Show when={step() === "password" && snap().passwordPrompt}>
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
              <Show
                when={snap().passwordPrompt?.key_file}
                fallback={
                  <>
                    Password for {snap().passwordPrompt?.username}@
                    {snap().passwordPrompt?.host}
                  </>
                }
              >
                Passphrase for key file {snap().passwordPrompt?.key_file}
              </Show>
            </p>
            <Show when={snap().credentialRejected}>
              <p
                class="shell-overlay__error"
                role="alert"
                data-testid="network-location-password-rejected"
              >
                {secretNoun() === "passphrase"
                  ? "That passphrase did not unlock the key, or the server refused the key. Nothing was saved. Try again, or go back to change the sign-in."
                  : "That password was not accepted and was not saved. Try again, or go back to change the address."}
              </p>
            </Show>
            <label for="network-location-password">
              {secretNoun() === "passphrase" ? "Passphrase" : "Password"}
            </label>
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
              Save {secretNoun()} in keychain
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
                {props.deferOpen ? "Connect" : "Connect and open"}
              </button>
            </div>
          </form>
        </Show>
        <Show when={step() === "host_key" && snap().hostKeyPrompt}>
          <div
            class="connections-prompt"
            role="group"
            aria-label="Server identity"
            data-testid="network-location-host-key"
          >
            <Show
              when={snap().hostKeyPrompt?.kind === "untrusted"}
              fallback={
                <>
                  <p class="shell-overlay__error" role="alert">
                    Connection refused. This server's key does not match the key
                    Helm recorded earlier for {snap().hostKeyPrompt?.host}:
                    {snap().hostKeyPrompt?.port}, so the server may be
                    impersonated. Verify the change with your administrator before
                    trying again.
                  </p>
                  <dl class="add-network-location-overlay__host-key">
                    <div>
                      <dt>Received key</dt>
                      <dd data-testid="network-location-host-key-algorithm">
                        {snap().hostKeyPrompt?.algorithm}
                      </dd>
                    </div>
                    <div>
                      <dt>Received fingerprint</dt>
                      <dd data-testid="network-location-host-key-fingerprint">
                        {snap().hostKeyPrompt?.fingerprint}
                      </dd>
                    </div>
                  </dl>
                  <div class="shell-overlay__actions">
                    <button
                      ref={trustButtonRef}
                      type="button"
                      class="shell-overlay__btn shell-overlay__btn--primary"
                      data-testid="network-location-host-key-close"
                      onClick={abortAuth}
                    >
                      Close
                    </button>
                  </div>
                </>
              }
            >
              <p class="shell-overlay__hint">
                First connection to {snap().hostKeyPrompt?.host}:
                {snap().hostKeyPrompt?.port}. Compare this fingerprint with one
                supplied by your server administrator.
              </p>
              <dl class="add-network-location-overlay__host-key">
                <div>
                  <dt>Server key</dt>
                  <dd data-testid="network-location-host-key-algorithm">
                    {snap().hostKeyPrompt?.algorithm}
                  </dd>
                </div>
                <div>
                  <dt>Fingerprint</dt>
                  <dd data-testid="network-location-host-key-fingerprint">
                    {snap().hostKeyPrompt?.fingerprint}
                  </dd>
                </div>
              </dl>
              <div class="shell-overlay__actions">
                <button
                  ref={trustButtonRef}
                  type="button"
                  class="shell-overlay__btn shell-overlay__btn--primary"
                  data-testid="network-location-host-key-accept"
                  disabled={busy()}
                  onClick={() => run(() => dialogController.acceptHostKey())}
                >
                  Trust and connect
                </button>
                <button
                  type="button"
                  class="shell-overlay__btn"
                  disabled={busy()}
                  onClick={abortAuth}
                >
                  Cancel
                </button>
              </div>
            </Show>
            <button
              type="button"
              class="shell-overlay__btn"
              data-testid="network-location-host-key-copy"
              disabled={busy()}
              onClick={() => run(() => dialogController.copyHostKeyFingerprint())}
            >
              {snap().hostKeyPrompt?.kind === "untrusted"
                ? "Copy fingerprint"
                : "Copy details"}
            </button>
          </div>
        </Show>
        <Show when={step() === "mount_choice" && props.deferOpen}>
          <p class="shell-overlay__error" role="alert">Several mounts match this connection. Use Locations to disconnect the extra mount, then retry this favorite.</p>
        </Show>
        <Show when={step() === "mount_choice" && !props.deferOpen && snap().mountChoice}>
          {(candidates) => (
            <MountChoiceOverlay
              inline
              title={name()}
              address={
                draft().type === "smb"
                  ? `smb://${draft().host}/${smb().share}`
                  : `${draft().type}://${sftp().username}@${sftp().host}:${sftp().port}`
              }
              candidates={candidates()}
              pane={props.pane ?? "left"}
              returnFocus={() => connectButtonRef?.focus()}
              onOpened={() => {
                dialogController.dismissMountChoice();
                props.onOpened?.();
                closeShellDialog(dialogRef);
              }}
              onClose={() => {
                dialogController.dismissMountChoice();
                bump();
              }}
            />
          )}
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
        <Show when={step() === "editor"}>
          <button
            type="button"
            class="shell-overlay__btn"
            ref={closeButtonRef}
            data-testid="network-location-close"
            onClick={() => closeShellDialog(dialogRef)}
          >
            {savedOnly() ? "Close" : "Cancel"}
          </button>
          <button
            type="button"
            class="shell-overlay__btn"
            data-testid="network-location-save-only"
            disabled={locked() || !snap().saveLocation}
            onClick={() => saveOnly()}
          >
            Save only
          </button>
          <button
            ref={connectButtonRef}
            type="button"
            class="shell-overlay__btn shell-overlay__btn--primary"
            data-testid="network-location-connect"
            disabled={locked() || snap().validation != null}
            onClick={() => run(() => dialogController.connectOpen())}
          >
            {busy() ? "Connecting…" : props.deferOpen ? "Connect" : "Connect and open"}
          </button>
        </Show>
      </div>
    </dialog>
    </>
  );
}
