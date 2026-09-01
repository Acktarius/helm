import {
  createSignal,
  onCleanup,
  onMount,
  Show,
} from "solid-js";

import { query } from "../api";
import { dispatch, execute } from "../coreCommandGateway";
import {
  createAddNetworkLocationDialogController,
  defaultSftpNetworkLocationDraft,
  validateNetworkLocationDraft,
  type AddNetworkLocationDialogController,
  type NetworkLocationDraft,
  type NetworkLocationField,
  type NetworkLocationType,
  type SftpNetworkLocationDraft,
  type SmbNetworkLocationDraft,
} from "./addNetworkLocation";
import {
  createConnectionsController,
  type ConnectionsController,
} from "./connections";
import { closeShellDialog } from "./dialog";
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
      onMutation: props.onMutation,
      onOpened: () => closeShellDialog(dialogRef),
      pane: props.pane,
      writeClipboard: props.writeClipboard,
    });
  const [tick, setTick] = createSignal(0);

  let dialogRef: HTMLDialogElement | undefined;
  let addressInputRef: HTMLInputElement | undefined;
  let nicknameInputRef: HTMLInputElement | undefined;
  let sftpHostInputRef: HTMLInputElement | undefined;
  let portInputRef: HTMLInputElement | undefined;
  let usernameInputRef: HTMLInputElement | undefined;
  let smbHostInputRef: HTMLInputElement | undefined;
  let shareInputRef: HTMLInputElement | undefined;

  const snap = () => {
    tick();
    return dialogController.snapshot();
  };
  const draft = () => snap().draft;
  const plan = () => snap().plan;
  const busyAction = () => snap().busyAction;
  const busy = () => snap().saving || busyAction() != null;
  const visibleError = () => snap().error;

  onMount(() => {
    dialogRef?.showModal();
    queueMicrotask(() => {
      if (props.initialDraft != null) {
        focusFirstMissingRequiredField();
      } else {
        addressInputRef?.focus();
      }
    });
  });

  onCleanup(() => {
    connectionsController.setOpen(false);
    dialogController.dispose();
  });

  function requestClose() {
    closeShellDialog(dialogRef);
  }

  function bump() {
    setTick((value) => value + 1);
  }

  function focusField(field: NetworkLocationField) {
    if (field === "nickname") nicknameInputRef?.focus();
    else if (field === "port") portInputRef?.focus();
    else if (field === "username") usernameInputRef?.focus();
    else if (field === "share") shareInputRef?.focus();
    else if (draft().type === "sftp") sftpHostInputRef?.focus();
    else smbHostInputRef?.focus();
  }

  function focusFirstMissingRequiredField() {
    const invalid = validateNetworkLocationDraft(draft());
    if (invalid != null) focusField(invalid.field);
    else addressInputRef?.focus();
  }

  function changeType(type: NetworkLocationType) {
    dialogController.switchType(type);
    bump();
  }

  function fillFields() {
    dialogController.fillFields();
    bump();
  }

  function updateSftp(
    partial: Partial<Omit<SftpNetworkLocationDraft, "type">>,
  ) {
    dialogController.setSftp(partial);
    bump();
  }

  function updateSmb(
    partial: Partial<Omit<SmbNetworkLocationDraft, "type">>,
  ) {
    dialogController.setSmb(partial);
    bump();
  }

  function run(
    operation: () => Promise<void>,
    closeAfterSuccess = false,
  ) {
    const pending = operation();
    bump();
    void pending.finally(() => {
      bump();
      if (snap().error == null && closeAfterSuccess) requestClose();
      const invalid = validateNetworkLocationDraft(draft());
      if (snap().error != null && invalid != null) {
        queueMicrotask(() => focusField(invalid.field));
      }
    });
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
          Add network location
        </h2>
        <p class="shell-overlay__hint">
          Fill the visible fields directly, or paste a supported address first.
        </p>
      </header>

      <div class="shell-overlay__body add-network-location-overlay__body">
        <form
          class="add-network-location-overlay__address"
          onSubmit={(event) => {
            event.preventDefault();
            fillFields();
          }}
        >
          <label for="network-location-address">Address (optional)</label>
          <input
            ref={addressInputRef}
            id="network-location-address"
            data-testid="network-location-address"
            class="shell-overlay__filter"
            value={snap().address}
            disabled={busy()}
            onInput={(event) => {
              dialogController.setAddress(event.currentTarget.value);
              bump();
            }}
          />
          <button
            type="submit"
            class="shell-overlay__btn"
            data-testid="network-location-fill-fields"
            disabled={busy()}
          >
            Fill fields
          </button>
        </form>

        <div class="add-network-location-overlay__type-field">
          <label for="network-location-type">Type</label>
          <select
            id="network-location-type"
            data-testid="network-location-type"
            class="shell-overlay__filter add-network-location-overlay__select"
            value={draft().type}
            disabled={busy()}
            onChange={(event) =>
              changeType(event.currentTarget.value as NetworkLocationType)
            }
          >
            <option value="sftp">SFTP</option>
            <option value="smb">SMB</option>
          </select>
        </div>

        <Show
          when={draft().type === "sftp"}
          fallback={
            <form
              id="network-location-smb-form"
              class="add-network-location-overlay__fields"
              onSubmit={(event) => {
                event.preventDefault();
                run(() => dialogController.openSmb());
              }}
            >
              <label for="network-location-smb-nickname">Nickname</label>
              <input
                ref={nicknameInputRef}
                id="network-location-smb-nickname"
                data-testid="network-location-smb-nickname"
                class="shell-overlay__filter"
                value={(draft() as SmbNetworkLocationDraft).nickname ?? ""}
                disabled={busy()}
                onInput={(event) =>
                  updateSmb({ nickname: event.currentTarget.value })
                }
              />
              <label for="network-location-smb-host">Host</label>
              <input
                ref={smbHostInputRef}
                id="network-location-smb-host"
                data-testid="network-location-host"
                class="shell-overlay__filter"
                value={(draft() as SmbNetworkLocationDraft).host}
                required
                aria-required="true"
                disabled={busy()}
                onInput={(event) => updateSmb({ host: event.currentTarget.value })}
              />
              <label for="network-location-share">Share</label>
              <input
                ref={shareInputRef}
                id="network-location-share"
                data-testid="network-location-share"
                class="shell-overlay__filter"
                value={(draft() as SmbNetworkLocationDraft).share}
                required
                aria-required="true"
                disabled={busy()}
                onInput={(event) => updateSmb({ share: event.currentTarget.value })}
              />
              <label
                for="network-location-smb-auto-reconnect"
                class="add-network-location-overlay__checkbox"
              >
                <input
                  id="network-location-smb-auto-reconnect"
                  data-testid="network-location-auto-reconnect"
                  type="checkbox"
                  checked={(draft() as SmbNetworkLocationDraft).auto_reconnect === true}
                  disabled={busy()}
                  onChange={(event) =>
                    updateSmb({ auto_reconnect: event.currentTarget.checked })
                  }
                />
                Connect at startup
              </label>
            </form>
          }
        >
          <form
            class="add-network-location-overlay__fields"
            onSubmit={(event) => {
              event.preventDefault();
              run(() => dialogController.saveSftp(), true);
            }}
          >
            <label for="network-location-nickname">Nickname</label>
            <input
              ref={nicknameInputRef}
              id="network-location-nickname"
              data-testid="network-location-nickname"
              class="shell-overlay__filter"
              value={(draft() as SftpNetworkLocationDraft).nickname}
              required
              aria-required="true"
              disabled={busy()}
              onInput={(event) => updateSftp({ nickname: event.currentTarget.value })}
            />
            <label for="network-location-sftp-host">Host</label>
            <input
              ref={sftpHostInputRef}
              id="network-location-sftp-host"
              data-testid="network-location-host"
              class="shell-overlay__filter"
              value={(draft() as SftpNetworkLocationDraft).host}
              required
              aria-required="true"
              disabled={busy()}
              onInput={(event) => updateSftp({ host: event.currentTarget.value })}
            />
            <label for="network-location-port">Port</label>
            <input
              ref={portInputRef}
              id="network-location-port"
              data-testid="network-location-port"
              class="shell-overlay__filter"
              type="number"
              min="1"
              max="65535"
              value={(draft() as SftpNetworkLocationDraft).port}
              required
              aria-required="true"
              disabled={busy()}
              onInput={(event) => updateSftp({ port: event.currentTarget.valueAsNumber })}
            />
            <label for="network-location-username">Username</label>
            <input
              ref={usernameInputRef}
              id="network-location-username"
              data-testid="network-location-username"
              class="shell-overlay__filter"
              value={(draft() as SftpNetworkLocationDraft).username}
              required
              aria-required="true"
              disabled={busy()}
              onInput={(event) => updateSftp({ username: event.currentTarget.value })}
            />
            <label for="network-location-remote-root">Remote root</label>
            <input
              id="network-location-remote-root"
              data-testid="network-location-remote-root"
              class="shell-overlay__filter"
              value={(draft() as SftpNetworkLocationDraft).remote_root}
              disabled={busy()}
              onInput={(event) => updateSftp({ remote_root: event.currentTarget.value })}
            />
            <label
              for="network-location-auto-reconnect"
              class="add-network-location-overlay__checkbox"
            >
              <input
                id="network-location-auto-reconnect"
                data-testid="network-location-auto-reconnect"
                type="checkbox"
                checked={(draft() as SftpNetworkLocationDraft).auto_reconnect}
                disabled={busy()}
                onChange={(event) =>
                  updateSftp({ auto_reconnect: event.currentTarget.checked })
                }
              />
              Auto-reconnect
            </label>
            <button
              type="submit"
              class="shell-overlay__btn shell-overlay__btn--primary"
              data-testid="network-location-sftp-save"
              disabled={busy()}
            >
              Save SFTP connection
            </button>
          </form>
        </Show>

        <Show when={plan()}>
          {(current) => (
            <dl
              class="add-network-location-overlay__plan"
              data-testid="network-location-smb-plan"
            >
              <div>
                <dt>System</dt>
                <dd class="add-network-location-overlay__plan-value">
                  {current().os}
                </dd>
              </div>
              <div>
                <dt>URL</dt>
                <dd
                  class="add-network-location-overlay__plan-value"
                  data-testid="network-location-smb-url"
                >
                  {current().url}
                </dd>
              </div>
              <div>
                <dt>Command</dt>
                <dd
                  class="add-network-location-overlay__plan-value"
                  data-testid="network-location-smb-command"
                >
                  {current().command}
                </dd>
              </div>
            </dl>
          )}
        </Show>

        <Show when={visibleError()}>
          {(message) => (
            <p class="shell-overlay__error" role="alert">
              {message()}
            </p>
          )}
        </Show>
        <p class="add-network-location-overlay__announcement" aria-live="polite">
          {snap().announcement}
        </p>
      </div>

      <div class="shell-overlay__actions add-network-location-overlay__actions">
        <button
          type="button"
          class="shell-overlay__btn"
          data-testid="network-location-close"
          onClick={requestClose}
        >
          Close
        </button>
        <Show when={draft().type === "smb"}>
          <button
            type="button"
            class="shell-overlay__btn"
            data-testid="network-location-smb-copy"
            disabled={plan() == null || busy()}
            onClick={() => run(() => dialogController.copySmbCommand())}
          >
            {busyAction() === "copy" ? "Copying…" : "Copy command"}
          </button>
          <button
            type="submit"
            form="network-location-smb-form"
            class="shell-overlay__btn shell-overlay__btn--primary"
            data-testid="network-location-smb-open"
            disabled={busy()}
          >
            {busyAction() === "open" ? "Opening…" : "Open"}
          </button>
        </Show>
      </div>
    </dialog>
  );
}
