/**
 * Pure find-panel controller — form state, bounded polling (~250 ms while
 * open until complete) of `Query::FindStatus` plus one `Query::FindResults`
 * page of the reported session, window paging, a result cursor held by
 * stable hit id, and honest Failed-root footer state. No DOM; overlay chrome
 * is FindOverlay.tsx.
 * Jump / feed / dismiss helpers live here so close wiring stays
 * unit-testable without rendering Solid (same split as viewer.ts).
 *
 * The form covers the full power-search surface (`find.start` args): name
 * patterns, content, root, match-case / regex / whole-words flags, entry
 * target, size bounds with K/M/G suffixes, modified-within window, and a
 * max walk depth. {@link buildFindStartArgs} marshals only non-default
 * fields onto the wire and refuses malformed size/depth input before any
 * dispatch leaves the shell.
 */
import type {
  Command,
  EnumerationPhase,
  FindAgeUnit,
  FindContentMode,
  FindCoverage,
  FindExtensionGroup,
  FindHidden,
  FindModified,
  FindNameMode,
  FindNameTarget,
  FindOutcome,
  FindQueryInfo,
  FindResultHit,
  FindResultsPage,
  FindScope,
  FindSkippedPage,
  FindSkipReason,
  FindStatus,
  Query,
  QueryResult,
} from "../generated/api";
import { formatBytes } from "../panel/format";
import { remoteEndpointLabel, remoteProtocolLabel } from "../panel/recoveryPane";

/**
 * Page size for every `Query::FindResults` request.
 *
 * Matches the CLI `query find` / `ls` default (length 50) so desktop and
 * headless stay on the same memory discipline — never the whole hit list.
 */
export const FIND_WINDOW_LEN = 50;

/** Poll interval while the panel is open and the find session is incomplete. */
export const FIND_POLL_MS = 250;

/** Skipped-entry details per page (core allows up to `FIND_SKIPPED_PAGE_MAX`). */
export const FIND_SKIPPED_PAGE_LEN = 50;

export type FindQueryFn = (q: Query) => Promise<QueryResult>;
export type FindDispatchFn = (command: Command) => Promise<QueryResult | null>;
/** Shell `execute(id)` — used by the dismiss-with-cancel path (`find.cancel`). */
export type FindExecuteFn = (id: string) => Promise<unknown>;

/** Entry kinds the walk may hit — the `find.start` `target` arg. */
export type FindTarget = "all" | "files" | "dirs";

/**
 * The Modified choice: `""` any time; a day count is a legacy
 * `modified_within_days` preset; `within` / `older_than` take an editable
 * age (`modifiedAmount` + `modifiedUnit`) and `range` a local calendar range
 * (`modifiedFrom` / `modifiedTo`) — core's typed `modified` criterion.
 */
export type FindModifiedChoice = "" | "1" | "7" | "30" | "365" | "within" | "older_than" | "range";

/** The legacy day-count presets of {@link FindModifiedChoice}. */
const MODIFIED_PRESETS: Record<string, string> = {
  "1": "Last 24 hours",
  "7": "Last 7 days",
  "30": "Last 30 days",
  "365": "Last 365 days",
};

/** Largest age core accepts (`helm_api::FIND_AGE_MAX_AMOUNT`). */
export const FIND_AGE_MAX_AMOUNT = 100_000;

/**
 * The opt-in "common project exclusions" preset — a mirror of
 * `helm_api::FIND_COMMON_PROJECT_EXCLUDED_FOLDERS` (which the generated
 * types do not carry); `findAdvanced.test.ts` reads the Rust constant and
 * fails if the two drift. Nothing is excluded unless the user chooses it.
 */
export const COMMON_PROJECT_EXCLUDED_FOLDERS: readonly string[] = [".git", "node_modules", "target"];

/**
 * Form fields. Size bounds and max depth stay raw strings until
 * {@link buildFindStartArgs} parses them, so what the user typed is what
 * stays on screen (and what an inline error can quote) — the same
 * draft-vs-stored split the settings text control documents.
 */
export interface FindFormState {
  name: string;
  content: string;
  /**
   * Where to search. `current_pane` / `custom` search the Search in `root`
   * (prefilled with the active pane's folder); `both_panes` and
   * `selected_folders` are resolved by core when the search is submitted.
   */
  scope: FindScope;
  /** The Search in location (one folder). */
  root: string;
  /** Extension group id from core's table (`Query::FindExtensionGroups`); `""` = any type. */
  fileType: string;
  matchCase: boolean;
  regex: boolean;
  wholeWords: boolean;
  target: FindTarget;
  /** Raw size lower bound — plain bytes or a `K`/`M`/`G` suffix ("500K"). */
  sizeMin: string;
  /** Raw size upper bound — same grammar as {@link FindFormState.sizeMin}. */
  sizeMax: string;
  modified: FindModifiedChoice;
  /** Raw max walk depth; empty means unlimited, `0` the root's own entries. */
  maxDepth: string;
  /**
   * How name parts match. The legacy `regex` flag, when set, wins (it is
   * `name_mode: regex` on the wire); the dialog keeps the two in step.
   */
  nameMode: FindNameMode;
  /** Match the pattern against the entry name or its path below the root. */
  nameTarget: FindNameTarget;
  /**
   * Content case, independent of the name's. `null` = the legacy shared
   * meaning of `matchCase` (case-sensitive name AND content) — what callers
   * that predate the split get; the dialog pins it the moment the user
   * touches either case box.
   */
  contentMatchCase: boolean | null;
  /** Contains / does not contain / regex (only with content text). */
  contentMode: FindContentMode;
  hidden: FindHidden;
  /** `;`-separated basename wildcards for files that are never hits. */
  excludeFiles: string;
  /** `;`-separated basename wildcards for folders that are not searched. */
  excludeFolders: string;
  /** Raw age for `modified: within | older_than`. */
  modifiedAmount: string;
  modifiedUnit: FindAgeUnit;
  /** First included local day (`YYYY-MM-DD`) for `modified: range`. */
  modifiedFrom: string;
  /** Last included local day (`YYYY-MM-DD`) for `modified: range`. */
  modifiedTo: string;
}

/** A criterion a validation error can be attributed to. */
export type FindField =
  | "name"
  | "content"
  | "root"
  | "maxDepth"
  | "scope"
  | "fileType"
  | "sizeMin"
  | "sizeMax"
  | "modified"
  | "modifiedAmount"
  | "modifiedFrom"
  | "modifiedTo"
  | "excludeFiles"
  | "excludeFolders";

const SEARCH_PAGE_FIELDS: ReadonlySet<FindField> = new Set<FindField>([
  "name",
  "content",
  "root",
  "maxDepth",
  "scope",
  "fileType",
]);

/** Which dialog page owns each validated field (errors reveal that page). */
export function findFieldPage(field: FindField): "search" | "advanced" {
  return SEARCH_PAGE_FIELDS.has(field) ? "search" : "advanced";
}

