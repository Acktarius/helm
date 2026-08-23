/**
 * Alt+F7 find panel — modal over an active (or about-to-start) find session.
 *
 * The criteria form (name / content / root, match flags, entry target, and a
 * collapsible Advanced section for size / modified / depth) feeds
 * `createFindController.start`; results are a bounded window from
 * `Query::Find` rendered as an icon + name/path + size + modified table with
 * honest Failed-root footer copy. Enter jumps (`find.jump` + close + focus);
 * feed-to-listbox closes after dispatch; Esc cancels via the parent close
 * path (`dismissFind` with cancel). Start becomes Stop while a search runs.
 *
 * Re-Alt+F7 while open closes without cancel so a later reopen can `resume()`.
 *
 * Presentation rules: every colour/spacing comes from tokens (guarded by
 * `src/styles/no-color-literals.test.ts`), and exactly one button carries
 * `shell-overlay__btn--primary` at a time: Start/Stop before hits exist,
 * Jump once they do — the action the dialog is currently about.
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
import type { Row } from "../generated/api";
import { PHOSPHOR_VIEWBOX, phosphorPaths } from "../icons/phosphor";
import { formatModified, formatSize } from "../panel/format";
import { closeShellDialog } from "./dialog";
import {
  createFindController,
  FIND_WINDOW_LEN,
  findFooterLabel,
  relativeHitParent,
  splitNameMatch,
  type FindController,
  type FindFormState,
  type FindModifiedChoice,
  type FindSnapshot,
} from "./find";

export interface FindOverlayProps {
  /**
   * Dialog closed. `cancelled` is true for Esc / Cancel (parent runs
   * `dismissFind` with cancel); false for Close / jump / feed / re-Alt+F7
   * (hide without `find.cancel` so a live session can resume).
   * `refreshPanes` is true for jump / feed — the commands moved pane-visible
   * state (navigation, fed find-results mode), so the parent must refetch
   * the workspace instead of relying on a stale projection.
   */
  onClose: (cancelled: boolean, refreshPanes?: boolean) => void;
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

/** A hit's leading glyph: folder, link arrow, or file — same choice and
 *  token size (`--row-icon`) as the panel rows. */
function HitIcon(props: { row: Row }) {
  const kind = (): "dir" | "file" | "symlink" =>
    props.row.is_symlink ? "symlink" : props.row.is_dir ? "dir" : "file";
  return (
    <svg
      class={`find-overlay__hit-icon find-overlay__hit-icon--${kind()}`}
      viewBox={PHOSPHOR_VIEWBOX}
      fill="currentColor"
      aria-hidden="true"
    >
      <path d={phosphorPaths[kind()]} />
    </svg>
  );
}

/** Split a hit's full path into leaf name and parent path for the two-line
 *  main cell (name primary, parent secondary mono — like TC's result list). */
function splitHitPath(path: string): { name: string; parent: string } {
  const cut = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  if (cut < 0) return { name: path, parent: "" };
  return { name: path.slice(cut + 1), parent: path.slice(0, cut) };
}

/** The hit's leaf name with the matched text marked — plain substring
 *  patterns only; glob/regex patterns render plain because there is no
 *  single literal run to highlight honestly. */
function HitName(props: { path: string; form: FindFormState }) {
  const name = () => splitHitPath(props.path).name;
  const parts = () => splitNameMatch(name(), props.form);
  return (
    <span class="find-overlay__hit-name">
      <Show when={parts()} fallback={name()}>
        {(p) => (
          <>
            {p().pre}
            <mark class="find-overlay__hit-match">{p().match}</mark>
            {p().post}
          </>
        )}
      </Show>
    </span>
  );
}

