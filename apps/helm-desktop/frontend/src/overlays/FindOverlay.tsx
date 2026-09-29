/**
 * Alt+F7 Find files dialog — modal over an active (or about-to-start) find
 * session (workspace-find-redesign, FIND.md "Proposed composition").
 *
 * Layout: a header naming the task with an accessible Close button; main
 * **Search / Advanced / Saved searches** tabs (one tab stop, arrows /
 * Home / End); a page area; and one shared footer carrying the status line
 * and Search/Stop on every page. The Search page puts the everyday criteria
 * in a short left column beside a results region that scrolls on its own, so
 * no criterion can take height from the results. The six everyday fields —
 * File name, Containing text, Search scope, Maximum depth (directly after
 * scope; empty = unlimited, 0 = the folder's own entries), Search in and
 * File type (core's extension groups) — fit that column at the standard
 * desktop size; everything else is on Advanced, whose tab label counts its
 * active options (never the everyday ones) and the Search page summarizes
 * them under its fields. Advanced holds the typed criteria core accepts:
 * name mode / target / case, content mode / case / whole words, entry kind,
 * hidden entries, size bounds, a modified age or local calendar range, and
 * basename exclusions with the opt-in common-project preset. A refused
 * criterion — by the dialog (malformed or reversed bounds) or by core
 * (`InvalidFindCriteria`) — is reported on its own field with a linked
 * error, on the page that owns it, which is brought forward and focused;
 * the results on screen are kept. Advanced and Saved are full-width pages
 * that scroll on their own. When the dialog is narrow (its
 * own container width, see `base.css`), Search gets explicit Criteria /
 * Results navigation; a started search shows Results, with an Edit criteria
 * route back.
 *
 * Pages stay mounted and are only hidden, so drafts and the highlighted hit
 * survive a page change; the result list's scroll offset is remembered and
 * restored explicitly because the browser drops it while hidden. Changing
 * pages never starts a search.
 *
 * Results are one bounded core page (`Query::FindResults`, hits by stable
 * id) rendered as aligned Name / Location / Size / Modified columns: the
 * file name leads (a long one truncates in the middle, keeping its
 * extension), the location is relative to the root the hit was found under
 * in the SUBMITTED query, and the full path is the row's tooltip and the
 * Copy path action. The cursor (click, arrows) is its own treatment,
 * independent of the match highlight, and is kept in core by hit id
 * (`find.set_cursor`); Enter or double-click jumps to that hit
 * (`find.jump {session, hit}` + close + focus). Feed-to-listbox closes after
 * dispatch; Esc cancels via the parent close path (`dismissFind` with
 * cancel). Search becomes Stop while a search runs.
 *
 * Re-Alt+F7 while open closes without cancel so a later reopen can `resume()`.
 * On close the element that opened the dialog is handed back to the parent
 * (`onClose`'s `returnFocus`) unless jump/feed moved the panes.
 *
 * States (`findViewState`, from core's outcome and coverage — never the
 * legacy `complete` flag alone) are distinct on screen: Ready invites a
 * search (no empty list), Searching shows progress and Stop search, Stopped
 * keeps its partial rows, Complete needs full coverage, a finished search
 * with gaps counts them by reason with paged skipped details, No matches
 * names the searched location with Edit criteria, Failed names its cause
 * with Retry (the submitted search again), and rows a refresh failed to
 * update stay, dimmed and labelled not refreshed, with their own Retry.
 *
 * The results header names the SUBMITTED query (`FindStatus.query`: its
 * criteria and locations — a remote root as its readable location, the
 * actual path in the tooltip and Copy location), marks a draft that no
 * longer matches it, and never repeats the status: that is the footer's.
 *
 * Presentation rules: every colour/spacing comes from tokens (guarded by
 * `src/styles/no-color-literals.test.ts`), and exactly one visible button
 * carries `shell-overlay__btn--primary`: Jump while hits are on screen,
 * otherwise (no hits, or on Advanced / Saved) the footer's Search / Stop
 * search — the action the dialog is currently about.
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
import type {
  FindAgeUnit,
  FindContentMode,
  FindHidden,
  FindNameMode,
  FindNameTarget,
  FindQueryInfo,
  FindResultHit,
  FindScope,
} from "../generated/api";
import { PHOSPHOR_VIEWBOX, phosphorPaths } from "../icons/phosphor";
import { formatBytes, formatModified } from "../panel/format";
import { copyDisplayedPath } from "../queue/transferDetails";
import { closeShellDialog } from "./dialog";
import {
  advancedOptionCount,
  advancedSummary,
  coverageReasons,
  createFindController,
  FIND_WINDOW_LEN,
  findFieldPage,
  findFooterLabel,
  findViewState,
  nameEllipsisParts,
  relativeHitLocation,
  SKIP_REASON_LABEL,
  splitNameMatch,
  submittedLocations,
  submittedSummary,
  withCommonProjectExclusions,
  type FindController,
  type FindField,
  type FindFormState,
  type FindModifiedChoice,
  type NameSegment,
  type FindSnapshot,
} from "./find";
import { Glyph } from "./Glyph";

export interface FindOverlayProps {
  /**
   * Dialog closed. `cancelled` is true for Esc / Cancel (parent runs
   * `dismissFind` with cancel); false for Close / jump / feed / re-Alt+F7
   * (hide without `find.cancel` so a live session can resume).
   * `refreshPanes` is true for jump / feed — the commands moved pane-visible
   * state (navigation, fed find-results mode), so the parent must refetch
   * the workspace instead of relying on a stale projection.
   * `returnFocus` is the element that had focus when the dialog opened —
   * where focus goes back to — or null after jump / feed (focus belongs to
   * the pane those moved).
   */
  onClose: (cancelled: boolean, refreshPanes?: boolean, returnFocus?: HTMLElement | null) => void;
  /** Active-pane path to prefill into the root field when empty. */
  activePanePath?: string;
  /**
   * The active pane's tab id — its selection count decides whether the
   * Selected folders scope is available (`Query::SelectionSummary`).
   */
  activeTab?: number;
  /** Injected controller (tests / parent). When omitted, builds via factory. */
  controller?: FindController;
  /**
   * When true, mount resumes a live session instead of waiting for form
   * submit alone — set after `find.start` executed (Alt+F7 chord path).
   */
  resumeOnMount?: boolean;
}

/** The dialog's main pages, in tab order. */
type FindPage = "search" | "advanced" | "saved";
/** Which Search column the narrow layout shows. */
type SearchView = "criteria" | "results";

/** Main tab order (arrow / Home / End navigation). */
const PAGES: readonly FindPage[] = ["search", "advanced", "saved"];

/** A hit's leading glyph: folder, link arrow, or file — same choice and
 *  token size (`--row-icon`) as the panel rows. */