export interface FindSnapshot {
  form: FindFormState;
  /** Whether the Advanced (size / modified / depth) section is expanded. */
  advancedOpen: boolean;
  /** One bounded page of the session's result view, each hit with its stable id. */
  hits: FindResultHit[];
  /** Hits collected so far (`FindStatus.total`). */
  total: number;
  /** Hits in the result view the page was cut from (paging bound). */
  filtered: number;
  /** The session the hits belong to; `null` before the first answer. */
  session: number | null;
  /** The criteria core recorded at `find.start` — labels and location basis. */
  query: FindQueryInfo | null;
  /** How the walk ended so far, as core reports it. */
  outcome: FindOutcome | null;
  /** Entries the walk has visited so far — progress, not hits. */
  scanned: number;
  /** Directory the walk is currently listing; null once the walk settles. */
  currentDir: string | null;
  phase: EnumerationPhase | null;
  complete: boolean;
  /** The result cursor, by hit id; the dialog's highlighted hit. */
  cursorHit: number | null;
  offset: number;
  loading: boolean;
  error: string | null;
  /** The field `error` is about, when it is one criterion's problem. */
  errorField: FindField | null;
  /** File types core offers (`Query::FindExtensionGroups`), in display order. */
  extensionGroups: FindExtensionGroup[];
  /** True when enumeration_phase is Failed (honest failure, not "0 hits"). */
  failed: boolean;
  open: boolean;
  polling: boolean;
  /**
   * Entries selected in the active pane (`Query::SelectionSummary`), or
   * null when unknown — `0` makes the Selected folders scope unavailable.
   */
  selectedCount: number | null;
  /**
   * The draft differs from the criteria of the last search this dialog
   * submitted, so the results on screen are not what the form now says.
   * False when nothing was submitted from here (nothing to compare).
   */
  draftChanged: boolean;
  /** What the walk covered (`FindStatus.coverage`); null before an answer. */
  coverage: FindCoverage | null;
  /**
   * A refresh of the results on screen failed (`error` says why): the rows,
   * counts and query are the last good answer, shown as not refreshed.
   */
  stale: boolean;
  /** The skipped-entry details loaded so far (`Query::FindSkipped`), or null. */
  skipped: FindSkippedPage | null;
  /** {@link FindController.retry} can repeat the submitted search exactly. */
  retryable: boolean;
}

export interface FindController {
  snapshot: () => FindSnapshot;
  /**
   * Be told after every state change — including each background poll
   * application. The overlay renders from `snapshot()` behind a manual
   * tick; without this the 250 ms poll loop updated state invisibly, so a
   * long search froze at its first window (no scanned progress, and the
   * Start/Stop button kept saying Stop after completion until any click
   * happened to repaint). Returns the unsubscribe.
   */
  subscribe: (listener: () => void) => () => void;
  setForm: (partial: Partial<FindFormState>) => void;
  /** Load the File type choices from core's extension-group table. */
  loadExtensionGroups: () => Promise<void>;
  /** Read how many entries the active tab has selected (Selected folders scope). */
  loadSelection: (tab: number) => Promise<void>;
  prefillRoot: (root: string) => void;
  setAdvancedOpen: (open: boolean) => void;
  setOpen: (open: boolean) => void;
  /** Dispatch `find.start` from the form, fetch the first window, then poll. */
  start: () => Promise<void>;
  /** Dispatch `find.stop` — halt the walk, keep results queryable — then observe it. */
  stop: () => Promise<void>;
  /** Re-read the current window (after a failed refresh); polls again while running. */
  refresh: () => Promise<void>;
  /** Start the submitted search again (a failed search's Retry) — not the draft. */
  retry: () => Promise<void>;
  /** Load one page of skipped-entry details from `offset` (appends after the first). */
  loadSkipped: (offset: number) => Promise<void>;
  /** Re-query / resume polling for a live session without re-dispatching start. */
  resume: () => Promise<void>;
  page: (offset: number) => Promise<void>;
  stopPolling: () => void;
  /** Dispatch `find.cancel` and stop polling. */
  cancel: () => Promise<void>;
  /** Move the result cursor to a hit (`find.set_cursor {session, hit}`). */
  setCursor: (hit: number) => Promise<void>;
  /** Dispatch `find.jump {session, hit}` for a hit by its stable id. */
  jump: (hit: number) => Promise<void>;
  /** Dispatch `find.feed_to_listbox`. */
  feedToListbox: () => Promise<void>;
}

/** Empty form with an optional root prefill (Alt+F7 active-pane path). */
export function defaultFindForm(root = ""): FindFormState {
  return {
    name: "",
    content: "",
    scope: "current_pane",
    root,
    fileType: "",
    matchCase: false,
    regex: false,
    wholeWords: false,
    target: "all",
    sizeMin: "",
    sizeMax: "",
    modified: "",
    maxDepth: "",
    nameMode: "text",
    nameTarget: "name",
    contentMatchCase: null,
    contentMode: "contains",
    hidden: "include",
    excludeFiles: "",
    excludeFolders: "",
    modifiedAmount: "",
    modifiedUnit: "days",
    modifiedFrom: "",
    modifiedTo: "",
  };
}

/**
 * Parse one size-bound input into bytes.
 *
 * Returns `null` for an empty/blank field (no bound), the byte count for a
 * valid bound, and `undefined` for malformed input — three outcomes, so
 * "absent" and "invalid" never collapse into each other. Grammar: an
 * integer, optional whitespace, and an optional case-insensitive `K`/`M`/`G`
 * suffix (a trailing `B` — "10MB" — is tolerated); binary multiples, so
 * `500K` is 512000 bytes.
 */
export function parseSizeInput(raw: string): number | null | undefined {
  const text = raw.trim();
  if (text === "") return null;
  const match = /^(\d+)\s*([KMGT]?)B?$/i.exec(text);
  if (!match) return undefined;
  const suffix = (match[2] ?? "").toUpperCase();
  const multiplier =
    suffix === "K"
      ? 1024
      : suffix === "M"
        ? 1024 ** 2
        : suffix === "G"
          ? 1024 ** 3
          : suffix === "T"
            ? 1024 ** 4
            : 1;
  return Number(match[1]) * multiplier;
}

/** Largest `max_depth` the wire accepts (`u32`). */
const MAX_DEPTH_LIMIT = 4294967295;

/**
 * The first malformed criterion, in page order — Search's fields before
 * Advanced's, so the error that is revealed is the one nearest the user —
 * or null. Nothing is dispatched while this reports a problem.
 */
export function validateFindForm(
  form: FindFormState,
  context: { selectedCount?: number | null } = {},
): { field: FindField; message: string } | null {
  const depthText = form.maxDepth.trim();
  if (depthText !== "") {
    const depth = Number(depthText);
    if (!Number.isInteger(depth) || depth < 0 || depth > MAX_DEPTH_LIMIT) {
      return { field: "maxDepth", message: `Invalid max depth: ${form.maxDepth}` };
    }
  }
  if (form.scope === "custom" && form.root.trim() === "") {
    return { field: "root", message: "Enter a folder to search in" };
  }
  if (form.scope === "selected_folders" && context.selectedCount === 0) {
    return { field: "scope", message: "No folders are selected in the active pane" };
  }
  const sizeMin = parseSizeInput(form.sizeMin);
  if (sizeMin === undefined) {
    return { field: "sizeMin", message: `Invalid minimum size: ${form.sizeMin}` };
  }
  const sizeMax = parseSizeInput(form.sizeMax);
  if (sizeMax === undefined) {
    return { field: "sizeMax", message: `Invalid maximum size: ${form.sizeMax}` };
  }
  // Core takes reversed bounds as "matches nothing"; a dialog user almost
  // certainly swapped them, so the bound is named instead of searched.
  if (sizeMin != null && sizeMax != null && sizeMin > sizeMax) {
    return { field: "sizeMax", message: "Maximum size is smaller than the minimum" };
  }
  const modified = validateModified(form);
  if (modified != null) return modified;
  for (const [field, noun] of [
    ["excludeFiles", "file"],
    ["excludeFolders", "folder"],
  ] as const) {
    const pathShaped = splitPatterns(form[field]).find((part) => /[/\\]/.test(part));
    if (pathShaped != null) {
      return { field, message: `Use ${noun} names, not paths: ${pathShaped}` };
    }
  }
  return null;
}

