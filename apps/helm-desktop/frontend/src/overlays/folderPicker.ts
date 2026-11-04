import { query } from "../api";
import { execute } from "../coreCommandGateway";
import { CoreError } from "../coreError";
import type {
  ApiError, ResolvedAliasPath, FolderExistingTab, FolderOpenContext, FolderOpenMode, FolderOpenResult, FolderResolveArgs,
  FolderSearchPairRow, FolderSearchRow, FolderSearchSource, FolderSearchWindow, FolderSuggestionsStatus, ForgetSuggestionOutcome, GroupNothingOpened, GroupOpenResult, PairOpenResult, PaneSide,
} from "../generated/api";
import { openFolder } from "./hotlist";
import { aliasError, aliasErrorText, aliasExpectation } from "./aliasPath";
import { errorKind, GROUP_TAB_LIMIT, groupExceedsLimit, openGroup, openPair, pairFailureText, type PairOptions } from "./places";

export const FOLDER_SOURCES: readonly { id: FolderSearchSource; label: string }[] = [
  { id: "all", label: "All" }, { id: "favorites", label: "Favorites" },
  { id: "recent", label: "Recent" }, { id: "open_tabs", label: "Open tabs" },
];

/** The Suggested filter exists only while core reports usable, non-empty suggestions. */
export function folderSources(suggestions: boolean): readonly { id: FolderSearchSource; label: string }[] {
  if (!suggestions) return FOLDER_SOURCES;
  return [...FOLDER_SOURCES.slice(0, 2), { id: "suggested", label: "Suggested" }, ...FOLDER_SOURCES.slice(2)];
}

/** A learned row that is not a saved favorite (favorites never show as Suggested). */
export function isSuggestion(row: FolderSearchRow): boolean {
  return !!row.suggested && !row.favorite_id;
}

/** Core's observation says suggestions are on and there is something to show. */
export function suggestionsVisible(status: FolderSuggestionsStatus | undefined, total: number): boolean {
  return !!status && (status.kind === "enabled" || status.kind === "recovered_from_corruption") && total > 0;
}

/** The empty All view's Suggested band: the first learned non-favorite row heads it. */
export function suggestedHeadId(page: FolderSearchWindow | null): string | null {
  if (!page || page.text.trim() || page.source !== "all") return null;
  return page.rows.find(isSuggestion)?.id ?? null;
}

/** Classification only. Rust resolves and validates every address. */
export function isExplicitFolderPath(text: string): boolean {
  return /^(?:[/\\~]|\.\.?[/\\]|[A-Za-z]:|[^\s]+:\/\/)/.test(text);
}

export function folderRowAction(row: FolderSearchRow, pane?: PaneSide): string {
  return row.switch_tab ? `Switch to ${row.switch_tab.pane} tab` : pane ? `Open in ${pane} pane` : "Open folder";
}

/** Presentation only; full paths remain in details, Copy path and exact targets. */
export function folderDisplayPath(path: string): string {
  if (path.length <= 64) return path;
  return "…/" + path.split(/[/\\]/).filter(Boolean).slice(-3).join("/");
}

export function folderRowSources(row: FolderSearchRow): string {
  return [row.favorite_id ? "Favorite" : null, isSuggestion(row) ? "Suggested" : null, row.recent ? "Recent" : null,
    ...row.existing_tabs.map(tab => `Open in ${tab.pane} tab`),
    row.availability.kind === "connection_required" ? "Connect on Open" : null,
    row.availability.kind === "repair" ? "Needs repair" : null,
  ].filter(Boolean).join(" · ");
}

export interface FolderPickerState {
  text: string;
  source: FolderSearchSource;
  page: FolderSearchWindow | null;
  selectedId: string | null;
  selectionMissing: boolean;
  loading: boolean;
  opening: boolean;
  error: string | null;
  refusal: ApiError | null;
  progress: FolderOpenResult | null;
  /** The current alias outcome came from a refused commit, not a text query. */
  aliasChanged?: boolean;
  /** A pair or group activation is awaiting core; it has no abortable folder intent. */
  openingPlace?: boolean;
  /** The pair activation that core refused synchronously, kept for repair and retry. */
  failedPair?: string | null;
  /** Why a group opened nothing: each attempted entry's typed cause. */
  groupFailure?: GroupNothingOpened | null;
  /** A group larger than one activation opens, awaiting the user's confirmation. */
  truncation?: { groupId: string; name: string; eligible: number; limit: number } | null;
}

