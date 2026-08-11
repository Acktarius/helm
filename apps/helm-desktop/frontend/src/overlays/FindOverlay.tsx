/**
 * Alt+F7 find panel — modal over an active (or about-to-start) find session.
 *
 * Form (name / content / root) feeds `createFindController.start`; results are
 * a bounded window from `Query::Find` with honest Failed-root footer copy.
 * Enter jumps (`find.jump` + close + focus); feed-to-listbox closes after
 * dispatch; Esc cancels via the parent close path (`dismissFind` with cancel).
 *
 * Re-Alt+F7 while open closes without cancel so a later reopen can `resume()`.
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
  createFindController,
  FIND_WINDOW_LEN,
  findFooterLabel,
  type FindController,
  type FindSnapshot,
} from "./find";

export interface FindOverlayProps {
  /**
   * Dialog closed. `cancelled` is true for Esc / Cancel (parent runs
   * `dismissFind` with cancel); false for Close / jump / feed / re-Alt+F7
   * (hide without `find.cancel` so a live session can resume).
   */
  onClose: (cancelled: boolean) => void;
  /** Active-pane path to prefill into the root field when empty. */
  activePanePath?: string;
  /** Injected controller (tests / parent). When omitted, builds via factory. */
  controller?: FindController;
  /**
   * When true, mount resumes a live session instead of waiting for form
   * submit alone — set after `find.start` executed (Alt+F7 chord path).
   */
  resumeOnMount?: boolean;
}