function validateModified(form: FindFormState): { field: FindField; message: string } | null {
  if (form.modified === "within" || form.modified === "older_than") {
    const text = form.modifiedAmount.trim();
    const amount = Number(text);
    if (text === "" || !Number.isInteger(amount) || amount < 1 || amount > FIND_AGE_MAX_AMOUNT) {
      return {
        field: "modifiedAmount",
        message: `Enter a whole number from 1 to ${FIND_AGE_MAX_AMOUNT}`,
      };
    }
  }
  if (form.modified === "range") {
    const from = form.modifiedFrom.trim();
    const to = form.modifiedTo.trim();
    if (from === "" && to === "") {
      return { field: "modifiedFrom", message: "Enter a start or an end date" };
    }
    if (from !== "" && !isCalendarDay(from)) {
      return { field: "modifiedFrom", message: "Enter a real date (YYYY-MM-DD)" };
    }
    if (to !== "" && !isCalendarDay(to)) {
      return { field: "modifiedTo", message: "Enter a real date (YYYY-MM-DD)" };
    }
    // Same-width ISO days compare as strings.
    if (from !== "" && to !== "" && to < from) {
      return { field: "modifiedTo", message: "End date is before the start date" };
    }
  }
  return null;
}

/** A real `YYYY-MM-DD` calendar day (no 30 February). */
function isCalendarDay(text: string): boolean {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(text);
  if (match == null) return false;
  const [year, month, day] = [Number(match[1]), Number(match[2]), Number(match[3])];
  const date = new Date(Date.UTC(year, month - 1, day));
  return (
    date.getUTCFullYear() === year && date.getUTCMonth() === month - 1 && date.getUTCDate() === day
  );
}

/** A `;`-separated pattern list, trimmed, without empty parts. */
function splitPatterns(text: string): string[] {
  return text
    .split(";")
    .map((part) => part.trim())
    .filter((part) => part !== "");
}

/**
 * Add the common-project folders to a folder-exclusion list, keeping what is
 * there and never repeating a name — the preset fills the field visibly.
 */
export function withCommonProjectExclusions(current: string): string {
  const parts = splitPatterns(current);
  for (const name of COMMON_PROJECT_EXCLUDED_FOLDERS) {
    if (!parts.includes(name)) parts.push(name);
  }
  return parts.join("; ");
}

/** The name mode the draft actually asks for (the legacy flag wins). */
function effectiveNameMode(form: FindFormState): FindNameMode {
  return form.regex ? "regex" : form.nameMode;
}

/** `2 weeks`, `1 day`. */
function ageText(amount: number | string, unit: FindAgeUnit): string {
  const singular = unit.slice(0, -1);
  return `${amount} ${Number(amount) === 1 ? singular : unit}`;
}

const NAME_MODE_LABEL: Partial<Record<FindNameMode, string>> = {
  wildcard: "Wildcards",
  exact: "Exact name",
  regex: "Regex name",
};

const CONTENT_MODE_LABEL: Partial<Record<FindContentMode, string>> = {
  not_contains: "Content: does not contain",
  regex: "Content regex",
};

const TARGET_LABEL: Partial<Record<FindTarget, string>> = {
  files: "Files only",
  dirs: "Folders only",
};

function modifiedLabel(modified: FindModified): string {
  switch (modified.kind) {
    case "within":
      return `Within ${ageText(modified.amount, modified.unit)}`;
    case "older_than":
      return `Older than ${ageText(modified.amount, modified.unit)}`;
    case "range":
      if (modified.from != null && modified.to != null) return `${modified.from} – ${modified.to}`;
      return modified.from != null ? `Since ${modified.from}` : `Until ${modified.to ?? ""}`;
  }
}

/** The draft's `modified` choice as the typed criterion (null: none or a preset). */
function draftModified(form: FindFormState): FindModified | null {
  if (form.modified === "within" || form.modified === "older_than") {
    return { kind: form.modified, amount: Number(form.modifiedAmount.trim()), unit: form.modifiedUnit };
  }
  if (form.modified === "range") {
    const range: FindModified = { kind: "range", timezone: "local" };
    if (form.modifiedFrom.trim() !== "") range.from = form.modifiedFrom.trim();
    if (form.modifiedTo.trim() !== "") range.to = form.modifiedTo.trim();
    return range;
  }
  return null;
}

/**
 * Active options on the Advanced page, one short label each, in page order —
 * what the Search page shows so off-page criteria are never invisible, and
 * what {@link advancedOptionCount} counts. The everyday Search fields (name,
 * content, scope, maximum depth, location, file type) never appear: they are
 * already on screen beside the results.
 */
export function advancedSummary(form: FindFormState): string[] {
  const out: string[] = [];
  const nameMode = NAME_MODE_LABEL[effectiveNameMode(form)];
  if (nameMode != null) out.push(nameMode);
  if (form.nameTarget === "relative_path") out.push("Match relative path");
  if (form.matchCase) out.push("Name case");
  const contentMode = CONTENT_MODE_LABEL[form.contentMode];
  if (contentMode != null) out.push(contentMode);
  if (form.contentMatchCase === true) out.push("Content case");
  if (form.wholeWords) out.push("Whole words");
  const target = TARGET_LABEL[form.target];
  if (target != null) out.push(target);
  if (form.sizeMin.trim() !== "") out.push(`≥ ${form.sizeMin.trim()}`);
  if (form.sizeMax.trim() !== "") out.push(`≤ ${form.sizeMax.trim()}`);
  const preset = MODIFIED_PRESETS[form.modified];
  if (preset != null) out.push(preset);
  if (form.modified === "within" || form.modified === "older_than") {
    // The raw amount, so an unfinished age reads as typed (never "NaN").
    const age = ageText(form.modifiedAmount.trim() || "…", form.modifiedUnit);
    out.push(form.modified === "within" ? `Within ${age}` : `Older than ${age}`);
  }
  if (form.modified === "range") out.push(modifiedLabel(draftModified(form)!));
  if (form.hidden === "exclude") out.push("No hidden");
  const files = splitPatterns(form.excludeFiles);
  if (files.length > 0) out.push(`Skip files: ${files.join("; ")}`);
  const folders = splitPatterns(form.excludeFolders);
  if (folders.length > 0) out.push(`Skip folders: ${folders.join("; ")}`);
  return out;
}

/**
 * Active options on the Advanced page — what its tab label counts (see
 * {@link advancedSummary}). Maximum depth is an everyday field: never counted.
 */
export function advancedOptionCount(form: FindFormState): number {
  return advancedSummary(form).length;
}

/** `“text”`, marked when core kept only a prefix of it. */
function quoted(text: { text: string; truncated: boolean }): string {
  return `“${text.text}${text.truncated ? "…" : ""}”`;
}

/**
 * What the SUBMITTED search looked for, one short label per criterion that
 * narrowed it, from the query core recorded at `find.start` — never from the
 * (possibly edited, unsent) draft. The name pattern comes first; an empty
 * one is "Any name". Locations are {@link submittedLocations}.
 */
export function submittedSummary(query: FindQueryInfo): string[] {
  const out: string[] = [query.name.text === "" ? "Any name" : quoted(query.name)];
  const content = query.content ?? null;
  if (content != null && content.text !== "") {
    const mode = query.content_mode ?? "contains";
    out.push(
      mode === "not_contains"
        ? `without ${quoted(content)}`
        : mode === "regex"
          ? `content regex ${quoted(content)}`
          : `containing ${quoted(content)}`,
    );
    if (query.content_match_case ?? query.match_case) out.push("Content case");
    if (query.content_whole_word ?? query.whole_words) out.push("Whole words");
  }
  const nameMode = NAME_MODE_LABEL[query.name_mode ?? (query.regex ? "regex" : "text")];
  if (nameMode != null) out.push(nameMode);
  if (query.name_target === "relative_path") out.push("Match relative path");
  if (query.name_match_case ?? query.match_case) out.push("Name case");
  const target = TARGET_LABEL[query.target];
  if (target != null) out.push(target);
  if (query.size_min != null) out.push(`≥ ${formatBytes(query.size_min)}`);
  if (query.size_max != null) out.push(`≤ ${formatBytes(query.size_max)}`);
  const modified =
    query.modified ??
    (query.modified_within_days != null
      ? ({ kind: "within", amount: query.modified_within_days, unit: "days" } as const)
      : null);
  if (modified != null) out.push(modifiedLabel(modified));
  if (query.hidden === "exclude") out.push("No hidden");
  if ((query.exclude_files ?? []).length > 0) out.push(`Skip files: ${query.exclude_files!.join("; ")}`);
  if ((query.exclude_folders ?? []).length > 0) {
    out.push(`Skip folders: ${query.exclude_folders!.join("; ")}`);
  }
  if ((query.extension_groups ?? []).length > 0) out.push(`Types: ${query.extension_groups!.join(", ")}`);
  if (query.max_depth != null) out.push(`Depth ${query.max_depth}`);
  return out;
}