/** Holds one bounded result window; query revisions and ranking belong to core. */
export class FolderPickerController {
  #state: FolderPickerState = {
    text: "", source: "all", page: null, selectedId: null, selectionMissing: false,
    loading: false, opening: false, error: null, refusal: null, progress: null,
  };
  #read = 0;
  #alive = true;
  #opening: AbortController | null = null;
  #retry: { mode: FolderOpenMode; destination: FolderResolveArgs; existingTab?: FolderExistingTab; alias?: ResolvedAliasPath } | null = null;

  constructor(readonly context: FolderOpenContext, private readonly publish: (state: FolderPickerState) => void) {}

  snapshot(): FolderPickerState { return this.#state; }
  selected(): FolderSearchRow | null {
    return this.#state.page?.rows.find(row => row.id === this.#state.selectedId) ?? null;
  }
  /** Pairs are a separate list; a pair is never read as a folder row. */
  selectedPair(): FolderSearchPairRow | null {
    return this.#state.page?.pairs?.find(pair => pair.id === this.#state.selectedId) ?? null;
  }
  #ids(page: FolderSearchWindow | null = this.#state.page): string[] {
    return [...(page?.rows.map(row => row.id) ?? []), ...(page?.pairs?.map(pair => pair.id) ?? [])];
  }
  #change(patch: Partial<FolderPickerState>): void {
    if (!this.#alive) return;
    this.#state = { ...this.#state, ...patch };
    this.publish(this.#state);
  }

  async search(text: string, source: FolderSearchSource, offset = 0, preserveSelection = false): Promise<void> {
    const read = ++this.#read;
    const previous = this.#state;
    const changed = previous.text !== text || previous.source !== source;
    if (changed) this.#retry = null;
    const revision = offset > 0 && previous.text === text && previous.source === source
      ? previous.page?.revision : undefined;
    this.#change({ text, source, loading: true, error: null, refusal: null, groupFailure: null, aliasChanged: false, ...(changed ? { progress: null } : {}) });
    try {
      const result = await query({ FolderSearch: { query: { text, source, offset, len: 50, alias_len: 20, generation: read, expected_revision: revision } } });
      if (!this.#alive || read !== this.#read) return;
      if (!("FolderSearch" in result)) throw new Error("expected a FolderSearch result");
      const page = result.FolderSearch;
      const oldId = this.#state.selectedId;
      const retain = preserveSelection && oldId !== null;
      // A removed selection stays removed across a preserving refresh, even when the
      // source changes: Enter must not open a row the user never chose.
      const keepMissing = preserveSelection && oldId === null && this.#state.selectionMissing;
      const ids = this.#ids(page);
      const selectedId = keepMissing ? null : retain
        ? (ids.includes(oldId) ? oldId : null)
        : ids[0] ?? null;
      this.#change({ page, selectedId, selectionMissing: keepMissing || (retain && selectedId === null), loading: false });
    } catch (error) {
      if (read === this.#read) this.#change({ loading: false, error: error instanceof Error ? error.message : String(error) });
    }
  }

  async refresh(): Promise<void> { await this.search(this.#state.text, this.#state.source, 0, true); }
  select(id: string): void {
    if (this.#state.loading || this.#state.opening || !this.#ids().includes(id)) return;
    this.#retry = null;
    this.#change({ selectedId: id, selectionMissing: false, error: null, refusal: null, progress: null, failedPair: null, groupFailure: null });
  }
  move(delta: number): void {
    const ids = this.#ids();
    const index = ids.indexOf(this.#state.selectedId ?? "");
    const id = ids[Math.max(0, Math.min(ids.length - 1, index + delta))];
    if (id) this.select(id);
  }
  cancelOpening(): void { this.#opening?.abort(); }
  dispose(): void {
    this.cancelOpening(); this.#alive = false; this.#read += 1;
  }

  async activate(mode?: FolderOpenMode, destination?: FolderResolveArgs, existingTab?: FolderExistingTab, alias?: ResolvedAliasPath): Promise<FolderOpenResult | null> {
    if (this.#state.opening || this.#state.loading) return null;
    const row = this.selected();
    if (!destination && !row) return null;
    const defaultMode = row?.switch_tab && !destination ? "switch_tab" : "current";
    const target = destination ?? (row!.favorite_id ? { favorite_id: row!.favorite_id } : { target: row!.target });
    const switchTab = existingTab ?? (alias ? alias.existing_tabs?.[0] : row?.switch_tab ?? row?.existing_tabs[0]);
    if ((mode ?? defaultMode) === "switch_tab" && alias && !switchTab) return null;
    const abort = new AbortController();
    const text = this.#state.text;
    this.#opening = abort;
    this.#retry = { mode: mode ?? defaultMode, destination: target, existingTab: switchTab, alias };
    this.#change({ opening: true, error: null, refusal: null, progress: null });
    try {
      const receipt = await openFolder({
        intent: `favorite-open-${crypto.randomUUID()}`, context: this.context,
        destination: { ...target, context: this.context, source: this.#state.source },
        mode: mode ?? defaultMode,
        alias_expectation: alias ? aliasExpectation(alias) : undefined,
        existing_tab: (mode ?? defaultMode) === "switch_tab" ? switchTab : undefined,
      }, abort.signal, progress => this.#change({ progress }));
      return this.#alive && !abort.signal.aborted ? receipt : null;
    } catch (error) {
      const stale = aliasError(error);
      if (stale?.kind === "stale_resolution" && this.#state.page && this.#state.text === text) {
        const current = stale.current;
        this.#read += 1;
        this.#change({ text: stale.text, loading: false, aliasChanged: true, page: { ...this.#state.page, text: stale.text, entry: { kind: "alias", outcome: current } } });
        // A retry is another deliberate activation of the freshly displayed identity.
        this.#retry = current.kind === "resolved" ? { mode: mode ?? defaultMode,
          destination: destination?.target ? { target: current.resolution.target } : { path: current.resolution.text }, alias: current.resolution } : null;
      }
      if (!(error instanceof DOMException && error.name === "AbortError"))
        this.#change({ error: stale ? aliasErrorText(stale) : error instanceof Error ? error.message : String(error), refusal: error instanceof CoreError ? error.api : null });
      return null;
    } finally {
      this.#opening = null;
      this.#change({ opening: false });
    }
  }

  /** Open the selected pair. A synchronous refusal keeps the picker, query and selection. */
  async activatePair(options?: PairOptions): Promise<PairOpenResult | null> {
    const pair = this.selectedPair();
    if (!pair || this.#state.opening || this.#state.loading) return null;
    return this.#place(() => openPair(pair.id, this.context, options), { pairId: pair.id, describe: error => pairFailureText(error, pair) });
  }
  /** Ask first when more entries are eligible than one activation opens. */
  askGroupTruncation(group: { id: string; name: string; eligible: number }): void {
    this.#change({ truncation: { groupId: group.id, name: group.name, eligible: group.eligible, limit: GROUP_TAB_LIMIT }, error: null, refusal: null });
  }
  cancelGroupTruncation(): void { this.#change({ truncation: null }); }
  async activateGroup(groupId: string, acceptTruncation: boolean): Promise<GroupOpenResult | null> {
    if (this.#state.opening || this.#state.loading) return null;
    return this.#place(() => openGroup(groupId, this.context, acceptTruncation), { groupId });
  }
  async #place<T>(run: () => Promise<T>, own: { pairId?: string; groupId?: string; describe?: (error: unknown) => string }): Promise<T | null> {
    this.#change({ opening: true, openingPlace: true, truncation: null, error: null, refusal: null, progress: null, failedPair: null, groupFailure: null });
    try {
      const receipt = await run();
      return this.#alive ? receipt : null;
    } catch (error) {
      const limit = groupExceedsLimit(error);
      if (limit && own.groupId) {
        const group = this.#state.page?.groups?.find(group => group.id === own.groupId);
        this.#change({ truncation: { groupId: own.groupId, name: group?.name ?? own.groupId, ...limit } });
      } else this.#change({ error: own.describe?.(error) ?? (error instanceof Error ? error.message : String(error)),
        refusal: error instanceof CoreError ? error.api : null, failedPair: own.pairId ?? null,
        groupFailure: own.groupId ? errorKind(error, "GroupNothingOpened") as GroupNothingOpened | null : null });
      return null;
    } finally {
      this.#change({ opening: false, openingPlace: false });
    }
  }

  async activateSlot(slot: number): Promise<FolderOpenResult | null> {
    const key = this.#state.page?.quick_keys.find(key => key.slot === slot);
    return key ? this.activate("current", { favorite_id: key.id }) : null;
  }
  async retry(): Promise<FolderOpenResult | null> {
    return this.#retry ? this.activate(this.#retry.mode, this.#retry.destination, this.#retry.existingTab, this.#retry.alias) : null;
  }
  /** Forget (or never suggest) a learned row. A refresh that loses the row leaves
   *  nothing selected, so Enter stays inert until the user selects again. */
  async forgetSuggestion(row: FolderSearchRow, exclude: boolean): Promise<ForgetSuggestionOutcome> {
    const result = await execute("folders.forget_suggestion", { path: row.target, exclude });
    if (!result || !("ForgetSuggestion" in result)) throw new Error("expected a Forget suggestion outcome");
    await this.refresh();
    return result.ForgetSuggestion;
  }
  async clearRecent(): Promise<void> {
    try { await execute("folders.recent_clear"); await this.refresh(); }
    catch (error) { this.#change({ error: error instanceof Error ? error.message : String(error) }); }
  }
}