export function FindOverlay(props: FindOverlayProps) {
  const controller =
    props.controller ?? createFindController({ query, dispatch });

  const [tick, setTick] = createSignal(0);
  const [busy, setBusy] = createSignal(false);
  const [selected, setSelected] = createSignal(0);
  let dialogRef: HTMLDialogElement | undefined;
  let nameInputRef: HTMLInputElement | undefined;
  /** Set before `.close()` so onClose knows Esc/Cancel vs hide-without-cancel. */
  let closeCancelled = false;

  const snap: Accessor<FindSnapshot> = createMemo(() => {
    tick();
    return controller.snapshot();
  });

  onMount(() => {
    dialogRef?.showModal();
    const root = props.activePanePath ?? "";
    if (root !== "" && controller.snapshot().form.root === "") {
      controller.prefillRoot(root);
      setTick((n) => n + 1);
    }
    if (props.resumeOnMount) {
      void run(() => controller.resume());
    }
    // Spec: focus lands in the name field when the panel opens.
    queueMicrotask(() => nameInputRef?.focus());
  });

  onCleanup(() => {
    controller.stopPolling();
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

  function requestClose(cancelled: boolean) {
    closeCancelled = cancelled;
    closeShellDialog(dialogRef);
  }

  function onDialogClose() {
    const cancelled = closeCancelled;
    closeCancelled = false;
    props.onClose(cancelled);
  }

  function onFormSubmit(event: Event) {
    event.preventDefault();
    void run(() => controller.start());
  }

  function highlight(): number {
    const count = snap().rows.length;
    if (count <= 0) return 0;
    const i = selected();
    if (i < 0) return 0;
    if (i >= count) return count - 1;
    return i;
  }

  function absoluteIndex(local: number): number {
    return snap().offset + local;
  }

  async function jumpHighlighted() {
    const rows = snap().rows;
    if (rows.length === 0 || snap().failed) return;
    const local = highlight();
    const abs = absoluteIndex(local);
    setBusy(true);
    try {
      await controller.jump(abs);
      requestClose(false);
    } catch (err) {
      setTick((n) => n + 1);
      setBusy(false);
      console.error("find.jump failed", err);
    }
  }

  async function feedHits() {
    setBusy(true);
    try {
      await controller.feedToListbox();
      requestClose(false);
    } catch (err) {
      setTick((n) => n + 1);
      setBusy(false);
      console.error("find.feed_to_listbox failed", err);
    }
  }

  function onScrollerScroll(event: Event) {
    const el = event.currentTarget as HTMLElement;
    if (el.scrollHeight - el.scrollTop - el.clientHeight > 48) return;
    const s = snap();
    if (s.loading || busy() || s.failed) return;
    if (s.offset + s.rows.length >= s.total) return;
    void run(() => controller.page(s.offset + FIND_WINDOW_LEN));
  }

  function onKeyDown(event: KeyboardEvent) {
    // Re-Alt+F7 while open: chords are suppressed; close without cancel so
    // a later reopen can resume the live session.
    if (event.key === "F7" && event.altKey) {
      event.preventDefault();
      event.stopPropagation();
      requestClose(false);
      return;
    }
    if (event.key === "Escape") {
      // Native dialog also fires cancel→close; mark cancel so parent
      // dispatches find.cancel. preventDefault is fine — close still runs.
      closeCancelled = true;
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
    if (event.key === "Enter") {
      // Enter in the form submits via onFormSubmit; Enter on a hit jumps.
      const target = event.target as HTMLElement | null;
      if (target?.closest("form[data-testid='find-form']")) {
        return;
      }
      event.preventDefault();
      event.stopPropagation();
      void jumpHighlighted();
    }
  }

  const form = () => snap().form;

  return (
    <dialog
      ref={dialogRef}
      class="shell-overlay"
      data-testid="find-overlay"
      aria-label="Find files"
      onClose={onDialogClose}
      onKeyDown={onKeyDown}
      onCancel={() => {
        // Native Esc → cancel event → close. Mark so onClose cancels the find.
        closeCancelled = true;
      }}
    >
      <header class="shell-overlay__header">
        <h2 class="shell-overlay__title">Find Files</h2>
        <p class="shell-overlay__hint">
          Name and optional content under a root. Enter jumps to a hit.
        </p>
      </header>

      <div class="shell-overlay__body">
        <form
          class="shell-overlay__actions"
          data-testid="find-form"
          onSubmit={onFormSubmit}
        >
          <label class="shell-overlay__hint" for="find-name-input">
            Name
          </label>
          <input
            id="find-name-input"
            ref={nameInputRef}
            class="shell-overlay__filter"
            type="text"
            value={form().name}
            data-testid="find-name-input"
            disabled={busy()}
            onInput={(e) => {
              controller.setForm({ name: e.currentTarget.value });
              setTick((n) => n + 1);
            }}
          />
          <label class="shell-overlay__hint" for="find-content-input">
            Content
          </label>
          <input
            id="find-content-input"
            class="shell-overlay__filter"
            type="text"
            value={form().content}
            data-testid="find-content-input"
            disabled={busy()}
            onInput={(e) => {
              controller.setForm({ content: e.currentTarget.value });
              setTick((n) => n + 1);
            }}
          />
          <label class="shell-overlay__hint" for="find-root-input">
            Root
          </label>
          <input
            id="find-root-input"
            class="shell-overlay__filter"
            type="text"
            value={form().root}
            data-testid="find-root-input"
            disabled={busy()}
            onInput={(e) => {
              controller.setForm({ root: e.currentTarget.value });
              setTick((n) => n + 1);
            }}
          />
          <button
            type="submit"
            class="shell-overlay__btn shell-overlay__btn--primary"
            data-testid="find-start"
            disabled={busy()}
          >
            Start
          </button>
        </form>

        <Show when={snap().failed || snap().error}>
          <p
            class="shell-overlay__error"
            data-testid="find-error"
            role="alert"
          >
            {snap().failed
              ? findFooterLabel(snap())
              : (snap().error ?? "")}
          </p>
        </Show>

        <Show when={!snap().failed && snap().rows.length > 0}>
          <ul
            class="shell-overlay__list"
            role="listbox"
            data-testid="find-results"
            tabIndex={0}
            onScroll={onScrollerScroll}
          >
            <For each={snap().rows}>
              {(row, index) => (
                <li
                  class="shell-overlay__row"
                  classList={{
                    "shell-overlay__row--active": index() === highlight(),
                  }}
                  role="option"
                  aria-selected={index() === highlight()}
                  data-testid={`find-hit-${absoluteIndex(index())}`}
                  onClick={() => {
                    setSelected(index());
                    void jumpHighlighted();
                  }}
                >
                  <span class="shell-overlay__row-main">
                    <span class="shell-overlay__row-title">{row.name}</span>
                  </span>
                </li>
              )}
            </For>
          </ul>
        </Show>

        <p
          class="shell-overlay__hint"
          data-testid="find-footer"
          role="status"
        >
          {findFooterLabel(snap())}
        </p>
      </div>

      <div class="shell-overlay__actions">
        <button
          type="button"
          class="shell-overlay__btn"
          data-testid="find-cancel"
          onClick={() => requestClose(true)}
        >
          Cancel
        </button>
        <button
          type="button"
          class="shell-overlay__btn"
          data-testid="find-close"
          onClick={() => requestClose(false)}
        >
          Close
        </button>
        <button
          type="button"
          class="shell-overlay__btn"
          data-testid="find-feed"
          disabled={busy() || snap().rows.length === 0 || snap().failed}
          onClick={() => void feedHits()}
        >
          Feed to listbox
        </button>
        <button
          type="button"
          class="shell-overlay__btn shell-overlay__btn--primary"
          data-testid="find-jump"
          disabled={busy() || snap().rows.length === 0 || snap().failed}
          onClick={() => void jumpHighlighted()}
        >
          Jump
        </button>
      </div>
    </dialog>
  );
}