/** One searched folder as the results header names it. */
export interface SubmittedLocation {
  /** Readable identity: the path for a local folder, the location for a remote one. */
  label: string;
  /** The actual path core searched — for inspection and copying. */
  path: string;
  remote: boolean;
}

function lastSegment(path: string): string {
  return path.split(/[/\\]+/).filter((part) => part !== "").at(-1) ?? "";
}

/**
 * The folders the SUBMITTED search covered, as core resolved them. A remote
 * root reads as its location (protocol, endpoint, trailing folder — the
 * route identity core recorded), never a URI rebuilt from a mount path; its
 * actual path stays available. A local root is its own path.
 */
export function submittedLocations(query: FindQueryInfo): SubmittedLocation[] {
  const roots = (query.roots ?? []).length > 0 ? query.roots! : [{ path: query.root }];
  return roots.map((root) => {
    const path = root.path.text;
    const remote = "remote" in root ? (root.remote ?? null) : null;
    if (remote == null) return { label: path, path, remote: false };
    const folder = lastSegment(remote.relative_path);
    const parts = [remoteProtocolLabel(remote), remoteEndpointLabel(remote)];
    if (folder !== "") parts.push(folder);
    return { label: parts.join(" · "), path, remote: true };
  });
}

/**
 * Marshal the form into `find.start` args, omitting every default so the
 * wire only carries what the user actually narrowed (no `match_case:false`).
 * The legacy flags keep their meaning (`match_case` = name and content case,
 * `regex` = regex names, `whole_words`, `modified_within_days` presets);
 * the typed criteria go under their own arguments (`name_mode`,
 * `name_target`, per-field case when the two differ, `content_mode` — only
 * with content text —, `modified`, `hidden`, `exclude_files` /
 * `exclude_folders`), so no contradicting pair core refuses is ever sent.
 *
 * The location: a pane scope (`both_panes`, `selected_folders`) is sent as
 * `scope` and resolved by core at submission; the current folder and a
 * custom location are sent as the one `root` in the Search in field (the
 * current folder's is the active pane's path, prefilled). A file type is its
 * extension group.
 *
 * Malformed size/depth input short-circuits to an error string the caller
 * surfaces inline — no dispatch leaves the shell with half-parsed criteria.
 */
export function buildFindStartArgs(
  form: FindFormState,
): { args: Record<string, unknown> } | { error: string } {
  const invalid = validateFindForm(form);
  if (invalid != null) {
    return { error: invalid.message };
  }
  const args: Record<string, unknown> = { name: form.name };
  const hasContent = form.content !== "";
  if (hasContent) {
    args.content = form.content;
  }
  if (form.scope === "both_panes" || form.scope === "selected_folders") {
    args.scope = form.scope;
  } else if (form.root !== "") {
    args.root = form.root;
  }
  // Case: the legacy shared `match_case` whenever it says what the draft
  // means (no content override, no content, or both cases agree); otherwise
  // the per-field flags — never `match_case` beside a contradicting `false`,
  // which core refuses.
  const contentCase = form.contentMatchCase ?? form.matchCase;
  if (form.contentMatchCase == null || !hasContent || contentCase === form.matchCase) {
    if (form.matchCase) args.match_case = true;
  } else {
    if (form.matchCase) args.name_match_case = true;
    if (contentCase) args.content_match_case = true;
  }
  const nameMode = effectiveNameMode(form);
  if (nameMode === "regex") {
    args.regex = true;
  } else if (nameMode !== "text") {
    args.name_mode = nameMode;
  }
  if (form.nameTarget !== "name") {
    args.name_target = form.nameTarget;
  }
  if (form.wholeWords) {
    args.whole_words = true;
  }
  // Content options mean nothing without content text (core refuses them).
  if (hasContent && form.contentMode !== "contains") {
    args.content_mode = form.contentMode;
  }
  if (form.target !== "all") {
    args.target = form.target;
  }
  const sizeMin = parseSizeInput(form.sizeMin);
  if (sizeMin != null) {
    args.size_min = sizeMin;
  }
  const sizeMax = parseSizeInput(form.sizeMax);
  if (sizeMax != null) {
    args.size_max = sizeMax;
  }
  if (MODIFIED_PRESETS[form.modified] != null) {
    args.modified_within_days = Number(form.modified);
  }
  const modified = draftModified(form);
  if (modified != null) {
    args.modified = modified;
  }
  const depthText = form.maxDepth.trim();
  if (depthText !== "") {
    args.max_depth = Number(depthText);
  }
  if (form.fileType !== "") {
    args.extension_groups = [form.fileType];
  }
  if (form.hidden !== "include") {
    args.hidden = form.hidden;
  }
  const excludeFiles = splitPatterns(form.excludeFiles);
  if (excludeFiles.length > 0) {
    args.exclude_files = excludeFiles;
  }
  const excludeFolders = splitPatterns(form.excludeFolders);
  if (excludeFolders.length > 0) {
    args.exclude_folders = excludeFolders;
  }
  return { args };
}

/**
 * Where a find stands, as the dialog presents it — one state per
 * observation, derived from core's authoritative `outcome` and `coverage`,
 * never from the legacy `complete` flag alone:
 *
 * - `ready` — nothing searched yet; `starting` — `find.start` in flight;
 * - `searching` — the walk runs (`outcome: running`);
 * - `stopped` — `find.stop` ended it: partial results;
 * - `complete` — exhausted AND every root/entry covered;
 * - `incomplete` — exhausted, but something could not be searched
 *   (`coverage.complete === false`: counts by reason, paged details);
 * - `finished` — ended, but core did not say how (`unknown` outcome) or
 *   reported no coverage (an older core): never claimed complete;
 * - `empty` — exhausted with no match;
 * - `failed` — the search itself failed (cause in `error`);
 * - `stale` — a refresh of prior results failed: they stay, labelled;
 * - `error` — no results to show and the last request failed.
 *
 * A refusal about one criterion (`errorField`) is that field's; the results
 * keep their own state.
 */
export type FindViewState =
  | "ready"
  | "starting"
  | "searching"
  | "stopped"
  | "complete"
  | "incomplete"
  | "finished"
  | "empty"
  | "failed"
  | "stale"
  | "error";

export function findViewState(
  snap: Pick<
    FindSnapshot,
    | "failed"
    | "stale"
    | "error"
    | "errorField"
    | "loading"
    | "phase"
    | "session"
    | "polling"
    | "complete"
    | "outcome"
    | "coverage"
    | "total"
  >,
): FindViewState {
  if (snap.failed) return "failed";
  if (snap.stale) return "stale";
  if (snap.loading && snap.phase == null) return "starting";
  if (snap.session == null) {
    return snap.error != null && snap.errorField == null ? "error" : "ready";
  }
  if (snap.outcome === "running" || !snap.complete) return "searching";
  if (snap.outcome === "stopped") return "stopped";
  if (snap.outcome !== "exhausted") return "finished";
  if (snap.total === 0) return "empty";
  if (snap.coverage == null) return "finished";
  return snap.coverage.complete === true ? "complete" : "incomplete";
}

