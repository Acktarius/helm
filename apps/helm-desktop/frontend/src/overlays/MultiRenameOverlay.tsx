/**
 * Ctrl+M multi-rename dialog — rule inputs, before→after preview rows with
 * per-status styling, Apply/Undo with honest disabled reasons, and job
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
  applyDisabledReason,
  canApply,
  canUndo,
  createMultiRenameController,
  multiRenameJobLabel,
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
  const [busy, setBusy] = createSignal(false);
  let dialogRef: HTMLDialogElement | undefined;
  let searchInputRef: HTMLInputElement | undefined;

  const snap: Accessor<MultiRenameSnapshot> = createMemo(() => {
    tick();
    return controller.snapshot();
  });

  onMount(() => {
    dialogRef?.showModal();
    if (props.resumeOnMount) {
      void run(() => controller.refresh());
    }
    queueMicrotask(() => searchInputRef?.focus());
  });

  onCleanup(() => {
    controller.setOpen(false);
  });

  async function run(op: () => Promise<void>) {
    setBusy(true);
    try {
      await op();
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

  function onRuleInput() {
    void run(() => controller.preview());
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
    setBusy(true);
    try {
      await controller.apply();
      // Keep polling jobs until apply settles so the footer / strip stay honest.
      const deadline = performance.now() + 60_000;
      while (performance.now() < deadline) {
        await controller.refresh();
        setTick((n) => n + 1);
        if (controller.snapshot().applyJobCompleted) break;
        await new Promise((r) => setTimeout(r, 50));
      }
    } catch (err) {
      console.error("file.multi_rename.apply failed", err);
      setTick((n) => n + 1);
    } finally {
      setBusy(false);
      setTick((n) => n + 1);
    }
  }

  async function onUndo() {
    setBusy(true);
    try {
      await controller.undo();
      const deadline = performance.now() + 60_000;
      while (performance.now() < deadline) {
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
      setBusy(false);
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
    if (event.key === "Escape") {
      return;
    }
  }

  const rules = () => snap().rules;
  const applyReason = () => applyDisabledReason(snap().rows);
  const undoReason = () =>
    undoDisabledReason(
      controller.undoInfo(),
      snap().applyJobId,
      snap().applyJobCompleted,
    );
  const applyEnabled = () => canApply(snap().rows) && !busy();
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
        <form
          class="multi-rename-form"
          data-testid="multi-rename-form"
          onSubmit={(e) => {
            e.preventDefault();
            if (applyEnabled()) void onApply();
          }}
        >
          <label class="shell-overlay__hint" for="multi-rename-search">
            Search
          </label>
          <input
            id="multi-rename-search"
            ref={searchInputRef}
            class="shell-overlay__filter"
            type="text"
            value={rules().search}
            data-testid="multi-rename-search"
            onInput={(e) => setSearch(e.currentTarget.value)}
          />
          <label class="shell-overlay__hint" for="multi-rename-replace">
            Replace
          </label>
          <input
            id="multi-rename-replace"
            class="shell-overlay__filter"
            type="text"
            value={rules().replace}
            data-testid="multi-rename-replace"
            onInput={(e) => setReplace(e.currentTarget.value)}
          />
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
        </form>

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
          <ul
            class="shell-overlay__list"
            role="listbox"
            data-testid="multi-rename-rows"
          >
            <For each={snap().rows}>
              {(row, index) => (
                <li
                  class={`shell-overlay__row ${rowStatusClass(row.status)}`}
                  role="option"
                  aria-selected={false}
                  data-testid={`multi-rename-row-${index()}`}
                  data-status={row.status}
                >
                  <span class="shell-overlay__row-main">
                    <span
                      class="shell-overlay__row-title multi-rename-row__before"
                      data-testid={`multi-rename-before-${index()}`}
                    >
                      {row.source}
                    </span>
                    <span class="multi-rename-row__arrow" aria-hidden="true">
                      →
                    </span>
                    <span
                      class="shell-overlay__row-meta multi-rename-row__after"
                      data-testid={`multi-rename-after-${index()}`}
                    >
                      {row.destination}
                    </span>
                  </span>
                  <span
                    class="shell-overlay__row-id"
                    data-testid={`multi-rename-status-${index()}`}
                  >
                    {row.status}
                  </span>
                </li>
              )}
            </For>
          </ul>
        </Show>

        <p
          class="shell-overlay__hint"
          data-testid="multi-rename-footer"
          role="status"
        >
          {jobLabel() ??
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
