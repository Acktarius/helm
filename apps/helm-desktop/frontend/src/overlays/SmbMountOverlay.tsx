import {
  createMemo,
  createSignal,
  onCleanup,
  onMount,
  Show,
  type Accessor,
} from "solid-js";

import { query } from "../api";
import { execute } from "../coreCommandGateway";
import { closeShellDialog } from "./dialog";
import {
  copySmbMountCommand,
  createSmbMountActionGate,
  createSmbMountAssistanceController,
  openSmbMountAssistance,
  type ClipboardWrite,
  type SmbMountAction,
  type SmbMountActionSnapshot,
  type SmbMountAssistanceController,
  type SmbMountAssistanceSnapshot,
  type SmbMountExecute,
} from "./smbMount";

export interface SmbMountOverlayProps {
  host: string;
  onClose: () => void;
  controller?: SmbMountAssistanceController;
  writeClipboard?: ClipboardWrite;
  executeCommand?: SmbMountExecute;
}

export function SmbMountOverlay(props: SmbMountOverlayProps) {
  const controller =
    props.controller ?? createSmbMountAssistanceController(props.host, query);
  const actionGate = createSmbMountActionGate();
  const [tick, setTick] = createSignal(0);
  const [actionTick, setActionTick] = createSignal(0);
  let dialogRef: HTMLDialogElement | undefined;
  let shareInputRef: HTMLInputElement | undefined;

  const snap: Accessor<SmbMountAssistanceSnapshot> = createMemo(() => {
    tick();
    return controller.snapshot();
  });
  const actionSnap: Accessor<SmbMountActionSnapshot> = createMemo(() => {
    actionTick();
    return actionGate.snapshot();
  });
  const plan = () => snap().plan;

  onMount(() => {
    dialogRef?.showModal();
    queueMicrotask(() => shareInputRef?.focus());
  });

  onCleanup(() => {
    controller.dispose();
    actionGate.dispose();
  });

  function requestClose() {
    closeShellDialog(dialogRef);
  }

  function runAction(
    action: SmbMountAction,
    operation: () => Promise<void>,
    success: string,
  ) {
    const pending = actionGate.run(action, operation, success);
    setActionTick((value) => value + 1);
    void pending.finally(() => {
      setTick((value) => value + 1);
      setActionTick((value) => value + 1);
    });
  }

  function preview() {
    runAction("preview", () => controller.preview(), "");
  }

  function copyCommand() {
    const current = plan();
    if (current == null) return;
    runAction(
      "copy",
      () => copySmbMountCommand(current.command, props.writeClipboard),
      "Command copied.",
    );
  }

  function openSystemFileManager() {
    const current = plan();
    if (current == null) return;
    runAction(
      "open",
      () => openSmbMountAssistance(
        snap().host,
        snap().share,
        props.executeCommand ?? execute,
      ),
      "System file manager opened.",
    );
  }

  const busyAction = () => actionSnap().busyAction;
  const error = () => actionSnap().error ?? snap().error;
  const announcement = () => actionSnap().announcement;
  const busy = () => busyAction() != null;

  return (
    <dialog
      ref={dialogRef}
      class="shell-overlay smb-mount-overlay"
      data-testid="smb-mount-overlay"
      aria-label="SMB assistance"
      onClose={props.onClose}
      onKeyDown={(event) => event.stopPropagation()}
    >
      <header class="shell-overlay__header">
        <h2 class="shell-overlay__title">Open SMB share</h2>
        <p class="shell-overlay__hint">
          Enter the share name, then preview the system handoff before copying or opening it.
        </p>
      </header>

      <div class="shell-overlay__body smb-mount-overlay__body">
        <form
          class="smb-mount-overlay__form"
          onSubmit={(event) => {
            event.preventDefault();
            preview();
          }}
        >
          <label for="smb-mount-host">Host</label>
          <input
            id="smb-mount-host"
            data-testid="smb-mount-host"
            class="shell-overlay__filter"
            value={snap().host}
            readOnly
          />
          <label for="smb-mount-share">Share</label>
          <input
            ref={shareInputRef}
            id="smb-mount-share"
            data-testid="smb-mount-share"
            class="shell-overlay__filter"
            value={snap().share}
            required
            aria-required="true"
            disabled={busy()}
            onInput={(event) => {
              controller.setShare(event.currentTarget.value);
              actionGate.setShare(event.currentTarget.value);
              setTick((value) => value + 1);
              setActionTick((value) => value + 1);
            }}
          />
          <button
            type="submit"
            data-testid="smb-mount-preview"
            class="shell-overlay__btn"
            disabled={busy() || snap().share.trim() === ""}
          >
            {busyAction() === "preview" ? "Preparing…" : "Preview"}
          </button>
        </form>

        <Show when={plan()}>
          {(current) => (
            <dl class="smb-mount-overlay__plan" data-testid="smb-mount-plan">
              <div>
                <dt>System</dt>
                <dd class="smb-mount-overlay__value">{current().os}</dd>
              </div>
              <div>
                <dt>URL</dt>
                <dd class="smb-mount-overlay__value" data-testid="smb-mount-url">{current().url}</dd>
              </div>
              <div>
                <dt>Command</dt>
                <dd class="smb-mount-overlay__value" data-testid="smb-mount-command">{current().command}</dd>
              </div>
            </dl>
          )}
        </Show>

        <Show when={busyAction() === "preview"}>
          <p class="shell-overlay__loading" role="status">Preparing assistance…</p>
        </Show>
        <Show when={error()}>
          {(message) => <p class="shell-overlay__error" role="alert">{message()}</p>}
        </Show>
        <p class="smb-mount-overlay__announcement" aria-live="polite">
          {announcement()}
        </p>
      </div>

      <div class="shell-overlay__actions">
        <button
          type="button"
          class="shell-overlay__btn"
          data-testid="smb-mount-close"
          onClick={requestClose}
        >
          Close
        </button>
        <button
          type="button"
          data-testid="smb-mount-copy"
          class="shell-overlay__btn"
          disabled={plan() == null || busy()}
          onClick={copyCommand}
        >
          {busyAction() === "copy" ? "Copying…" : "Copy command"}
        </button>
        <button
          type="button"
          data-testid="smb-mount-open"
          class="shell-overlay__btn shell-overlay__btn--primary"
          disabled={plan() == null || busy()}
          onClick={openSystemFileManager}
        >
          {busyAction() === "open" ? "Opening…" : "Open in system file manager"}
        </button>
      </div>
    </dialog>
  );
}
