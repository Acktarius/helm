/**
 * Ctrl+M multi-rename dialog — rename mask with token pills, Search/Replace
 * with a regex toggle, counter and case, an Old name | New name | Status
 * preview table with per-status styling, Apply/Undo with honest disabled reasons, and job
 * progress via Query::Jobs (existing jobs surface).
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
import type { UndoInfo } from "../generated/api";
import { closeShellDialog } from "./dialog";
import {
  canUndo,
  createMultiRenameController,
  insertMaskToken,
  MULTI_RENAME_EXTRA_TOKENS,
  MULTI_RENAME_MASK_TOKENS,
  multiRenameJobLabel,
  previewApplyDisabledReason,
  rowStatusClass,
  undoDisabledReason,
  type MultiRenameCase,
  type MultiRenameController,
  type MultiRenameSnapshot,
} from "./multirename";

export interface MultiRenameOverlayProps {
  onClose: () => void;
  /** Workspace-global undo state from the shared queue store. */
  undo: Accessor<UndoInfo | undefined>;
  refreshUndo: () => Promise<UndoInfo>;
  /** Injected controller (tests / parent). When omitted, builds via factory. */
  controller?: MultiRenameController;
  /**
   * When true, mount re-queries the preview core already computed for the
   * Ctrl+M chord (null-args preview) without re-dispatching.
   */
  resumeOnMount?: boolean;
}