function HitIcon(props: { hit: FindResultHit }) {
  const kind = (): "dir" | "file" | "symlink" =>
    props.hit.is_symlink ? "symlink" : props.hit.is_dir ? "dir" : "file";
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

/**
 * The literal run of the hit's name the SUBMITTED name pattern matched, as a
 * UTF-16 range — or null when there is nothing honest to mark: no submitted
 * query yet, a relative-path name target (the match may lie in a folder), or
 * a glob/regex pattern without one literal run (see `splitNameMatch`).
 */
function submittedMatch(
  name: string,
  submitted: FindQueryInfo | null,
): { start: number; end: number } | null {
  if (submitted == null || submitted.name_target === "relative_path") return null;
  const parts = splitNameMatch(name, {
    name: submitted.name.text,
    matchCase: submitted.name_match_case ?? submitted.match_case,
    regex: submitted.regex || submitted.name_mode === "regex",
  });
  if (parts == null) return null;
  return { start: parts.pre.length, end: parts.pre.length + parts.match.length };
}

function Segments(props: { parts: NameSegment[] }) {
  return (
    <For each={props.parts}>
      {(part) =>
        part.mark ? <mark class="find-overlay__hit-match">{part.text}</mark> : part.text
      }
    </For>
  );
}

/** The hit's file name: the head truncates, the extension stays; the match
 *  (plain patterns only) is marked across both. */
function HitName(props: { hit: FindResultHit; submitted: FindQueryInfo | null }) {
  const parts = () =>
    nameEllipsisParts(props.hit.name, submittedMatch(props.hit.name, props.submitted));
  return (
    <span class="find-overlay__hit-name">
      <span class="find-overlay__hit-name-head">
        <Segments parts={parts().head} />
      </span>
      <Show when={parts().tail.length > 0}>
        <span class="find-overlay__hit-name-tail">
          <Segments parts={parts().tail} />
        </span>
      </Show>
    </span>
  );
}

const SCOPE_CHOICES: { value: FindScope; label: string }[] = [
  { value: "current_pane", label: "Current folder" },
  { value: "both_panes", label: "Both pane folders" },
  { value: "selected_folders", label: "Selected folders" },
  { value: "custom", label: "Custom location" },
];

/** The control each validated field focuses when its error is revealed. */
const FIELD_CONTROL: Record<FindField, string> = {
  name: "find-name-input",
  content: "find-content-input",
  maxDepth: "find-max-depth",
  root: "find-root-input",
  scope: "find-scope",
  fileType: "find-file-type",
  sizeMin: "find-size-min",
  sizeMax: "find-size-max",
  modified: "find-modified",
  modifiedAmount: "find-modified-amount",
  modifiedFrom: "find-modified-from",
  modifiedTo: "find-modified-to",
  excludeFiles: "find-exclude-files",
  excludeFolders: "find-exclude-folders",
};

const MODIFIED_CHOICES: { value: FindModifiedChoice; label: string }[] = [
  { value: "", label: "Any time" },
  { value: "1", label: "Last 24 hours" },
  { value: "7", label: "Last 7 days" },
  { value: "30", label: "Last 30 days" },
  { value: "365", label: "Last 365 days" },
  { value: "within", label: "Within the last…" },
  { value: "older_than", label: "Older than…" },
  { value: "range", label: "Between dates…" },
];

const AGE_UNITS: { value: FindAgeUnit; label: string }[] = [
  { value: "hours", label: "hours" },
  { value: "days", label: "days" },
  { value: "weeks", label: "weeks" },
  { value: "months", label: "months" },
  { value: "years", label: "years" },
];

export function FindOverlay(props: FindOverlayProps) {
  const controller =
    props.controller ?? createFindController({ query, dispatch });

  const [tick, setTick] = createSignal(0);
  const [busy, setBusy] = createSignal(false);
  const [page, setPage] = createSignal<FindPage>("search");
  const [view, setView] = createSignal<SearchView>("criteria");
  const [typesError, setTypesError] = createSignal<string | null>(null);
  const [skippedOpen, setSkippedOpen] = createSignal(false);
  let dialogRef: HTMLDialogElement | undefined;
  let nameInputRef: HTMLInputElement | undefined;
  let listRef: HTMLUListElement | undefined;
  const tabRefs: Partial<Record<FindPage, HTMLButtonElement>> = {};
  /** Set before `.close()` so onClose knows Esc/Cancel vs hide-without-cancel. */
  let closeCancelled = false;
  /** True when the close follows jump/feed — panes must refetch (see props). */
  let closeRefreshPanes = false;
  /** Focus owner when the dialog opened — handed back on close. */
  let invoker: HTMLElement | null = null;
  /** The result list's offset while it is hidden (the browser drops it). */
  let resultsScrollTop = 0;

  const snap: Accessor<FindSnapshot> = createMemo(() => {
    tick();
    return controller.snapshot();
  });

  onMount(() => {
    // Repaint on every controller state change — the background poll loop
    // included. Without this the footer froze at the first window and the
    // Start/Stop label went stale the moment the walk outlived one paint.
    onCleanup(controller.subscribe(() => setTick((n) => n + 1)));
    const active = document.activeElement;
    invoker = active instanceof HTMLElement && active !== document.body ? active : null;
    dialogRef?.showModal();
    // Whatever the modal focused by itself (its first control, the header's
    // Close) is not a user's choice — the name field still gets focus.
    const modalFocus = document.activeElement;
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
      const current = document.activeElement;
      if (
        current == null
        || current === document.body
        || current === dialogRef
        || current === invoker
        || current === modalFocus
      ) {
        nameInputRef?.focus();
      }
    };
    // File type choices come from core's versioned extension-group table.
    void controller.loadExtensionGroups().catch((err) => {
      setTypesError(err instanceof Error ? err.message : String(err));
    });
    // Whether Selected folders can apply: an unknown count leaves it offered
    // (core still refuses an empty selection on the Search scope field).
    if (props.activeTab != null) {
      void controller
        .loadSelection(props.activeTab)
        .catch((err) => console.error("selection summary failed", err));
    }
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

  /** Whether the result list is on screen for the given page/view. */
  function resultsShown(p: FindPage, v: SearchView): boolean {
    // The narrow layout hides the Results column while Criteria is picked;
    // the wide one shows both, so only the page matters there.
    return p === "search" && (v === "results" || !narrowLayout());
  }

  function narrowLayout(): boolean {
    const nav = dialogRef?.querySelector<HTMLElement>(".find-overlay__views");
    return nav != null && getComputedStyle(nav).display !== "none";
  }

  /** Change page/view, carrying the result list's offset across the hide. */
  function showSearchState(nextPage: FindPage, nextView: SearchView) {
    const wasShown = resultsShown(page(), view());
    if (wasShown && listRef) resultsScrollTop = listRef.scrollTop;
    setPage(nextPage);
    setView(nextView);
    if (!wasShown && resultsShown(nextPage, nextView) && listRef) {
      listRef.scrollTop = resultsScrollTop;
    }
  }

  function selectPage(next: FindPage, focusTab = false) {
    if (next !== page()) showSearchState(next, view());
    if (focusTab) tabRefs[next]?.focus();
  }

  function onTabsKeyDown(event: KeyboardEvent) {
    const order = PAGES;
    const at = order.indexOf(page());
    let next: number | null = null;
    if (event.key === "ArrowRight") next = (at + 1) % order.length;
    else if (event.key === "ArrowLeft") next = (at - 1 + order.length) % order.length;
    else if (event.key === "Home") next = 0;
    else if (event.key === "End") next = order.length - 1;
    if (next == null) return;
    event.preventDefault();
    event.stopPropagation();
    selectPage(order[next]!, true);
  }

  function onViewsKeyDown(event: KeyboardEvent) {
    if (event.key !== "ArrowRight" && event.key !== "ArrowLeft" && event.key !== "Home" && event.key !== "End") {
      return;
    }
    event.preventDefault();
    event.stopPropagation();
    const next: SearchView =
      event.key === "Home" ? "criteria" : event.key === "End" ? "results" : view() === "criteria" ? "results" : "criteria";
    showSearchState("search", next);
    dialogRef?.querySelector<HTMLElement>(`#find-view-${next}`)?.focus();
  }

  function editCriteria() {
    showSearchState("search", "criteria");
    nameInputRef?.focus();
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
    props.onClose(cancelled, refreshPanes, refreshPanes ? null : invoker);
  }

  /**
   * Search from any page. Accepted: Search → Results. Refused on one field:
   * bring its page (and on narrow layouts the Criteria column) forward and
   * focus it; the results on screen stay.
   */
  async function startSearch() {
    await run(() => controller.start());
    const after = controller.snapshot();
    if (after.errorField != null) {
      const owner = findFieldPage(after.errorField);
      showSearchState(owner, owner === "search" ? "criteria" : view());
      dialogRef
        ?.querySelector<HTMLElement>(`[data-testid="${FIELD_CONTROL[after.errorField]}"]`)
        ?.focus();
      return;
    }
    if (after.error == null) showSearchState("search", "results");
  }

  /** The refusal message when it is about `field`, else null. */
  function fieldError(field: FindField): string | null {
    return snap().errorField === field ? snap().error : null;
  }

  /** `aria-invalid` / `aria-describedby` linking a control to its field's error. */
  function invalidProps(field: FindField, errorId: string) {
    const invalid = fieldError(field) != null;
    return { "aria-invalid": invalid, "aria-describedby": invalid ? errorId : undefined };
  }

  /** Change draft criteria and repaint. */
  function edit(partial: Partial<FindFormState>) {
    controller.setForm(partial);
    setTick((n) => n + 1);
  }

  /** Pin both case boxes to what they show before one of them changes, so
   *  name and content case stay independent (see `contentMatchCase`). */
  function setCase(which: "name" | "content", checked: boolean) {
    const contentCase = form().contentMatchCase ?? form().matchCase;
    edit(
      which === "name"
        ? { matchCase: checked, contentMatchCase: contentCase }
        : { contentMatchCase: checked },
    );
  }

  /** Name mode radios keep the legacy regex flag in step (it wins on the wire). */
  function chooseNameMode(mode: FindNameMode) {
    edit({ nameMode: mode, regex: mode === "regex" });
  }

  /** The name mode the draft asks for (the legacy regex flag wins). */
  const nameMode = (): FindNameMode => (form().regex ? "regex" : form().nameMode);

  /** Selected folders cannot apply: the active pane has nothing selected. */
  const noSelection = () => snap().selectedCount === 0;

  /**
   * Jump is the action the dialog is about while hits are on screen; on
   * every other page (or with no hits) Search / Stop search is. Exactly one
   * visible button carries the primary treatment.
   */
  const jumpIsPrimary = () => hasHits() && resultsShown(page(), view());

  /** Scope change: the current folder is the active pane's, refilled. */
  function chooseScope(scope: FindScope) {
    if (scope === "current_pane" && props.activePanePath != null) {
      controller.setForm({ scope, root: props.activePanePath });
    } else {
      controller.setForm({ scope });
    }
    setTick((n) => n + 1);
  }

  /** Search in shows the folder only for scopes that search one typed folder. */
  function paneResolvedScope(): boolean {
    return form().scope === "both_panes" || form().scope === "selected_folders";
  }

  function onFormSubmit(event: Event) {
    event.preventDefault();
    void startSearch();
  }

  /** Folders the submitted search resolved to — the location basis. */
  function submittedRoots(): string[] {
    const submitted = snap().query;
    if (submitted == null) return [];
    const roots = submitted.roots?.map((root) => root.path.text) ?? [];
    return roots.length > 0 ? roots : [submitted.root.text];
  }

  /** The highlighted hit: the cursor when it is on this page, else the first. */
  function highlighted(): FindResultHit | null {
    const hits = snap().hits;
    const cursor = snap().cursorHit;
    return hits.find((hit) => hit.hit === cursor) ?? hits[0] ?? null;
  }

  /** The DOM id of a hit's option — the listbox's active descendant. */
  const optionId = (hit: number) => `find-option-${hit}`;

  /** Put the cursor on a hit — locally at once, and in core by hit id. */
  function moveCursor(hit: number) {
    void controller
      .setCursor(hit)
      .catch((err) => console.error("find.set_cursor failed", err));
    setTick((n) => n + 1);
  }

  function stepCursor(delta: 1 | -1) {
    const hits = snap().hits;
    const current = highlighted();
    if (current == null) return;
    const at = hits.indexOf(current);
    const next = hits[Math.min(hits.length - 1, Math.max(0, at + delta))];
    if (next != null && next.hit !== snap().cursorHit) moveCursor(next.hit);
  }

  /** A walk the backend still owns: started, not complete, not failed. */
  function searching(): boolean {
    const s = snap();
    return !s.complete && !s.failed && (s.polling || s.loading);
  }

  /** Where the find stands (ready, searching, stopped, complete, …). */
  const viewState = () => findViewState(snap());

  /** The hit list is on screen unless a state panel speaks for it. */
  const listShown = () => !["ready", "empty", "failed", "error"].includes(viewState());

  /** Gaps in what the search covered, one label per reason — none for a
   *  failed search, whose failure is its own state. */
  const gapReasons = () => {
    const coverage = snap().coverage;
    return coverage == null || viewState() === "failed" ? [] : coverageReasons(coverage);
  };

  /** Retry repeats the submitted search: possible once one was recorded. */
  const canRetry = () => snap().retryable;

  async function retrySearch() {
    try {
      await run(() => controller.retry());
    } catch (err) {
      console.error("find retry failed", err);
    }
  }

  async function loadSkipped(offset: number) {
    try {
      await run(() => controller.loadSkipped(offset));
    } catch (err) {
      console.error("find skipped details failed", err);
    }
  }

  async function toggleSkipped() {
    const open = !skippedOpen();
    setSkippedOpen(open);
    if (open) await loadSkipped(0);
  }

  /** Hits on screen — drives the one-primary-button rule and Jump/Feed. */
  function hasHits(): boolean {
    return !snap().failed && snap().hits.length > 0;
  }

  async function jumpTo(hit: FindResultHit | null) {
    if (hit == null || snap().failed) return;
    setBusy(true);
    try {
      await controller.jump(hit.hit);
      requestClose(false, true);
    } catch (err) {
      setTick((n) => n + 1);
      setBusy(false);
      console.error("find.jump failed", err);
    }
  }

  function copyHighlightedPath() {
    const hit = highlighted();
    if (hit == null) return;
    void copyDisplayedPath(hit.path).catch((err) => console.error("copy path failed", err));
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
    if (s.offset + s.hits.length >= s.filtered) return;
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
    const target = event.target as HTMLElement | null;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      // Hits move only while the results are on screen (the Search page, and
      // its Results view in the narrow layout) — never a hidden cursor. Tabs
      // own their arrows, and inside a select or a number field arrows
      // change the value, not the hit.
      if (!resultsShown(page(), view())) return;
      if (target?.closest("select, [role='tablist'], input[type='number']")) {
        return;
      }
      event.preventDefault();
      stepCursor(event.key === "ArrowDown" ? 1 : -1);
      return;
    }
    if (event.key === "Enter") {
      // Enter in a criteria form submits it (onFormSubmit); Enter on the
      // result list jumps to the highlighted hit. Anywhere else (a button,
      // a tab) Enter keeps its native meaning.
      if (!target?.closest("[data-testid='find-results']")) return;
      event.preventDefault();
      event.stopPropagation();
      void jumpTo(highlighted());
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
      <header class="shell-overlay__header find-overlay__header">
        <h2 class="shell-overlay__title">Find files</h2>
        <button
          type="button"
          class="find-overlay__close"
          data-testid="find-close"
          aria-label="Close Find dialog"
          title="Close — the search and its results are kept"
          onClick={() => requestClose(false)}
        >
          <Glyph name="close" class="find-overlay__close-icon" />
        </button>
      </header>

      <div
        class="find-overlay__tabs"
        role="tablist"
        aria-label="Find pages"
        onKeyDown={onTabsKeyDown}
      >
        <button
          type="button"
          role="tab"
          ref={(el) => {
            tabRefs.search = el;
          }}
          id="find-tab-search"
          class="find-overlay__tab"
          data-testid="find-tab-search"
          aria-selected={page() === "search"}
          aria-controls="find-page-search"
          tabIndex={page() === "search" ? 0 : -1}
          onClick={() => selectPage("search")}
        >
          Search
        </button>
        <button
          type="button"
          role="tab"
          ref={(el) => {
            tabRefs.advanced = el;
          }}
          id="find-tab-advanced"
          class="find-overlay__tab"
          data-testid="find-advanced-toggle"
          aria-selected={page() === "advanced"}
          aria-controls="find-page-advanced"
          tabIndex={page() === "advanced" ? 0 : -1}
          onClick={() => selectPage("advanced")}
        >
          Advanced
          <Show when={advancedOptionCount(form()) > 0}>
            <span class="find-overlay__tab-count">{` · ${advancedOptionCount(form())}`}</span>
          </Show>
        </button>
        <button
          type="button"
          role="tab"
          ref={(el) => {
            tabRefs.saved = el;
          }}
          id="find-tab-saved"
          class="find-overlay__tab"
          data-testid="find-tab-saved"
          aria-selected={page() === "saved"}
          aria-controls="find-page-saved"
          tabIndex={page() === "saved" ? 0 : -1}
          onClick={() => selectPage("saved")}
        >
          Saved searches
        </button>
      </div>

      <div class="find-overlay__pages">
        <section
          id="find-page-search"
          class="find-overlay__page find-overlay__search"
          role="tabpanel"
          aria-labelledby="find-tab-search"
          data-view={view()}
          hidden={page() !== "search"}
        >
          <div
            class="find-overlay__views"
            role="tablist"
            aria-label="Search sections"
            onKeyDown={onViewsKeyDown}
          >
            <button
              type="button"
              role="tab"
              id="find-view-criteria"
              class="find-overlay__view"
              aria-selected={view() === "criteria"}
              aria-controls="find-criteria"
              tabIndex={view() === "criteria" ? 0 : -1}
              onClick={() => showSearchState("search", "criteria")}
            >
              Criteria
            </button>
            <button
              type="button"
              role="tab"
              id="find-view-results"
              class="find-overlay__view"
              aria-selected={view() === "results"}
              aria-controls="find-results-region"
              tabIndex={view() === "results" ? 0 : -1}
              onClick={() => showSearchState("search", "results")}
            >
              {`Results (${snap().total})`}
            </button>
          </div>

          <div class="find-overlay__columns">
            <form
              id="find-criteria"
              class="find-overlay__criteria"
              data-testid="find-form"
              aria-label="Search criteria"
              onSubmit={onFormSubmit}
            >
              <div class="find-overlay__field">
                <label class="find-overlay__label" for="find-name-input">
                  File name
                </label>
                <input
                  id="find-name-input"
                  ref={nameInputRef}
                  class="shell-overlay__filter find-overlay__control"
                  type="text"
                  placeholder="*.rs; README*"
                  value={form().name}
                  data-testid="find-name-input"
                  disabled={busy()}
                  {...invalidProps("name", "find-name-error")}
                  onInput={(e) => edit({ name: e.currentTarget.value })}
                />
                <Show when={fieldError("name")}>
                  {(message) => (
                    <p class="find-overlay__field-error" id="find-name-error" data-testid="find-name-error" role="alert">
                      {message()}
                    </p>
                  )}
                </Show>
              </div>

              <div class="find-overlay__field">
                <label class="find-overlay__label" for="find-content-input">
                  Containing text
                </label>
                <input
                  id="find-content-input"
                  class="shell-overlay__filter find-overlay__control"
                  type="text"
                  placeholder="text inside files…"
                  value={form().content}
                  data-testid="find-content-input"
                  disabled={busy()}
                  {...invalidProps("content", "find-content-error")}
                  onInput={(e) => edit({ content: e.currentTarget.value })}
                />
                <Show when={fieldError("content")}>
                  {(message) => (
                    <p class="find-overlay__field-error" id="find-content-error" data-testid="find-content-error" role="alert">
                      {message()}
                    </p>
                  )}
                </Show>
              </div>

              <div class="find-overlay__field">
                <label class="find-overlay__label" for="find-scope">
                  Search scope
                </label>
                <select
                  id="find-scope"
                  class="find-overlay__select"
                  data-testid="find-scope"
                  value={form().scope}
                  disabled={busy()}
                  aria-invalid={fieldError("scope") != null}
                  aria-describedby={fieldError("scope") != null ? "find-scope-error" : undefined}
                  onChange={(e) => chooseScope(e.currentTarget.value as FindScope)}
                >
                  <For each={SCOPE_CHOICES}>
                    {(choice) => {
                      // Selected folders needs a selection; say why it is off.
                      const unavailable = () => choice.value === "selected_folders" && noSelection();
                      return (
                        <option value={choice.value} disabled={unavailable()}>
                          {unavailable() ? `${choice.label} (none selected)` : choice.label}
                        </option>
                      );
                    }}
                  </For>
                </select>
                <Show when={fieldError("scope")}>
                  {(message) => (
                    <p class="find-overlay__field-error" id="find-scope-error" data-testid="find-scope-error" role="alert">
                      {message()}
                    </p>
                  )}
                </Show>
              </div>

              <div class="find-overlay__field">
                <label class="find-overlay__label" for="find-max-depth">
                  Maximum depth
                </label>
                <input
                  id="find-max-depth"
                  class="shell-overlay__filter find-overlay__control"
                  type="number"
                  min="0"
                  placeholder="Unlimited"
                  title="0 searches only the folder's own entries; empty means unlimited"
                  value={form().maxDepth}
                  data-testid="find-max-depth"
                  disabled={busy()}
                  aria-invalid={fieldError("maxDepth") != null}
                  aria-describedby={fieldError("maxDepth") != null ? "find-max-depth-error" : undefined}
                  onInput={(e) => {
                    controller.setForm({ maxDepth: e.currentTarget.value });
                    setTick((n) => n + 1);
                  }}
                />
                <Show when={fieldError("maxDepth")}>
                  {(message) => (
                    <p class="find-overlay__field-error" id="find-max-depth-error" data-testid="find-max-depth-error" role="alert">
                      {message()}
                    </p>
                  )}
                </Show>
              </div>

              <div class="find-overlay__field">
                <label class="find-overlay__label" for="find-root-input">
                  Search in
                </label>
                <div class="find-overlay__root-row">
                  <input
                    id="find-root-input"
                    class="shell-overlay__filter find-overlay__control"
                    type="text"
                    value={paneResolvedScope() ? "" : form().root}
                    placeholder={
                      form().scope === "both_panes"
                        ? "Both pane folders — resolved when you search"
                        : form().scope === "selected_folders"
                          ? "Selected folders — resolved when you search"
                          : "Folder to search"
                    }
                    data-testid="find-root-input"
                    disabled={busy()}
                    aria-invalid={fieldError("root") != null}
                    aria-describedby={fieldError("root") != null ? "find-root-error" : undefined}
                    onInput={(e) => {
                      // Typing a folder is choosing a custom location.
                      controller.setForm({ root: e.currentTarget.value, scope: "custom" });
                      setTick((n) => n + 1);
                    }}
                  />
                  <button
                    type="button"
                    class="find-overlay__quiet-btn"
                    data-testid="find-root-current"
                    disabled={busy() || props.activePanePath == null}
                    title="Search the active pane's folder"
                    onClick={() => chooseScope("current_pane")}
                  >
                    Current pane
                  </button>
                </div>
                <Show when={fieldError("root")}>
                  {(message) => (
                    <p class="find-overlay__field-error" id="find-root-error" data-testid="find-root-error" role="alert">
                      {message()}
                    </p>
                  )}
                </Show>
              </div>

              <div class="find-overlay__field">
                <label class="find-overlay__label" for="find-file-type">
                  File type
                </label>
                <select
                  id="find-file-type"
                  class="find-overlay__select"
                  data-testid="find-file-type"
                  value={form().fileType}
                  disabled={busy()}
                  title={typesError() != null ? `File types could not be loaded: ${typesError()}` : undefined}
                  aria-invalid={fieldError("fileType") != null}
                  aria-describedby={fieldError("fileType") != null ? "find-file-type-error" : undefined}
                  onChange={(e) => {
                    controller.setForm({ fileType: e.currentTarget.value });
                    setTick((n) => n + 1);
                  }}
                >
                  <option value="">Any type</option>
                  <For each={snap().extensionGroups}>
                    {(group) => <option value={group.id}>{group.label}</option>}
                  </For>
                </select>
                <Show when={fieldError("fileType")}>
                  {(message) => (
                    <p class="find-overlay__field-error" id="find-file-type-error" data-testid="find-file-type-error" role="alert">
                      {message()}
                    </p>
                  )}
                </Show>
              </div>

              {/* Active Advanced options, so criteria on another page are
                  never invisible from Search; opens Advanced. */}
              <button
                type="button"
                class="find-overlay__advanced-summary"
                data-testid="find-advanced-summary"
                hidden={advancedSummary(form()).length === 0}
                title={`Advanced: ${advancedSummary(form()).join(" · ")}`}
                onClick={() => selectPage("advanced", true)}
              >
                {`Advanced: ${advancedSummary(form()).join(" · ")}`}
              </button>

              {/* Enter in any field starts the search: implicit submission
                  needs a submit button in the form; the visible Search/Stop
                  lives in the shared footer. */}
              <button type="submit" class="find-overlay__submit" tabIndex={-1} />
            </form>

            <section
              id="find-results-region"
              class="find-overlay__results"
              aria-label="Search results"
            >
              {/* What the results on screen were searched for — the
                  SUBMITTED query core recorded, never the draft; the status
                  and counts are the footer's alone. */}
              <div class="find-overlay__summary">
                <Show
                  when={snap().query}
                  fallback={<span class="find-overlay__summary-text">No search yet</span>}
                >
                  {(submitted) => {
                    const locations = () => submittedLocations(submitted());
                    const first = () => locations()[0]!;
                    return (
                      <>
                        <p
                          class="find-overlay__summary-text find-overlay__submitted"
                          data-testid="find-submitted-summary"
                        >
                          {submittedSummary(submitted()).join(" · ")}
                          {" in "}
                          <span
                            class="find-overlay__location"
                            classList={{ "find-overlay__location--remote": first().remote }}
                            data-testid="find-submitted-location"
                            title={first().path}
                          >
                            {first().label}
                          </span>
                          <Show when={locations().length > 1}>
                            <span
                              class="find-overlay__location-more"
                              title={locations().map((location) => location.path).join("\n")}
                            >
                              {` + ${locations().length - 1} more`}
                            </span>
                          </Show>
                        </p>
                        <button
                          type="button"
                          class="find-overlay__quiet-btn"
                          data-testid="find-copy-location"
                          title={`Copy ${locations().map((location) => location.path).join(", ")}`}
                          onClick={() =>
                            void copyDisplayedPath(
                              locations().map((location) => location.path).join("\n"),
                            ).catch((err) => console.error("copy location failed", err))
                          }
                        >
                          Copy location
                        </button>
                      </>
                    );
                  }}
                </Show>
                <Show when={snap().draftChanged}>
                  <span
                    class="find-overlay__draft-changed"
                    data-testid="find-draft-changed"
                    role="status"
                  >
                    Criteria changed — search to apply
                  </span>
                </Show>
                <button
                  type="button"
                  class="find-overlay__quiet-btn find-overlay__edit-criteria"
                  data-testid="find-edit-criteria"
                  onClick={editCriteria}
                >
                  Edit criteria
                </button>
              </div>

              {/* One line, always: the label stays put and the in-progress
                  directory truncates (see the footer). */}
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

              {/* The search failed, or nothing could be read: the cause and a
                  Retry of the SUBMITTED search — never an empty success. */}
              <Show when={viewState() === "failed" || viewState() === "error"}>
                <div
                  class="shell-overlay__error find-overlay__error"
                  data-testid="find-error"
                  role="alert"
                >
                  <span class="find-overlay__notice-text">
                    {viewState() === "failed"
                      ? `Search failed: ${snap().error ?? "no cause reported"}`
                      : `Request failed: ${snap().error ?? ""}`}
                  </span>
                  <Show when={canRetry()}>
                    <button
                      type="button"
                      class="find-overlay__quiet-btn"
                      data-testid="find-retry"
                      disabled={busy()}
                      onClick={() => void retrySearch()}
                    >
                      Retry
                    </button>
                  </Show>
                </div>
              </Show>

              {/* A refresh failed: the rows below are the last good answer. */}
              <Show when={snap().stale}>
                <div class="find-overlay__notice" data-testid="find-stale" role="status">
                  <span class="find-overlay__notice-text">
                    {`Couldn't refresh these results (${snap().error ?? "unknown error"}); they may be out of date.`}
                  </span>
                  <button
                    type="button"
                    class="find-overlay__quiet-btn"
                    data-testid="find-refresh"
                    disabled={busy()}
                    onClick={() => void run(() => controller.refresh())}
                  >
                    Retry
                  </button>
                </div>
              </Show>

              {/* Gaps in what was searched, by reason, with the details. */}
              <Show when={gapReasons().length > 0}>
                <div class="find-overlay__notice" data-testid="find-coverage" role="note">
                  <span class="find-overlay__notice-text" title={gapReasons().join(" · ")}>
                    {`Not everything was searched: ${gapReasons().join(" · ")}`}
                  </span>
                  <button
                    type="button"
                    class="find-overlay__quiet-btn"
                    data-testid="find-skipped-toggle"
                    aria-pressed={skippedOpen()}
                    aria-controls="find-skipped-list"
                    onClick={() => void toggleSkipped()}
                  >
                    Skipped items
                  </button>
                </div>
                <Show when={skippedOpen() ? snap().skipped : null}>
                  {(skipped) => (
                    <div class="find-overlay__skipped" id="find-skipped-list">
                      <ul class="find-overlay__skipped-list" data-testid="find-skipped" aria-label="Skipped items">
                        <For each={skipped().entries}>
                          {(entry) => (
                            <li title={entry.failure?.reason ?? entry.path.text}>
                              {`${entry.path.text} — ${SKIP_REASON_LABEL[entry.reason]}`}
                            </li>
                          )}
                        </For>
                      </ul>
                      <Show when={skipped().entries.length < skipped().retained}>
                        <button
                          type="button"
                          class="find-overlay__quiet-btn"
                          data-testid="find-skipped-more"
                          onClick={() => void loadSkipped(skipped().entries.length)}
                        >
                          Show more
                        </button>
                      </Show>
                      <Show when={skipped().more_not_retained}>
                        <p class="find-overlay__hint">
                          {`${skipped().total} were skipped in all; only the first ${skipped().retained} are listed.`}
                        </p>
                      </Show>
                    </div>
                  )}
                </Show>
              </Show>

              <Show when={viewState() === "ready"}>
                <p class="find-overlay__state" data-testid="find-state-ready">
                  Enter what to look for and press Search.
                </p>
              </Show>
              <Show when={viewState() === "empty"}>
                <div class="find-overlay__state" data-testid="find-state-empty">
                  <p class="find-overlay__state-text">
                    {`No matches in ${snap().query != null ? submittedLocations(snap().query!).map((l) => l.label).join(", ") : "the searched folders"}.`}
                  </p>
                  <button
                    type="button"
                    class="find-overlay__quiet-btn"
                    data-testid="find-empty-edit"
                    onClick={editCriteria}
                  >
                    Edit criteria
                  </button>
                </div>
              </Show>

              <div class="find-overlay__head" aria-hidden="true" hidden={!listShown()}>
                <span />
                <span>Name</span>
                <span class="find-overlay__head-location">Location</span>
                <span class="find-overlay__head-cell--right">Size</span>
                <span class="find-overlay__head-cell--right find-overlay__head-modified">
                  Modified
                </span>
              </div>
              <ul
                ref={listRef}
                class="shell-overlay__list find-overlay__list"
                role="listbox"
                aria-label={snap().stale ? "Matches (not refreshed)" : "Matches"}
                data-testid="find-results"
                data-stale={snap().stale ? "true" : undefined}
                aria-activedescendant={highlighted() != null ? optionId(highlighted()!.hit) : undefined}
                hidden={!listShown()}
                tabIndex={0}
                onScroll={onScrollerScroll}
              >
                <For each={snap().failed ? [] : snap().hits}>
                  {(hit) => {
                    const location = () => relativeHitLocation(hit.path, submittedRoots());
                    const isCursor = () => highlighted()?.hit === hit.hit;
                    return (
                      <li
                        class="shell-overlay__row find-overlay__hit"
                        classList={{
                          "find-overlay__hit--cursor": isCursor(),
                          "find-overlay__hit--stale": snap().stale,
                        }}
                        role="option"
                        id={optionId(hit.hit)}
                        aria-selected={isCursor()}
                        data-testid={`find-hit-${hit.hit}`}
                        title={hit.path}
                        onClick={() => moveCursor(hit.hit)}
                        onDblClick={() => void jumpTo(hit)}
                      >
                        <HitIcon hit={hit} />
                        <span class="find-overlay__hit-main">
                          <HitName hit={hit} submitted={snap().query} />
                          <span class="find-overlay__hit-sub">{location()}</span>
                        </span>
                        <span class="find-overlay__hit-location">{location()}</span>
                        <span class="find-overlay__hit-size">
                          {hit.is_dir ? "—" : formatBytes(hit.size)}
                        </span>
                        <span class="find-overlay__hit-modified">
                          {formatModified(hit.mtime)}
                        </span>
                      </li>
                    );
                  }}
                </For>
              </ul>

              <div class="find-overlay__result-actions">
                <button
                  type="button"
                  class="shell-overlay__btn"
                  data-testid="find-copy-path"
                  disabled={!hasHits()}
                  title={highlighted()?.path ?? ""}
                  onClick={copyHighlightedPath}
                >
                  Copy path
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
                    "shell-overlay__btn--primary": jumpIsPrimary(),
                  }}
                  data-testid="find-jump"
                  disabled={busy() || !hasHits()}
                  onClick={() => void jumpTo(highlighted())}
                >
                  Jump
                </button>
              </div>
            </section>
          </div>
        </section>

        <section
          id="find-page-advanced"
          class="find-overlay__page find-overlay__settings"
          role="tabpanel"
          aria-labelledby="find-tab-advanced"
          hidden={page() !== "advanced"}
        >
          <form
            class="find-overlay__settings-grid"
            data-testid="find-advanced-form"
            aria-label="Advanced criteria"
            onSubmit={onFormSubmit}
          >
            <fieldset class="find-overlay__group">
              <legend class="find-overlay__group-title">Name matching</legend>
              <div class="find-overlay__field">
                <span class="find-overlay__label" id="find-name-mode-label">
                  Pattern
                </span>
                <div class="find-overlay__radios" role="radiogroup" aria-labelledby="find-name-mode-label">
                  <label class="find-overlay__check" title="Part of the name; * and ? make it a wildcard">
                    <input
                      type="radio"
                      name="find-name-mode"
                      value="text"
                      data-testid="find-name-mode-text"
                      checked={nameMode() === "text"}
                      disabled={busy()}
                      onChange={() => chooseNameMode("text")}
                    />
                    Text
                  </label>
                  <label class="find-overlay__check" title="The whole name: * any run, ? one character">
                    <input
                      type="radio"
                      name="find-name-mode"
                      value="wildcard"
                      data-testid="find-name-mode-wildcard"
                      checked={nameMode() === "wildcard"}
                      disabled={busy()}
                      onChange={() => chooseNameMode("wildcard")}
                    />
                    Wildcards
                  </label>
                  <label class="find-overlay__check" title="The whole name, literally">
                    <input
                      type="radio"
                      name="find-name-mode"
                      value="exact"
                      data-testid="find-name-mode-exact"
                      checked={nameMode() === "exact"}
                      disabled={busy()}
                      onChange={() => chooseNameMode("exact")}
                    />
                    Exact name
                  </label>
                  <label class="find-overlay__check" title="A regular expression, anywhere in the name">
                    <input
                      type="radio"
                      name="find-name-mode"
                      value="regex"
                      data-testid="find-regex"
                      checked={nameMode() === "regex"}
                      disabled={busy()}
                      onChange={() => chooseNameMode("regex")}
                    />
                    Regex
                  </label>
                </div>
              </div>
              <div class="find-overlay__field">
                <label class="find-overlay__label" for="find-name-target">
                  Match against
                </label>
                <select
                  id="find-name-target"
                  class="find-overlay__select"
                  data-testid="find-name-target"
                  value={form().nameTarget}
                  disabled={busy()}
                  onChange={(e) => edit({ nameTarget: e.currentTarget.value as FindNameTarget })}
                >
                  <option value="name">File name</option>
                  <option value="relative_path">Path below the search folder</option>
                </select>
              </div>
              <label class="find-overlay__check">
                <input
                  type="checkbox"
                  data-testid="find-match-case"
                  checked={form().matchCase}
                  disabled={busy()}
                  onChange={(e) => setCase("name", e.currentTarget.checked)}
                />
                Match case
              </label>
            </fieldset>

            <fieldset class="find-overlay__group">
              <legend class="find-overlay__group-title">Content matching</legend>
              <div class="find-overlay__field">
                <label class="find-overlay__label" for="find-content-mode">
                  Files
                </label>
                <select
                  id="find-content-mode"
                  class="find-overlay__select"
                  data-testid="find-content-mode"
                  value={form().contentMode}
                  disabled={busy()}
                  aria-describedby="find-content-hint"
                  onChange={(e) => edit({ contentMode: e.currentTarget.value as FindContentMode })}
                >
                  <option value="contains">Contain the text</option>
                  <option value="not_contains">Do not contain the text</option>
                  <option value="regex">Match a regular expression</option>
                </select>
              </div>
              <div class="find-overlay__options">
                <label class="find-overlay__check">
                  <input
                    type="checkbox"
                    data-testid="find-content-match-case"
                    checked={form().contentMatchCase ?? form().matchCase}
                    disabled={busy()}
                    onChange={(e) => setCase("content", e.currentTarget.checked)}
                  />
                  Match case
                </label>
                <label class="find-overlay__check">
                  <input
                    type="checkbox"
                    data-testid="find-whole-words"
                    checked={form().wholeWords}
                    disabled={busy()}
                    onChange={(e) => edit({ wholeWords: e.currentTarget.checked })}
                  />
                  Whole words
                </label>
              </div>
              <p class="find-overlay__hint" id="find-content-hint">
                Applies when Containing text is set on Search.
              </p>
            </fieldset>

            <fieldset class="find-overlay__group">
              <legend class="find-overlay__group-title">Entries</legend>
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
                    onClick={() => edit({ target: "files" })}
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
                    onClick={() => edit({ target: "dirs" })}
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
                    onClick={() => edit({ target: "all" })}
                  >
                    All
                  </button>
                </div>
              </div>
              <div class="find-overlay__field">
                <label class="find-overlay__label" for="find-hidden">
                  Hidden entries
                </label>
                <select
                  id="find-hidden"
                  class="find-overlay__select"
                  data-testid="find-hidden"
                  value={form().hidden}
                  disabled={busy()}
                  onChange={(e) => edit({ hidden: e.currentTarget.value as FindHidden })}
                >
                  <option value="include">Include hidden entries</option>
                  <option value="exclude">Leave out hidden entries</option>
                </select>
              </div>
            </fieldset>

            <fieldset class="find-overlay__group">
              <legend class="find-overlay__group-title">Size &amp; modified date</legend>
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
                    {...invalidProps("sizeMin", "find-size-error")}
                    onInput={(e) => edit({ sizeMin: e.currentTarget.value })}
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
                    {...invalidProps("sizeMax", "find-size-error")}
                    onInput={(e) => edit({ sizeMax: e.currentTarget.value })}
                  />
                </div>
                <Show when={fieldError("sizeMin") ?? fieldError("sizeMax")}>
                  {(message) => (
                    <p class="find-overlay__field-error" id="find-size-error" data-testid="find-size-error" role="alert">
                      {message()}
                    </p>
                  )}
                </Show>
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
                  {...invalidProps("modified", "find-modified-error")}
                  onChange={(e) => edit({ modified: e.currentTarget.value as FindModifiedChoice })}
                >
                  <For each={MODIFIED_CHOICES}>
                    {(choice) => (
                      <option value={choice.value}>{choice.label}</option>
                    )}
                  </For>
                </select>
                <Show when={form().modified === "within" || form().modified === "older_than"}>
                  <div class="find-overlay__size-row" role="group" aria-label="Age">
                    <input
                      class="shell-overlay__filter"
                      type="text"
                      inputMode="numeric"
                      placeholder="e.g. 3"
                      aria-label="Age"
                      value={form().modifiedAmount}
                      data-testid="find-modified-amount"
                      disabled={busy()}
                      {...invalidProps("modifiedAmount", "find-modified-error")}
                      onInput={(e) => edit({ modifiedAmount: e.currentTarget.value })}
                    />
                    <select
                      class="find-overlay__select"
                      aria-label="Age unit"
                      data-testid="find-modified-unit"
                      value={form().modifiedUnit}
                      disabled={busy()}
                      onChange={(e) => edit({ modifiedUnit: e.currentTarget.value as FindAgeUnit })}
                    >
                      <For each={AGE_UNITS}>
                        {(unit) => <option value={unit.value}>{unit.label}</option>}
                      </For>
                    </select>
                  </div>
                </Show>
                <Show when={form().modified === "range"}>
                  <div class="find-overlay__size-row" role="group" aria-label="Date range (local time)">
                    <input
                      class="shell-overlay__filter"
                      type="date"
                      aria-label="From (first day included)"
                      value={form().modifiedFrom}
                      data-testid="find-modified-from"
                      disabled={busy()}
                      {...invalidProps("modifiedFrom", "find-modified-error")}
                      onInput={(e) => edit({ modifiedFrom: e.currentTarget.value })}
                    />
                    <span class="find-overlay__size-sep" aria-hidden="true">
                      –
                    </span>
                    <input
                      class="shell-overlay__filter"
                      type="date"
                      aria-label="To (last day included)"
                      value={form().modifiedTo}
                      data-testid="find-modified-to"
                      disabled={busy()}
                      {...invalidProps("modifiedTo", "find-modified-error")}
                      onInput={(e) => edit({ modifiedTo: e.currentTarget.value })}
                    />
                  </div>
                </Show>
                <Show
                  when={
                    fieldError("modified") ??
                    fieldError("modifiedAmount") ??
                    fieldError("modifiedFrom") ??
                    fieldError("modifiedTo")
                  }
                >
                  {(message) => (
                    <p class="find-overlay__field-error" id="find-modified-error" data-testid="find-modified-error" role="alert">
                      {message()}
                    </p>
                  )}
                </Show>
              </div>
            </fieldset>

            <fieldset class="find-overlay__group">
              <legend class="find-overlay__group-title">Exclusions</legend>
              <div class="find-overlay__field">
                <label class="find-overlay__label" for="find-exclude-files">
                  Skip files named
                </label>
                <input
                  id="find-exclude-files"
                  class="shell-overlay__filter find-overlay__control"
                  type="text"
                  placeholder="*.log; *.tmp"
                  value={form().excludeFiles}
                  data-testid="find-exclude-files"
                  disabled={busy()}
                  {...invalidProps("excludeFiles", "find-exclude-files-error")}
                  onInput={(e) => edit({ excludeFiles: e.currentTarget.value })}
                />
                <Show when={fieldError("excludeFiles")}>
                  {(message) => (
                    <p class="find-overlay__field-error" id="find-exclude-files-error" data-testid="find-exclude-files-error" role="alert">
                      {message()}
                    </p>
                  )}
                </Show>
              </div>
              <div class="find-overlay__field">
                <label class="find-overlay__label" for="find-exclude-folders">
                  Skip folders named
                </label>
                <div class="find-overlay__root-row">
                  <input
                    id="find-exclude-folders"
                    class="shell-overlay__filter find-overlay__control"
                    type="text"
                    placeholder="build; dist"
                    title="Skipped folders are not searched at all"
                    value={form().excludeFolders}
                    data-testid="find-exclude-folders"
                    disabled={busy()}
                    {...invalidProps("excludeFolders", "find-exclude-folders-error")}
                    onInput={(e) => edit({ excludeFolders: e.currentTarget.value })}
                  />
                  <button
                    type="button"
                    class="find-overlay__quiet-btn"
                    data-testid="find-exclude-preset"
                    disabled={busy()}
                    title="Add .git, node_modules and target"
                    onClick={() =>
                      edit({ excludeFolders: withCommonProjectExclusions(form().excludeFolders) })
                    }
                  >
                    Common project folders
                  </button>
                </div>
                <Show when={fieldError("excludeFolders")}>
                  {(message) => (
                    <p class="find-overlay__field-error" id="find-exclude-folders-error" data-testid="find-exclude-folders-error" role="alert">
                      {message()}
                    </p>
                  )}
                </Show>
              </div>
              <p class="find-overlay__hint">
                Names separated by semicolons; * and ? are wildcards.
              </p>
            </fieldset>

            <button type="submit" class="find-overlay__submit" tabIndex={-1} />
          </form>
        </section>

        <section
          id="find-page-saved"
          class="find-overlay__page find-overlay__settings"
          role="tabpanel"
          aria-labelledby="find-tab-saved"
          hidden={page() !== "saved"}
        >
          <div class="find-overlay__saved" data-testid="find-saved-page">
            <h3 class="find-overlay__page-title">Saved searches</h3>
            <p class="find-overlay__page-intro">
              Saving and loading criteria is not available in this dialog yet.
              Searching from here uses the criteria on the Search and Advanced
              pages; your current results stay as they are.
            </p>
          </div>
        </section>
      </div>

      <div class="shell-overlay__actions find-overlay__footer-bar">
        {/* One line, always: the label stays put and the in-progress
            directory truncates (leading ellipsis keeps the visible end — the
            directory actually being listed). `title` carries the full text. */}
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
        <div class="find-overlay__footer-actions">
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
            class="shell-overlay__btn find-overlay__search-btn"
            classList={{
              "shell-overlay__btn--primary": !jumpIsPrimary(),
            }}
            data-testid="find-start"
            disabled={busy()}
            onClick={() =>
              searching()
                ? void run(() => controller.stop())
                : void startSearch()
            }
          >
            {searching() ? "Stop search" : "Search"}
          </button>
        </div>
      </div>
    </dialog>
  );
}