const MODIFIED_CHOICES: { value: FindModifiedChoice; label: string }[] = [
  { value: "", label: "Any time" },
  { value: "1", label: "Last 24 hours" },
  { value: "7", label: "Last 7 days" },
  { value: "30", label: "Last 30 days" },
  { value: "365", label: "Last 365 days" },
];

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
  /** True when the close follows jump/feed — panes must refetch (see props). */
  let closeRefreshPanes = false;

  const snap: Accessor<FindSnapshot> = createMemo(() => {
    tick();
    return controller.snapshot();
  });

  onMount(() => {
    // Repaint on every controller state change — the background poll loop
    // included. Without this the footer froze at the first window and the
    // Start/Stop label went stale the moment the walk outlived one paint.
    onCleanup(controller.subscribe(() => setTick((n) => n + 1)));
    dialogRef?.showModal();
    const root = props.activePanePath ?? "";
    if (root !== "" && controller.snapshot().form.root === "") {
      controller.prefillRoot(root);
      setTick((n) => n + 1);
    }
    // Spec: focus lands in the name field when the panel opens. The mount
    // resume sets busy, which DISABLES the inputs — a focus() queued during
    // that window silently no-ops and the dialog opens focusing nothing. So
    // focus is retried after the resume settles, but only when nothing in
    // the dialog took focus meanwhile.
    const focusNameIfIdle = () => {
      const active = document.activeElement;
      if (active == null || active === document.body || active === dialogRef) {
        nameInputRef?.focus();
      }
    };
    if (props.resumeOnMount) {
      // NOT run(): the mount probe is not a user action, and run()'s busy
      // flag disables the whole form for the dialog's first beat — real
      // fills/focus landing in that window were silently refused. The
      // subscription repaints when the probe settles.
      void controller
        .resume()
        .catch((err) => console.error("find resume probe failed", err))
        .then(() => queueMicrotask(focusNameIfIdle));
    }
    queueMicrotask(focusNameIfIdle);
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

  function requestClose(cancelled: boolean, refreshPanes = false) {
    closeCancelled = cancelled;
    closeRefreshPanes = refreshPanes;
    closeShellDialog(dialogRef);
  }

  function onDialogClose() {
    const cancelled = closeCancelled;
    const refreshPanes = closeRefreshPanes;
    closeCancelled = false;
    closeRefreshPanes = false;
    props.onClose(cancelled, refreshPanes);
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

  /** A walk the backend still owns: started, not complete, not failed. */
  function searching(): boolean {
    const s = snap();
    return !s.complete && !s.failed && (s.polling || s.loading);
  }

  /** Hits on screen — drives the one-primary-button rule and Jump/Feed. */
  function hasHits(): boolean {
    return !snap().failed && snap().rows.length > 0;
  }

  async function jumpHighlighted() {
    const rows = snap().rows;
    if (rows.length === 0 || snap().failed) return;
    const local = highlight();
    const abs = absoluteIndex(local);
    setBusy(true);
    try {
      await controller.jump(abs);
      requestClose(false, true);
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
      requestClose(false, true);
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
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      // Inside the Modified select, arrows change the choice, not the hit
      // highlight — let the native control have them.
      const target = event.target as HTMLElement | null;
      if (target?.closest("select")) {
        return;
      }
      event.preventDefault();
      setSelected(highlight() + (event.key === "ArrowDown" ? 1 : -1));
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

  /** The walk's current directory while searching — rendered as its own
   *  truncatable span so a long path can never break the one-line footer. */
  const footerDir = () => {
    const s = snap();
    if (s.complete || s.failed || s.currentDir == null || s.currentDir === "") {
      return null;
    }
    return s.currentDir;
  };

  return (
    <dialog
      ref={dialogRef}
      class="shell-overlay find-overlay"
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
          Search by name or file content — Alt+F7. Enter starts the search;
          Enter on a hit jumps to it.
        </p>
      </header>

      <div class="shell-overlay__body find-overlay__body">
        <form
          class="find-overlay__form"
          data-testid="find-form"
          onSubmit={onFormSubmit}
        >
          <div class="find-overlay__field">
            <label class="find-overlay__label" for="find-name-input">
              Search for
            </label>
            <input
              id="find-name-input"
              ref={nameInputRef}
              class="shell-overlay__filter"
              type="text"
              placeholder="*.rs; README*"
              value={form().name}
              data-testid="find-name-input"
              disabled={busy()}
              onInput={(e) => {
                controller.setForm({ name: e.currentTarget.value });
                setTick((n) => n + 1);
              }}
            />
          </div>

          <div class="find-overlay__field">
            <label class="find-overlay__label" for="find-content-input">
              Containing text
            </label>
            <input
              id="find-content-input"
              class="shell-overlay__filter"
              type="text"
              placeholder="text inside files…"
              value={form().content}
              data-testid="find-content-input"
              disabled={busy()}
              onInput={(e) => {
                controller.setForm({ content: e.currentTarget.value });
                setTick((n) => n + 1);
              }}
            />
          </div>

          <div class="find-overlay__field">
            <label class="find-overlay__label" for="find-root-input">
              Search in
            </label>
            <div class="find-overlay__root-row">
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
                type="button"
                class="find-overlay__quiet-btn"
                data-testid="find-root-current"
                disabled={busy() || props.activePanePath == null}
                title="Use the active pane's directory"
                onClick={() => {
                  if (props.activePanePath == null) return;
                  controller.prefillRoot(props.activePanePath);
                  setTick((n) => n + 1);
                }}
              >
                Current pane
              </button>
            </div>
          </div>

          <div class="find-overlay__field">
            <span class="find-overlay__label">Options</span>
            <div class="find-overlay__options">
              <label class="find-overlay__check">
                <input
                  type="checkbox"
                  data-testid="find-match-case"
                  checked={form().matchCase}
                  disabled={busy()}
                  onChange={(e) => {
                    controller.setForm({ matchCase: e.currentTarget.checked });
                    setTick((n) => n + 1);
                  }}
                />
                Match case
              </label>
              <label class="find-overlay__check">
                <input
                  type="checkbox"
                  data-testid="find-regex"
                  checked={form().regex}
                  disabled={busy()}
                  onChange={(e) => {
                    controller.setForm({ regex: e.currentTarget.checked });
                    setTick((n) => n + 1);
                  }}
                />
                Regex
              </label>
              <label class="find-overlay__check">
                <input
                  type="checkbox"
                  data-testid="find-whole-words"
                  checked={form().wholeWords}
                  disabled={busy()}
                  onChange={(e) => {
                    controller.setForm({ wholeWords: e.currentTarget.checked });
                    setTick((n) => n + 1);
                  }}
                />
                Whole words
              </label>
            </div>
          </div>

          <div class="find-overlay__field">
            <span class="find-overlay__label" id="find-target-label">
              Look at
            </span>
            <div
              class="find-overlay__segmented"
              role="group"
              aria-labelledby="find-target-label"
            >
              <button
                type="button"
                class="find-overlay__segment"
                classList={{
                  "find-overlay__segment--active": form().target === "files",
                }}
                data-testid="find-target-files"
                aria-pressed={form().target === "files"}
                disabled={busy()}
                onClick={() => {
                  controller.setForm({ target: "files" });
                  setTick((n) => n + 1);
                }}
              >
                Files
              </button>
              <button
                type="button"
                class="find-overlay__segment"
                classList={{
                  "find-overlay__segment--active": form().target === "dirs",
                }}
                data-testid="find-target-dirs"
                aria-pressed={form().target === "dirs"}
                disabled={busy()}
                onClick={() => {
                  controller.setForm({ target: "dirs" });
                  setTick((n) => n + 1);
                }}
              >
                Directories
              </button>
              <button
                type="button"
                class="find-overlay__segment"
                classList={{
                  "find-overlay__segment--active": form().target === "all",
                }}
                data-testid="find-target-all"
                aria-pressed={form().target === "all"}
                disabled={busy()}
                onClick={() => {
                  controller.setForm({ target: "all" });
                  setTick((n) => n + 1);
                }}
              >
                All
              </button>
            </div>
          </div>

          <button
            type="button"
            class="find-overlay__advanced-toggle"
            data-testid="find-advanced-toggle"
            aria-expanded={snap().advancedOpen}
            onClick={() => {
              controller.setAdvancedOpen(!snap().advancedOpen);
              setTick((n) => n + 1);
            }}
          >
            <span class="find-overlay__advanced-chevron" aria-hidden="true">
              {snap().advancedOpen ? "▾" : "▸"}
            </span>
            Advanced
          </button>

          <Show when={snap().advancedOpen}>
            <div class="find-overlay__advanced">
              <div class="find-overlay__field">
                <span class="find-overlay__label" id="find-size-label">
                  Size
                </span>
                <div
                  class="find-overlay__size-row"
                  role="group"
                  aria-labelledby="find-size-label"
                >
                  <input
                    class="shell-overlay__filter"
                    type="text"
                    placeholder="min, e.g. 500K"
                    aria-label="Minimum size"
                    value={form().sizeMin}
                    data-testid="find-size-min"
                    disabled={busy()}
                    onInput={(e) => {
                      controller.setForm({ sizeMin: e.currentTarget.value });
                      setTick((n) => n + 1);
                    }}
                  />
                  <span class="find-overlay__size-sep" aria-hidden="true">
                    –
                  </span>
                  <input
                    class="shell-overlay__filter"
                    type="text"
                    placeholder="max, e.g. 10M"
                    aria-label="Maximum size"
                    value={form().sizeMax}
                    data-testid="find-size-max"
                    disabled={busy()}
                    onInput={(e) => {
                      controller.setForm({ sizeMax: e.currentTarget.value });
                      setTick((n) => n + 1);
                    }}
                  />
                </div>
              </div>

              <div class="find-overlay__field">
                <label class="find-overlay__label" for="find-modified">
                  Modified
                </label>
                <select
                  id="find-modified"
                  class="find-overlay__select"
                  data-testid="find-modified"
                  value={form().modified}
                  disabled={busy()}
                  onChange={(e) => {
                    controller.setForm({
                      modified: e.currentTarget.value as FindModifiedChoice,
                    });
                    setTick((n) => n + 1);
                  }}
                >
                  <For each={MODIFIED_CHOICES}>
                    {(choice) => (
                      <option value={choice.value}>{choice.label}</option>
                    )}
                  </For>
                </select>
              </div>

              <div class="find-overlay__field">
                <label class="find-overlay__label" for="find-max-depth">
                  Max depth
                </label>
                <input
                  id="find-max-depth"
                  class="shell-overlay__filter"
                  type="number"
                  min="0"
                  placeholder="unlimited"
                  value={form().maxDepth}
                  data-testid="find-max-depth"
                  disabled={busy()}
                  onInput={(e) => {
                    controller.setForm({ maxDepth: e.currentTarget.value });
                    setTick((n) => n + 1);
                  }}
                />
              </div>
            </div>
          </Show>

          {/* Enter in any field starts the search: implicit submission needs
              a submit button in the form; the visible Start/Stop lives in the
              actions row. */}
          <button type="submit" class="find-overlay__submit" tabIndex={-1} />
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
          <div class="find-overlay__results">
            <div class="find-overlay__head" aria-hidden="true">
              <span />
              <span>Name</span>
              <span class="find-overlay__head-cell--right">Size</span>
              <span class="find-overlay__head-cell--right">Modified</span>
            </div>
            <ul
              class="shell-overlay__list find-overlay__list"
              role="listbox"
              data-testid="find-results"
              tabIndex={0}
              onScroll={onScrollerScroll}
            >
              <For each={snap().rows}>
                {(row, index) => (
                  <li
                    class="shell-overlay__row find-overlay__hit"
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
                    <HitIcon row={row} />
                    <span class="find-overlay__hit-main">
                      <HitName path={row.name} form={form()} />
                      <span class="find-overlay__hit-path">
                        {relativeHitParent(row.name, form().root)}
                      </span>
                    </span>
                    <span class="find-overlay__hit-size">{formatSize(row)}</span>
                    <span class="find-overlay__hit-modified">
                      {formatModified(row.mtime)}
                    </span>
                  </li>
                )}
              </For>
            </ul>
          </div>
        </Show>

        {/* One line, always: the label stays put and the in-progress
            directory truncates (leading ellipsis keeps the visible end — the
            directory actually being listed). `title` carries the full text. */}
        <Show when={searching()}>
          <div
            class="progress-strip__track find-overlay__progress"
            data-testid="find-progress"
            role="progressbar"
            aria-label="Search in progress"
          >
            <div class="progress-strip__bar progress-strip__bar--indeterminate" />
          </div>
        </Show>
        <p
          class="shell-overlay__hint find-overlay__footer"
          data-testid="find-footer"
          role="status"
          title={findFooterLabel(snap())}
        >
          <span class="find-overlay__footer-label">
            {findFooterLabel({ ...snap(), currentDir: null })}
          </span>
          <Show when={footerDir()}>
            {(dir) => (
              <span class="find-overlay__footer-dir">
                {" · "}
                {dir()}
              </span>
            )}
          </Show>
        </p>
      </div>

      <div class="shell-overlay__actions">
        <button
          type="button"
          class="shell-overlay__btn"
          classList={{
            "shell-overlay__btn--primary": !hasHits(),
          }}
          data-testid="find-start"
          disabled={busy()}
          onClick={() =>
            searching()
              ? void run(() => controller.stop())
              : void run(() => controller.start())
          }
        >
          {searching() ? "Stop" : "Start"}
        </button>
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
          disabled={busy() || !hasHits()}
          onClick={() => void feedHits()}
        >
          Feed to listbox
        </button>
        <button
          type="button"
          class="shell-overlay__btn"
          classList={{
            "shell-overlay__btn--primary": hasHits(),
          }}
          data-testid="find-jump"
          disabled={busy() || !hasHits()}
          onClick={() => void jumpHighlighted()}
        >
          Jump
        </button>
      </div>
    </dialog>
  );
}