export function MultiRenameOverlay(props: MultiRenameOverlayProps) {
  const controller =
    props.controller ??
    createMultiRenameController({
      query,
      dispatch,
      undo: props.undo,
      refreshUndo: props.refreshUndo,
    });

  const [tick, setTick] = createSignal(0);
  const [operations, setOperations] = createSignal(0);
  const [presetName, setPresetName] = createSignal("");
  const [selectedPreset, setSelectedPreset] = createSignal("");
  const [tokenPickerOpen, setTokenPickerOpen] = createSignal(false);
  const [submitting, setSubmitting] = createSignal(false);
  let dialogRef: HTMLDialogElement | undefined;
  let maskInputRef: HTMLInputElement | undefined;
  let metadataTimer: ReturnType<typeof setInterval> | undefined;
  let pollingMetadata = false;
  let closed = false;

  const snap: Accessor<MultiRenameSnapshot> = createMemo(() => {
    tick();
    return controller.snapshot();
  });

  onMount(() => {
    dialogRef?.showModal();
    if (props.resumeOnMount) {
      void run(() => controller.refresh());
    }
    void run(() => controller.refreshPresets());
    metadataTimer = setInterval(async () => {
      if (pollingMetadata || !controller.snapshot().metadataPending) return;
      pollingMetadata = true;
      try {
        await controller.pollMetadata();
        setTick((n) => n + 1);
      } finally {
        pollingMetadata = false;
      }
    }, 100);
    queueMicrotask(() => maskInputRef?.focus());
  });

  onCleanup(() => {
    clearInterval(metadataTimer);
    closed = true;
    controller.setOpen(false);
  });

  async function run(op: () => Promise<void>) {
    setOperations((count) => count + 1);
    try {
      const operation = op();
      setTick((n) => n + 1);
      await operation;
    } finally {
      setTick((n) => n + 1);
      setOperations((count) => count - 1);
    }
  }

  function requestClose() {
    closeShellDialog(dialogRef);
  }

  async function onDialogClose() {
    closed = true;
    clearInterval(metadataTimer);
    try {
      await controller.close();
    } catch (err) {
      console.error("file.multi_rename.cancel failed", err);
    } finally {
      props.onClose();
    }
  }

  function onRuleInput() {
    setSelectedPreset("");
    void run(() => controller.preview());
  }

  function setMask(value: string) {
    controller.setRules({ mask: value });
    setTick((n) => n + 1);
    onRuleInput();
  }

  /** Pill click: put the token at the mask's caret, keep typing there. */
  function insertToken(token: string) {
    const input = maskInputRef;
    const next = insertMaskToken(
      rules().mask,
      token,
      input?.selectionStart ?? null,
      input?.selectionEnd ?? null,
    );
    if (input) input.value = next.value;
    setMask(next.value);
    setTokenPickerOpen(false);
    input?.focus();
    input?.setSelectionRange(next.caret, next.caret);
  }

  function setRegex(value: boolean) {
    controller.setRules({ regex: value });
    setTick((n) => n + 1);
    onRuleInput();
  }

  function setSearch(value: string) {
    controller.setRules({ search: value });
    setTick((n) => n + 1);
    onRuleInput();
  }

  function setReplace(value: string) {
    controller.setRules({ replace: value });
    setTick((n) => n + 1);
    onRuleInput();
  }

  function setCounter(
    field: "counter_start" | "counter_step" | "counter_width",
    raw: string,
  ) {
    const n = Number.parseInt(raw, 10);
    if (!Number.isFinite(n) || n < 0) return;
    controller.setRules({ [field]: n });
    setTick((n) => n + 1);
    onRuleInput();
  }

  function setCase(value: string) {
    const allowed: MultiRenameCase[] = ["none", "upper", "lower", "title"];
    if (!allowed.includes(value as MultiRenameCase)) return;
    controller.setRules({ case: value as MultiRenameCase });
    setTick((n) => n + 1);
    onRuleInput();
  }

  async function onApply() {
    setSubmitting(true);
    try {
      await controller.apply();
      // Keep polling jobs until apply settles so the footer / strip stay honest.
      const deadline = performance.now() + 60_000;
      while (!closed && performance.now() < deadline) {
        await controller.refresh();
        setTick((n) => n + 1);
        if (controller.snapshot().applyJobCompleted) break;
        await new Promise((r) => setTimeout(r, 50));
      }
    } catch (err) {
      console.error("file.multi_rename.apply failed", err);
      setTick((n) => n + 1);
    } finally {
      setSubmitting(false);
      setTick((n) => n + 1);
    }
  }

  async function onUndo() {
    setSubmitting(true);
    try {
      await controller.undo();
      const deadline = performance.now() + 60_000;
      while (!closed && performance.now() < deadline) {
        await controller.refresh();
        setTick((n) => n + 1);
        const current = controller.snapshot();
        if (
          !canUndo(
            controller.undoInfo(),
            current.applyJobId,
            current.applyJobCompleted,
          )
        ) {
          break;
        }
        await new Promise((r) => setTimeout(r, 50));
      }
    } catch (err) {
      console.error("file.undo failed from multi-rename", err);
      setTick((n) => n + 1);
    } finally {
      setSubmitting(false);
      setTick((n) => n + 1);
    }
  }

  function onKeyDown(event: KeyboardEvent) {
    if (event.key === "m" && event.ctrlKey) {
      event.preventDefault();
      event.stopPropagation();
      requestClose();
      return;
    }
    if (event.key === "Escape" && tokenPickerOpen()) {
      event.preventDefault();
      event.stopPropagation();
      setTokenPickerOpen(false);
      maskInputRef?.focus();
    }
  }

  const rules = () => snap().rules;
  const busy = () => operations() > 0 || submitting();
  const applyReason = () => previewApplyDisabledReason(snap());
  const undoReason = () =>
    undoDisabledReason(
      controller.undoInfo(),
      snap().applyJobId,
      snap().applyJobCompleted,
    );
  const applyEnabled = () => applyReason() === null && !busy();
  const undoEnabled = () =>
    canUndo(
      controller.undoInfo(),
      snap().applyJobId,
      snap().applyJobCompleted,
    ) && !busy();
  const jobLabel = () => multiRenameJobLabel(snap().jobs);

  return (
    <dialog
      ref={dialogRef}
      class="shell-overlay multi-rename-overlay"
      data-testid="multi-rename-overlay"
      aria-label="Multi-rename"
      onClose={onDialogClose}
      onKeyDown={onKeyDown}
    >
      <header class="shell-overlay__header">
        <h2 class="shell-overlay__title">Multi-rename</h2>
        <p class="shell-overlay__hint">
          Edit rules for a live before→after preview. Apply runs one job; Undo
          restores after it completes.
        </p>
      </header>

      <div class="shell-overlay__body">
        <div class="multi-rename-actions" role="group" aria-label="Saved presets">
          <label for="multi-rename-presets">Preset</label>
          <select
            id="multi-rename-presets"
            class="shell-overlay__filter"
            data-testid="multi-rename-presets"
            value={selectedPreset()}
            disabled={busy() || Boolean(snap().presetError && snap().presets.length === 0)}
            onChange={(e) => {
              const name = e.currentTarget.value;
              setSelectedPreset(name);
              if (!name) return;
              setPresetName(name);
              void run(() => controller.loadPreset(name));
            }}
          >
            <option value="">Choose a preset</option>
            <For each={snap().presets}>
              {(preset) => <option value={preset.name}>{preset.name}</option>}
            </For>
          </select>
          <button
            class="shell-overlay__btn"
            type="button"
            data-testid="multi-rename-preset-delete"
            disabled={busy() || !selectedPreset()}
            onClick={() => void run(async () => {
              await controller.deletePreset(selectedPreset());
              if (!controller.snapshot().presetError) {
                setSelectedPreset("");
                setPresetName("");
              }
            })}
          >Delete preset</button>
          <input
            class="shell-overlay__filter"
            type="text"
            aria-label="Preset name"
            data-testid="multi-rename-preset-name"
            placeholder="Preset name"
            value={presetName()}
            onInput={(e) => setPresetName(e.currentTarget.value)}
          />
          <button
            class="shell-overlay__btn"
            type="button"
            data-testid="multi-rename-preset-save"
            disabled={busy() || !presetName().trim()}
            onClick={() => void run(() => controller.savePreset(presetName().trim()))}
          >Save preset</button>
        </div>
        <Show when={snap().presetError}>
          <p class="shell-overlay__error" role="alert">{snap().presetError}</p>
        </Show>
        <form
          class="multi-rename-form"
          data-testid="multi-rename-form"
          onSubmit={(e) => {
            e.preventDefault();
            if (applyEnabled()) void onApply();
          }}
        >
          <fieldset class="multi-rename-fields" disabled={submitting()}>
          <label class="shell-overlay__hint" for="multi-rename-mask">
            Rename mask
          </label>
          <input
            id="multi-rename-mask"
            ref={maskInputRef}
            class="shell-overlay__filter"
            type="text"
            placeholder="[N].[E]"
            value={rules().mask}
            data-testid="multi-rename-mask"
            spellcheck={false}
            autocomplete="off"
            onInput={(e) => setMask(e.currentTarget.value)}
          />
          <div class="multi-rename-tokens" role="group" aria-label="Insert into mask">
            <For each={MULTI_RENAME_MASK_TOKENS}>
              {(entry) => (
                <button
                  type="button"
                  class="multi-rename-token"
                  data-testid={`multi-rename-token-${entry.token.slice(1, -1)}`}
                  title={`Insert ${entry.token} (${entry.label.toLowerCase()})`}
                  // Keep the mask's caret: the click must not take focus first.
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => insertToken(entry.token)}
                >
                  <code>{entry.token}</code> {entry.label}
                </button>
              )}
            </For>
            <button
              type="button"
              class="multi-rename-token"
              aria-expanded={tokenPickerOpen()}
              aria-controls="multi-rename-extra-tokens"
              data-testid="multi-rename-more-tokens"
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => setTokenPickerOpen((open) => !open)}
            >More tokens</button>
            <span class="shell-overlay__hint">
              Empty keeps each name; [C] also works in Replace.
            </span>
          </div>
          <div
            id="multi-rename-extra-tokens"
            class="multi-rename-tokens"
            role="group"
            aria-label="More mask tokens"
            hidden={!tokenPickerOpen()}
          >
            <For each={MULTI_RENAME_EXTRA_TOKENS}>
              {(entry) => (
                <button
                  type="button"
                  class="multi-rename-token"
                  data-testid={`multi-rename-token-${entry.token.slice(1, -1)}`}
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => insertToken(entry.token)}
                ><code>{entry.token}</code> {entry.label}</button>
              )}
            </For>
          </div>
          <div class="multi-rename-search">
            <label class="shell-overlay__hint" for="multi-rename-search">
              Search
            </label>
            <input
              id="multi-rename-search"
              class="shell-overlay__filter"
              type="text"
              value={rules().search}
              data-testid="multi-rename-search"
              spellcheck={false}
              autocomplete="off"
              onInput={(e) => setSearch(e.currentTarget.value)}
            />
            <label class="multi-rename-regex">
              <input
                type="checkbox"
                checked={rules().regex}
                data-testid="multi-rename-regex"
                onChange={(e) => setRegex(e.currentTarget.checked)}
              />
              Regex
            </label>
            <label class="shell-overlay__hint" for="multi-rename-replace">
              Replace
            </label>
            <input
              id="multi-rename-replace"
              class="shell-overlay__filter"
              type="text"
              value={rules().replace}
              data-testid="multi-rename-replace"
              spellcheck={false}
              autocomplete="off"
              placeholder={rules().regex ? "$1, ${name}, [C]" : "[C] for the counter"}
              onInput={(e) => setReplace(e.currentTarget.value)}
            />
          </div>
          <div class="multi-rename-counters">
            <label class="shell-overlay__hint" for="multi-rename-counter-start">
              Start
            </label>
            <input
              id="multi-rename-counter-start"
              class="shell-overlay__filter"
              type="number"
              min="0"
              value={rules().counter_start}
              data-testid="multi-rename-counter-start"
              onInput={(e) => setCounter("counter_start", e.currentTarget.value)}
            />
            <label class="shell-overlay__hint" for="multi-rename-counter-step">
              Step
            </label>
            <input
              id="multi-rename-counter-step"
              class="shell-overlay__filter"
              type="number"
              min="0"
              value={rules().counter_step}
              data-testid="multi-rename-counter-step"
              onInput={(e) => setCounter("counter_step", e.currentTarget.value)}
            />
            <label class="shell-overlay__hint" for="multi-rename-counter-width">
              Width
            </label>
            <input
              id="multi-rename-counter-width"
              class="shell-overlay__filter"
              type="number"
              min="0"
              value={rules().counter_width}
              data-testid="multi-rename-counter-width"
              onInput={(e) => setCounter("counter_width", e.currentTarget.value)}
            />
            <label class="shell-overlay__hint" for="multi-rename-case">
              Case
            </label>
            <select
              id="multi-rename-case"
              class="shell-overlay__filter"
              value={rules().case}
              data-testid="multi-rename-case"
              onChange={(e) => setCase(e.currentTarget.value)}
            >
              <option value="none">none</option>
              <option value="upper">upper</option>
              <option value="lower">lower</option>
              <option value="title">title</option>
            </select>
          </div>
          </fieldset>
        </form>

        <div class="multi-rename-actions" role="group" aria-label="Edit proposed names">
          <button
            type="button"
            class="shell-overlay__btn"
            data-testid="multi-rename-edit-names"
            disabled={busy() || snap().metadataPending || snap().rows.length === 0 || snap().editorReady}
            onClick={() => void run(() => controller.editNames())}
          >Edit names…</button>
          <Show when={snap().editorReady}>
            <button
              type="button"
              class="shell-overlay__btn"
              data-testid="multi-rename-reload-names"
              disabled={busy()}
              onClick={() => void run(() => controller.reloadNames())}
            >Reload edited names</button>
            <button
              type="button"
              class="shell-overlay__btn"
              data-testid="multi-rename-clear-names"
              disabled={busy()}
              onClick={() => void run(() => controller.preview())}
            >Clear edited names</button>
            <span class="shell-overlay__hint">
              {snap().explicitNames ? "Showing edited names" : "Save in your editor, then reload here"}
            </span>
          </Show>
        </div>

        <Show when={snap().error}>
          <p
            class="shell-overlay__error"
            data-testid="multi-rename-error"
            role="alert"
          >
            {snap().error}
          </p>
        </Show>

        <Show when={snap().rows.length > 0}>
          <div class="multi-rename-preview">
            <table class="multi-rename-table" data-testid="multi-rename-rows">
              <thead>
                <tr>
                  <th scope="col">Old name</th>
                  <th scope="col">New name</th>
                  <th scope="col">Status</th>
                </tr>
              </thead>
              <tbody>
                <For each={snap().rows}>
                  {(row, index) => (
                    <tr
                      class={rowStatusClass(row.status)}
                      data-testid={`multi-rename-row-${index()}`}
                      data-status={row.status}
                    >
                      <td
                        class="multi-rename-row__before"
                        data-testid={`multi-rename-before-${index()}`}
                        title={row.source}
                      >
                        {row.source}
                      </td>
                      <td
                        class="multi-rename-row__after"
                        data-testid={`multi-rename-after-${index()}`}
                        title={row.destination}
                      >
                        {row.destination}
                      </td>
                      <td
                        class="multi-rename-row__status"
                        data-testid={`multi-rename-status-${index()}`}
                      >
                        {row.status}
                        <Show when={row.note}>
                          <span class="multi-rename-row__note">{row.note}</span>
                        </Show>
                      </td>
                    </tr>
                  )}
                </For>
              </tbody>
            </table>
          </div>
        </Show>

        <p
          class="shell-overlay__hint"
          data-testid="multi-rename-footer"
          role="status"
        >
          {snap().metadataPending ? "Reading image metadata…" : jobLabel() ??
            (snap().loading
              ? "Updating preview…"
              : `${snap().rows.length} row${snap().rows.length === 1 ? "" : "s"}`)}
        </p>
        <Show when={applyReason()}>
          <p
            class="shell-overlay__hint"
            data-testid="multi-rename-apply-reason"
          >
            {applyReason()}
          </p>
        </Show>
        <Show when={undoReason()}>
          <p
            class="shell-overlay__hint"
            data-testid="multi-rename-undo-reason"
          >
            {undoReason()}
          </p>
        </Show>
      </div>

      <div class="shell-overlay__actions">
        <button
          type="button"
          class="shell-overlay__btn"
          data-testid="multi-rename-close"
          onClick={() => requestClose()}
        >
          Close
        </button>
        <button
          type="button"
          class="shell-overlay__btn"
          data-testid="multi-rename-undo"
          disabled={!undoEnabled()}
          title={undoReason() ?? undefined}
          onClick={() => void onUndo()}
        >
          Undo
        </button>
        <button
          type="button"
          class="shell-overlay__btn shell-overlay__btn--primary"
          data-testid="multi-rename-apply"
          disabled={!applyEnabled()}
          title={applyReason() ?? undefined}
          onClick={() => void onApply()}
        >
          Apply
        </button>
      </div>
    </dialog>
  );
}