/**
 * Honest progress footer copy — the one status line of the dialog. Failed
 * never collapses to "0 hits"; a session that has reported progress always
 * names the scanned count alongside the hit count, and while the walk runs
 * the directory being listed (`current_dir`; null once settled). With an
 * `outcome` observation the wording follows {@link findViewState}: Stopped,
 * Complete only for full coverage, "Finished, some items skipped", "No
 * matches", "Not refreshed" for stale rows — never Complete for an unknown
 * outcome. Callers without an `outcome` (it is omitted, not null) keep the
 * legacy wording from `complete` / `phase`. Pure so vitest can pin it.
 */
export function findFooterLabel(
  snap: Pick<
    FindSnapshot,
    | "failed"
    | "error"
    | "complete"
    | "phase"
    | "total"
    | "scanned"
    | "currentDir"
    | "loading"
    | "polling"
  > &
    Partial<Pick<FindSnapshot, "outcome" | "coverage" | "stale" | "errorField">>,
): string {
  if (snap.failed) {
    return snap.error != null && snap.error !== ""
      ? `Failed: ${snap.error}`
      : "Failed";
  }
  const hits = `${snap.total} hit${snap.total === 1 ? "" : "s"}`;
  const scanned = ` · ${snap.scanned} scanned`;
  if (snap.stale === true) {
    return `Not refreshed · ${hits}${scanned}`;
  }
  // A refusal about one criterion is shown on that field; the status keeps
  // describing the results.
  if (snap.error != null && snap.error !== "" && snap.errorField == null) {
    return snap.error;
  }
  if (snap.loading && snap.phase == null) {
    return "Starting…";
  }
  // Nothing has run yet (fresh panel, no session): an honest idle label,
  // not a "0 hits" that reads like a finished search's result.
  if (
    snap.phase == null
    && !snap.complete
    && !snap.polling
    && !snap.loading
    && snap.total === 0
    && snap.scanned === 0
  ) {
    return "Ready";
  }
  const dir =
    !snap.complete && snap.currentDir != null && snap.currentDir !== ""
      ? ` · ${snap.currentDir}`
      : "";
  if (snap.complete) {
    if (snap.outcome === undefined) return `Complete · ${hits}${scanned}`;
    if (snap.outcome === "stopped") return `Stopped · ${hits}${scanned}`;
    if (snap.outcome !== "exhausted") return `Finished · ${hits}${scanned}`;
    const gaps = snap.coverage != null && snap.coverage.complete !== true;
    if (snap.total === 0) return `No matches${gaps ? ", some items skipped" : ""}${scanned}`;
    if (snap.coverage == null) return `Finished · ${hits}${scanned}`;
    return gaps
      ? `Finished, some items skipped · ${hits}${scanned}`
      : `Complete · ${hits}${scanned}`;
  }
  if (snap.phase === "Slow") {
    return `Slow · ${hits}${scanned}${dir}`;
  }
  if (snap.phase === "Streaming" || snap.polling) {
    return `Searching… ${hits}${scanned}${dir}`;
  }
  if (snap.phase != null) {
    return `${snap.phase} · ${hits}${scanned}${dir}`;
  }
  return hits;
}

const SKIP_REASON_COUNTS: Array<[keyof FindCoverage, string, string]> = [
  ["skipped_unreadable", "unreadable", "unreadable"],
  ["skipped_invalid_encoding", "not UTF-8 text", "not UTF-8 text"],
  ["skipped_binary", "binary", "binary"],
  ["skipped_over_limit", "too large to scan", "too large to scan"],
  ["skipped_unknown_metadata", "without a modified time", "without a modified time"],
  ["skipped_listing_failures", "folder could not be listed", "folders could not be listed"],
];

/**
 * What a finished search could not cover, one "N reason" label per non-zero
 * counter (and failed search folders), for the incomplete-coverage line.
 * Intentional exclusions are never listed: they are not gaps.
 */
export function coverageReasons(coverage: FindCoverage): string[] {
  const out: string[] = [];
  for (const [key, one, many] of SKIP_REASON_COUNTS) {
    const count = (coverage[key] as number | undefined) ?? 0;
    if (count > 0) out.push(`${count} ${count === 1 ? one : many}`);
  }
  const failedRoots = (coverage.roots ?? []).filter((root) => root.state === "failed").length;
  if (failedRoots > 0) {
    out.push(`${failedRoots} search folder${failedRoots === 1 ? "" : "s"} failed`);
  }
  return out;
}

/** How one skipped entry's reason reads in the details list. */
export const SKIP_REASON_LABEL: Record<FindSkipReason, string> = {
  unknown_metadata: "no modified time",
  unreadable: "unreadable",
  invalid_encoding: "not UTF-8 text",
  binary: "binary",
  over_limit: "too large to scan",
  listing_failed: "could not be listed",
  root_failed: "search folder failed",
};

/**
 * `find.start` arguments that repeat a recorded search exactly — the typed
 * criteria core captured (`FindQueryInfo`, whose field names are
 * `find.start`'s), its resolved folders as `custom` roots with their remote
 * identity — or null when core kept only a prefix of some text, which must
 * not be resubmitted as if it were the original. Legacy arguments are never
 * sent, so nothing can contradict.
 */
export function argsFromQuery(query: FindQueryInfo): Record<string, unknown> | null {
  const roots = (query.roots ?? []).length > 0 ? query.roots! : [{ path: query.root }];
  const texts = [query.name, ...(query.content != null ? [query.content] : []), ...roots.map((r) => r.path)];
  if (texts.some((text) => text.truncated)) return null;
  const args: Record<string, unknown> = {
    name: query.name.text,
    scope: "custom",
    roots: roots.map((root) => {
      const remote = "remote" in root ? root.remote : null;
      return remote != null ? { path: root.path.text, remote } : { path: root.path.text };
    }),
  };
  const nameMode = query.name_mode ?? (query.regex ? "regex" : "text");
  if (nameMode !== "text") args.name_mode = nameMode;
  if (query.name_target != null && query.name_target !== "name") args.name_target = query.name_target;
  if (query.name_match_case ?? query.match_case) args.name_match_case = true;
  const content = query.content ?? null;
  if (content != null && content.text !== "") {
    args.content = content.text;
    if (query.content_mode != null && query.content_mode !== "contains") args.content_mode = query.content_mode;
    if (query.content_match_case ?? query.match_case) args.content_match_case = true;
    if (query.content_whole_word ?? query.whole_words) args.content_whole_word = true;
  }
  if (query.target !== "all") args.target = query.target;
  if (query.size_min != null) args.size_min = query.size_min;
  if (query.size_max != null) args.size_max = query.size_max;
  const modified =
    query.modified ??
    (query.modified_within_days != null
      ? { kind: "within", amount: query.modified_within_days, unit: "days" }
      : null);
  if (modified != null) args.modified = modified;
  if (query.hidden === "exclude") args.hidden = "exclude";
  if ((query.exclude_files ?? []).length > 0) args.exclude_files = [...query.exclude_files!];
  if ((query.exclude_folders ?? []).length > 0) args.exclude_folders = [...query.exclude_folders!];
  if ((query.extension_groups ?? []).length > 0) args.extension_groups = [...query.extension_groups!];
  if (query.max_depth != null) args.max_depth = query.max_depth;
  return args;
}

/** Split a hit's full path into leaf name and parent path. */
function splitHitPath(path: string): { name: string; parent: string } {
  const cut = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  if (cut < 0) return { name: path, parent: "" };
  return { name: path.slice(cut + 1), parent: path.slice(0, cut) };
}

/**
 * A hit's parent path shown relative to the search root — `/tmp/root/sub`
 * under root `/tmp/root` renders as `sub`, a hit directly under the root as
 * `.` (the root itself). Falls back to the absolute parent when the hit is
 * not under the root (e.g. the root field was edited after the search) or no
 * root was given. Root match tolerates a trailing separator either way.
 */
export function relativeHitParent(path: string, root: string): string {
  const { parent } = splitHitPath(path);
  if (root === "") return parent;
  const rootNorm = root.replace(/[/\\]+$/, "") || root;
  if (parent === rootNorm) return ".";
  // A root of "/" (or "\\") is its own separator prefix.
  const prefixes =
    rootNorm === "/" || rootNorm === "\\"
      ? [rootNorm]
      : [`${rootNorm}/`, `${rootNorm}\\`];
  for (const prefix of prefixes) {
    if (parent.startsWith(prefix)) return parent.slice(prefix.length);
  }
  return parent;
}

/**
 * A hit's parent relative to the root it was found under — the SUBMITTED
 * query's resolved roots (`FindQueryInfo.roots`), never the draft form, so
 * editing the Search in field cannot relabel existing results. When roots
 * nest, the longest containing root wins (the hit's nearest search root).
 * `.` is the root itself; outside every root (or with none known) the
 * absolute parent is shown rather than a made-up relative path.
 */
export function relativeHitLocation(path: string, roots: readonly string[]): string {
  const { parent } = splitHitPath(path);
  let best: string | null = null;
  for (const root of roots) {
    const relative = relativeHitParent(path, root);
    if (root === "" || relative === parent) continue;
    if (best == null || relative.length < best.length) best = relative;
  }
  return best ?? parent;
}

/** One run of a hit name: plain text or the marked match. */
export interface NameSegment {
  text: string;
  mark: boolean;
}

/** Longest extension (graphemes, excluding the dot) kept whole at the end. */
const NAME_TAIL_MAX_GRAPHEMES = 10;

/**
 * Where a long hit name gives way: `head` truncates with an ellipsis in CSS
 * while `tail` — the extension, from the last dot — always stays visible
 * (`a-very-long-rep….pdf`). The cut is made on grapheme boundaries only, so
 * emoji sequences, combining marks and CJK text are never split. Names with
 * no usable extension (none, a leading-dot name, a trailing dot, or an
 * "extension" longer than {@link NAME_TAIL_MAX_GRAPHEMES}) have an empty
 * tail. `match` is a UTF-16 range of the name to mark; it is carried into
 * both parts when it spans the cut.
 */
export function nameEllipsisParts(
  name: string,
  match: { start: number; end: number } | null,
): { head: NameSegment[]; tail: NameSegment[] } {
  const graphemes = [...new Intl.Segmenter(undefined, { granularity: "grapheme" }).segment(name)];
  let cut = name.length;
  for (let index = graphemes.length - 1; index > 0; index -= 1) {
    if (graphemes[index]!.segment !== ".") continue;
    const extension = graphemes.length - index - 1;
    if (extension >= 1 && extension <= NAME_TAIL_MAX_GRAPHEMES) cut = graphemes[index]!.index;
    break;
  }
  const segments = (from: number, to: number): NameSegment[] => {
    const bounds = match == null ? [] : [match.start, match.end];
    const points = [from, ...bounds.filter((b) => b > from && b < to), to];
    const out: NameSegment[] = [];
    for (let index = 0; index < points.length - 1; index += 1) {
      const start = points[index]!;
      const end = points[index + 1]!;
      if (end <= start) continue;
      out.push({
        text: name.slice(start, end),
        mark: match != null && start >= match.start && end <= match.end,
      });
    }
    return out;
  };
  return { head: segments(0, cut), tail: segments(cut, name.length) };
}

/**
 * Locate the literal run a plain substring name pattern matches in a hit's
 * leaf name, for `<mark>` highlighting. Returns null when there is nothing
 * honest to highlight: glob (`*`/`?`) or regex patterns have no single
 * literal run, and a pattern that does not occur in the name must not light
 * up an arbitrary span. Multi-patterns (`a; b`) highlight the first part
 * that occurs. Case-insensitive unless Match case is on.
 */
export function splitNameMatch(
  name: string,
  form: Pick<FindFormState, "name" | "matchCase" | "regex">,
): { pre: string; match: string; post: string } | null {
  if (form.regex) return null;
  const parts = form.name
    .split(";")
    .map((part) => part.trim())
    .filter((part) => part !== "");
  if (parts.some((part) => part.includes("*") || part.includes("?"))) {
    return null;
  }
  const haystack = form.matchCase ? name : name.toLowerCase();
  for (const part of parts) {
    const needle = form.matchCase ? part : part.toLowerCase();
    const index = haystack.indexOf(needle);
    if (index >= 0) {
      return {
        pre: name.slice(0, index),
        match: name.slice(index, index + part.length),
        post: name.slice(index + part.length),
      };
    }
  }
  return null;
}

function emptySnapshot(
  form: FindFormState = defaultFindForm(),
  advancedOpen = false,
  extensionGroups: FindExtensionGroup[] = [],
  selectedCount: number | null = null,
): FindSnapshot {
  return {
    form: { ...form },
    advancedOpen,
    hits: [],
    total: 0,
    filtered: 0,
    session: null,
    query: null,
    outcome: null,
    scanned: 0,
    currentDir: null,
    phase: null,
    complete: false,
    cursorHit: null,
    offset: 0,
    loading: false,
    error: null,
    errorField: null,
    extensionGroups,
    failed: false,
    open: false,
    polling: false,
    selectedCount,
    draftChanged: false,
    coverage: null,
    stale: false,
    skipped: null,
    retryable: false,
  };
}

function errorMessage(err: unknown): string {
  if (err instanceof Error) return err.message;
  if (typeof err === "object" && err !== null && "reason" in err) {
    return String((err as { reason: unknown }).reason);
  }
  return String(err);
}

/**
 * Core's typed "no find session is active" refusal (fresh panel, no walk).
 * The bridge wraps rejections into CoreError with the ApiError under `.api`,
 * so both the raw and the wrapped shapes are recognized.
 */
/**
 * The dialog field a core `InvalidFindCriteria` refusal is about — core
 * names the `find.start` argument (`max_depth`, `scope`, `roots[2].path`,
 * `size_min`, …). Null for anything else, so the error stays a general one.
 */
export function refusedFindField(err: unknown): FindField | null {
  if (typeof err !== "object" || err === null) return null;
  const api = (err as { api?: { kind?: unknown } | null }).api;
  const kind = api?.kind ?? (err as { kind?: unknown }).kind;
  if (typeof kind !== "object" || kind === null || !("InvalidFindCriteria" in kind)) return null;
  const field = (kind as { InvalidFindCriteria: { field?: unknown } }).InvalidFindCriteria.field;
  if (typeof field !== "string") return null;
  const head = field.split(/[.[]/)[0];
  switch (head) {
    case "name":
    case "name_mode":
    case "name_target":
    case "name_match_case":
    case "regex":
      return "name";
    case "content":
    case "content_mode":
    case "content_match_case":
    case "content_whole_word":
    case "whole_words":
      return "content";
    case "modified":
      return field === "modified.amount"
        ? "modifiedAmount"
        : field === "modified.from"
          ? "modifiedFrom"
          : field === "modified.to"
            ? "modifiedTo"
            : "modified";
    case "modified_within_days":
      return "modified";
    case "exclude_files":
      return "excludeFiles";
    case "exclude_folders":
      return "excludeFolders";
    case "max_depth":
      return "maxDepth";
    case "scope":
      return "scope";
    case "root":
    case "roots":
      return "root";
    case "extension_groups":
      return "fileType";
    case "size_min":
      return "sizeMin";
    case "size_max":
      return "sizeMax";
    default:
      return null;
  }
}

function isNoFindSession(err: unknown): boolean {
  if (typeof err !== "object" || err === null) return false;
  if ((err as { kind?: unknown }).kind === "NoFindSession") return true;
  const api = (err as { api?: { kind?: unknown } | null }).api;
  return api != null && api.kind === "NoFindSession";
}

/**
 * One poll's answer — the session status and a page of its result view —
 * folded into the next snapshot. The cursor stays where the user put it;
 * core's cursor is adopted only when there is none yet, or when the session
 * changed underneath (another search replaced this one).
 */
function applyFindPage(
  status: FindStatus,
  page: FindResultsPage,
  prev: FindSnapshot,
): FindSnapshot {
  const failed = status.enumeration_phase === "Failed";
  const sameSession = prev.session === status.session;
  // A refused draft's field error outlives the polls of the search that is
  // still running underneath it; only a search failure replaces it.
  const keepRefusal = !failed && sameSession && prev.errorField != null;
  const error = failed
    ? (status.failure?.reason ?? null)
    : keepRefusal
      ? prev.error
      : null;
  const coreCursor = page.cursor?.hit ?? null;
  return {
    form: { ...prev.form },
    advancedOpen: prev.advancedOpen,
    hits: page.hits,
    total: status.total,
    filtered: page.filtered,
    session: status.session,
    query: status.query ?? null,
    outcome: status.outcome ?? null,
    scanned: status.scanned,
    currentDir: status.current_dir ?? null,
    phase: status.enumeration_phase,
    complete: status.complete && page.complete,
    cursorHit: sameSession ? (prev.cursorHit ?? coreCursor) : coreCursor,
    offset: page.offset,
    loading: false,
    error,
    errorField: keepRefusal ? prev.errorField : null,
    extensionGroups: prev.extensionGroups,
    failed,
    open: prev.open,
    polling: false,
    selectedCount: prev.selectedCount,
    draftChanged: prev.draftChanged,
    coverage: status.coverage ?? null,
    stale: false,
    skipped: sameSession ? prev.skipped : null,
    retryable: prev.retryable,
  };
}

/**
 * Stateful find panel machine over injected query/dispatch (no live Tauri).
 * Interval APIs are injectable so vitest can drive the poll loop with fakes.
 */
export function createFindController(deps: {
  query: FindQueryFn;
  dispatch: FindDispatchFn;
  pollMs?: number;
  setInterval?: typeof setInterval;
  clearInterval?: typeof clearInterval;
}): FindController {
  const pollMs = deps.pollMs ?? FIND_POLL_MS;
  const schedule = deps.setInterval ?? setInterval;
  const unschedule = deps.clearInterval ?? clearInterval;

  let state = emptySnapshot();
  let timer: ReturnType<typeof setInterval> | null = null;
  let fetchGeneration = 0;
  const listeners = new Set<() => void>();
  /**
   * The draft of the last search core accepted from this dialog — what the
   * results on screen were asked for, so an edited draft can be marked as
   * not yet applied (the results keep the submitted query's label).
   */
  let submittedDraft: FindFormState | null = null;
  /** The `find.start` arguments core last accepted — what Retry repeats. */
  let lastStartArgs: Record<string, unknown> | null = null;

  /** What Retry sends: the accepted `find.start` args, else the recorded query. */
  function retryArgs(snap: FindSnapshot): Record<string, unknown> | null {
    return lastStartArgs ?? (snap.query != null ? argsFromQuery(snap.query) : null);
  }

  /** Whether `form` asks for something other than the submitted draft. */
  function differsFromSubmitted(form: FindFormState): boolean {
    if (submittedDraft == null) return false;
    const now = buildFindStartArgs(form);
    const then = buildFindStartArgs(submittedDraft);
    // Compare what would be sent: two drafts that marshal the same are the
    // same search. A draft that cannot be sent differs unless untouched.
    if ("args" in now && "args" in then) return JSON.stringify(now.args) !== JSON.stringify(then.args);
    return JSON.stringify(form) !== JSON.stringify(submittedDraft);
  }

  /** Every state replacement goes through here so subscribers see it. */
  function commit(next: FindSnapshot): void {
    state = {
      ...next,
      draftChanged: differsFromSubmitted(next.form),
      retryable: retryArgs(next) != null,
    };
    for (const listener of listeners) listener();
  }

  function stopPolling(): void {
    if (timer != null) {
      unschedule(timer);
      timer = null;
    }
    if (state.polling) {
      commit({ ...state, polling: false });
    }
  }

  function beginPolling(): void {
    // Tear down only the timer here — routing through stopPolling() would
    // commit a transient polling:false. Subscribers now repaint on every
    // commit, and that one-frame dip unmounted the overlay's progress bar,
    // restarting its animation from the left edge on every poll landing
    // (the bar crept a fifth of the way and snapped back, 4x a second).
    if (timer != null) {
      unschedule(timer);
      timer = null;
    }
    if (!state.open || state.complete) {
      if (state.polling) {
        commit({ ...state, polling: false });
      }
      return;
    }
    if (!state.polling) {
      commit({ ...state, polling: true });
    }
    timer = schedule(() => {
      void fetchWindow(state.offset, { fromPoll: true });
    }, pollMs);
  }

  async function fetchWindow(
    offset: number,
    opts: { fromPoll?: boolean } = {},
  ): Promise<void> {
    const gen = ++fetchGeneration;
    if (!opts.fromPoll) {
      commit({
        ...state,
        loading: true,
        // A field refusal stays on its field; any other error is retried.
        error: state.errorField != null ? state.error : null,
        failed: false,
        offset,
      });
    } else {
      commit({ ...state, offset });
    }

    try {
      const statusResult = await deps.query({ FindStatus: {} });
      if (gen !== fetchGeneration) return;
      if (!("FindStatus" in statusResult)) {
        throw new Error(`expected a FindStatus result, got ${Object.keys(statusResult)[0]}`);
      }
      const status = statusResult.FindStatus;
      // Name the session the status came from: a search that replaced it in
      // between is refused (StaleFindSession) instead of mixed in.
      const pageResult = await deps.query({
        FindResults: { session: status.session, offset, len: FIND_WINDOW_LEN },
      });
      if (gen !== fetchGeneration) return;
      if (!("FindResults" in pageResult)) {
        throw new Error(`expected a FindResults result, got ${Object.keys(pageResult)[0]}`);
      }
      const next = applyFindPage(status, pageResult.FindResults, state);
      // Decide continuation BEFORE committing: applyFindPage's snapshot
      // carries polling:false, and landing it as-is then correcting in a
      // second commit made every poll flash a not-searching frame.
      const willPoll = !next.complete && next.open;
      commit({ ...next, polling: willPoll });
      if (!willPoll) {
        stopPolling();
      } else if (timer == null) {
        beginPolling();
      }
    } catch (err) {
      if (gen !== fetchGeneration) return;
      stopPolling();
      // A fresh panel has no session yet — the chord opens the form without
      // dispatching find.start, so the resume probe's NoFindSession refusal
      // is the expected blank slate, not an error to show.
      if (isNoFindSession(err)) {
        commit({
          ...emptySnapshot(state.form, state.advancedOpen, state.extensionGroups, state.selectedCount),
          open: state.open,
        });
        return;
      }
      // Results already on screen stay, labelled as not refreshed — never
      // dropped for an empty "error" slate, never passed off as fresh.
      if (state.session != null) {
        commit({
          ...state,
          loading: false,
          error: errorMessage(err),
          errorField: null,
          polling: false,
          stale: true,
        });
        return;
      }
      commit({
        ...emptySnapshot(state.form, state.advancedOpen, state.extensionGroups, state.selectedCount),
        open: state.open,
        offset,
        loading: false,
        error: errorMessage(err),
        failed: false,
        polling: false,
      });
    }
  }

  async function start(): Promise<void> {
    stopPolling();
    const invalid = validateFindForm(state.form, { selectedCount: state.selectedCount });
    const built = buildFindStartArgs(state.form);
    if (invalid != null || "error" in built) {
      // Malformed criteria: refuse before anything is dispatched. The
      // previous search's results stay exactly as they were.
      commit({
        ...state,
        loading: false,
        error: invalid?.message ?? ("error" in built ? built.error : null),
        errorField: invalid?.field ?? null,
        failed: false,
      });
      resumeObserving();
      return;
    }
    if (await dispatchStart(built.args)) {
      submittedDraft = { ...state.form };
      commit({ ...state });
      await fetchWindow(0);
    }
  }

  /**
   * Send `find.start` with `args`. Accepted: the old session's results are
   * dropped (a new one replaced it) and true is returned — the caller reads
   * the first window. Refused: the results on screen stay, the refusal is
   * reported (on its field when core names one) and false is returned.
   */
  async function dispatchStart(args: Record<string, unknown>): Promise<boolean> {
    commit({ ...state, open: true, loading: true, error: null, errorField: null, failed: false });
    try {
      await deps.dispatch({
        Execute: { id: "find.start", args },
      });
    } catch (err) {
      // Core rejects bad criteria here (an invalid regex, a selected-folders
      // scope with nothing selected, … — InvalidFindCriteria naming the
      // argument). Nothing replaced the running session, so the results on
      // screen stay; the refusal is shown on its field when it names one.
      commit({
        ...state,
        loading: false,
        error: errorMessage(err),
        errorField: refusedFindField(err),
        failed: false,
      });
      resumeObserving();
      return false;
    }
    lastStartArgs = args;
    // Accepted: a new session replaced the old one — drop its results.
    commit({
      ...state,
      complete: false,
      phase: null,
      hits: [],
      total: 0,
      filtered: 0,
      session: null,
      query: null,
      outcome: null,
      scanned: 0,
      currentDir: null,
      cursorHit: null,
      offset: 0,
      coverage: null,
      stale: false,
      skipped: null,
    });
    return true;
  }

  /**
   * After a refused start: the search that was running is still core's, so
   * keep observing it (polling was stopped only in case a new one replaced
   * it). A settled or absent session needs nothing.
   */
  function resumeObserving(): void {
    if (state.session != null && !state.complete) beginPolling();
  }

  async function retry(): Promise<void> {
    stopPolling();
    const args = retryArgs(state);
    if (args == null) {
      throw new Error("the submitted search cannot be repeated exactly — search again from the form");
    }
    if (await dispatchStart(args)) await fetchWindow(0);
  }

  async function refresh(): Promise<void> {
    await fetchWindow(state.offset);
  }

  async function loadSkipped(offset: number): Promise<void> {
    const session = requireSession();
    const result = await deps.query({ FindSkipped: { session, offset, len: FIND_SKIPPED_PAGE_LEN } });
    if (!("FindSkipped" in result)) {
      throw new Error(`expected FindSkipped, got ${Object.keys(result)[0]}`);
    }
    const page = result.FindSkipped;
    const previous = state.skipped;
    // "Show more" appends; the first page (or another session) replaces.
    const entries =
      offset > 0 && previous != null && previous.session === page.session
        ? [...previous.entries.slice(0, offset), ...page.entries]
        : page.entries;
    commit({ ...state, skipped: { ...page, offset: 0, entries } });
  }

  async function loadExtensionGroups(): Promise<void> {
    const result = await deps.query("FindExtensionGroups");
    if (!("FindExtensionGroups" in result)) {
      throw new Error(`expected FindExtensionGroups, got ${Object.keys(result)[0]}`);
    }
    commit({ ...state, extensionGroups: result.FindExtensionGroups.groups });
  }

  async function loadSelection(tab: number): Promise<void> {
    const result = await deps.query({ SelectionSummary: { tab } });
    if (!("SelectionSummary" in result)) {
      throw new Error(`expected SelectionSummary, got ${Object.keys(result)[0]}`);
    }
    commit({ ...state, selectedCount: result.SelectionSummary.selected_count });
  }

  async function stop(): Promise<void> {
    // Polling continues: the walk halts but results stay queryable, and the
    // next poll picks up the final scanned/hit counts and complete flag.
    // NoArgs commands must omit `args` — `{}` is a map and fails the
    // command-registry's unit-struct validation (same as find.cancel/feed).
    await deps.dispatch({
      Execute: { id: "find.stop" },
    });
    // Observe the halt now rather than a poll later, so Stop reads Stopped
    // at once (a walk that is still settling keeps polling).
    await fetchWindow(state.offset, { fromPoll: true });
  }

  async function resume(): Promise<void> {
    commit({ ...state, open: true });
    await fetchWindow(state.offset);
  }

  async function page(offset: number): Promise<void> {
    await fetchWindow(offset);
  }

  async function cancel(): Promise<void> {
    stopPolling();
    await deps.dispatch({
      Execute: { id: "find.cancel" },
    });
  }

  function requireSession(): number {
    if (state.session == null) throw new Error("no find session to address");
    return state.session;
  }

  async function setCursor(hit: number): Promise<void> {
    const session = requireSession();
    commit({ ...state, cursorHit: hit });
    await deps.dispatch({
      Execute: { id: "find.set_cursor", args: { session, hit } },
    });
  }

  async function jump(hit: number): Promise<void> {
    const session = requireSession();
    stopPolling();
    await deps.dispatch({
      Execute: { id: "find.jump", args: { session, hit } },
    });
  }

  async function feedToListbox(): Promise<void> {
    stopPolling();
    await deps.dispatch({
      Execute: { id: "find.feed_to_listbox" },
    });
  }

  function setOpen(open: boolean): void {
    commit({ ...state, open });
    if (!open) {
      stopPolling();
    }
  }

  return {
    snapshot: () => ({
      ...state,
      form: { ...state.form },
      hits: [...state.hits],
    }),
    subscribe: (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    setForm: (partial) => {
      commit({ ...state, form: { ...state.form, ...partial } });
    },
    loadExtensionGroups,
    loadSelection,
    refresh,
    retry,
    loadSkipped,
    prefillRoot: (root) => {
      commit({ ...state, form: { ...state.form, root } });
    },
    setAdvancedOpen: (open) => {
      commit({ ...state, advancedOpen: open });
    },
    setOpen,
    start,
    stop,
    resume,
    page,
    stopPolling,
    cancel,
    setCursor,
    jump,
    feedToListbox,
  };
}

/**
 * Give focus back to whatever opened the dialog (the toolbar's Find files
 * button, a pane's rows, …) — when it is still in the document and actually
 * takes focus; otherwise `fallback` (the active pane's rows). Focus must
 * never be left on a node the dialog took with it.
 */
export function returnFindFocus(
  target: HTMLElement | null | undefined,
  fallback: () => void,
): void {
  if (target != null && target.isConnected) {
    target.focus();
    if (target.ownerDocument.activeElement === target) return;
  }
  fallback();
}

/**
 * Esc path: cancel a running find (best-effort), clear the shell open signal,
 * return focus to the active pane rows. Close-without-cancel (reopen/resume)
 * skips this and only clears the open signal + stops polling.
 */
export async function dismissFind(deps: {
  execute: FindExecuteFn;
  clearOpen: () => void;
  focusPane: () => void;
  /** When true (Esc), dispatch `find.cancel`. Close button may pass false. */
  cancel: boolean;
}): Promise<void> {
  if (deps.cancel) {
    try {
      await deps.execute("find.cancel");
    } catch {
      // UI is still dismissed; core may already have no session.
    }
  }
  deps.clearOpen();
  deps.focusPane();
}
