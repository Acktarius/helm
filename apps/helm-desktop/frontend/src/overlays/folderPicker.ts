import { query } from "../api";
import { execute } from "../coreCommandGateway";
import { CoreError } from "../coreError";
import type {
  ApiError, FolderExistingTab, FolderOpenContext, FolderOpenMode, FolderOpenResult, FolderResolveArgs,
  FolderSearchRow, FolderSearchSource, FolderSearchWindow, PaneSide,
} from "../generated/api";
import { openFolder } from "./hotlist";

export const FOLDER_SOURCES: readonly { id: FolderSearchSource; label: string }[] = [
  { id: "all", label: "All" }, { id: "favorites", label: "Favorites" },
  { id: "recent", label: "Recent" }, { id: "open_tabs", label: "Open tabs" },
];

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
  return [row.favorite_id ? "Favorite" : null, row.recent ? "Recent" : null,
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
  #retry: { mode: FolderOpenMode; destination: FolderResolveArgs; existingTab?: FolderExistingTab } | null = null;

  constructor(readonly context: FolderOpenContext, private readonly publish: (state: FolderPickerState) => void) {}

  snapshot(): FolderPickerState { return this.#state; }
  selected(): FolderSearchRow | null {
    return this.#state.page?.rows.find(row => row.id === this.#state.selectedId) ?? null;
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
    this.#change({ text, source, loading: true, error: null, refusal: null, ...(changed ? { progress: null } : {}) });
    try {
      const result = await query({ FolderSearch: { query: { text, source, offset, len: 50, expected_revision: revision } } });
      if (!this.#alive || read !== this.#read) return;
      if (!("FolderSearch" in result)) throw new Error("expected a FolderSearch result");
      const page = result.FolderSearch;
      const oldId = this.#state.selectedId;
      const retain = preserveSelection && oldId !== null;
      const selectedId = retain
        ? (page.rows.some(row => row.id === oldId) ? oldId : null)
        : page.rows[0]?.id ?? null;
      this.#change({ page, selectedId, selectionMissing: retain && selectedId === null, loading: false });
    } catch (error) {
      if (read === this.#read) this.#change({ loading: false, error: error instanceof Error ? error.message : String(error) });
    }
  }

  async refresh(): Promise<void> { await this.search(this.#state.text, this.#state.source, 0, true); }
  select(id: string): void {
    if (this.#state.loading || this.#state.opening || !this.#state.page?.rows.some(row => row.id === id)) return;
    this.#retry = null;
    this.#change({ selectedId: id, selectionMissing: false, error: null, refusal: null, progress: null });
  }
  move(delta: number): void {
    const rows = this.#state.page?.rows ?? [];
    const index = rows.findIndex(row => row.id === this.#state.selectedId);
    const row = rows[Math.max(0, Math.min(rows.length - 1, index + delta))];
    if (row) this.select(row.id);
  }
  cancelOpening(): void { this.#opening?.abort(); }
  dispose(): void {
    this.cancelOpening(); this.#alive = false; this.#read += 1;
  }

  async activate(mode?: FolderOpenMode, destination?: FolderResolveArgs, existingTab?: FolderExistingTab): Promise<FolderOpenResult | null> {
    if (this.#state.opening || this.#state.loading) return null;
    const row = this.selected();
    if (!destination && !row) return null;
    const defaultMode = row?.switch_tab && !destination ? "switch_tab" : "current";
    const target = destination ?? (row!.favorite_id ? { favorite_id: row!.favorite_id } : { target: row!.target });
    const abort = new AbortController();
    this.#opening = abort;
    const switchTab = existingTab ?? row?.switch_tab ?? row?.existing_tabs[0];
    this.#retry = { mode: mode ?? defaultMode, destination: target, existingTab: switchTab };
    this.#change({ opening: true, error: null, refusal: null, progress: null });
    try {
      const receipt = await openFolder({
        intent: `favorite-open-${crypto.randomUUID()}`, context: this.context,
        destination: { ...target, context: this.context, source: this.#state.source },
        mode: mode ?? defaultMode,
        existing_tab: (mode ?? defaultMode) === "switch_tab" ? switchTab : undefined,
      }, abort.signal, progress => this.#change({ progress }));
      return this.#alive && !abort.signal.aborted ? receipt : null;
    } catch (error) {
      if (!(error instanceof DOMException && error.name === "AbortError"))
        this.#change({ error: error instanceof Error ? error.message : String(error), refusal: error instanceof CoreError ? error.api : null });
      return null;
    } finally {
      this.#opening = null;
      this.#change({ opening: false });
    }
  }

  async activateSlot(slot: number): Promise<FolderOpenResult | null> {
    const key = this.#state.page?.quick_keys.find(key => key.slot === slot);
    return key ? this.activate("current", { favorite_id: key.id }) : null;
  }
  async retry(): Promise<FolderOpenResult | null> {
    return this.#retry ? this.activate(this.#retry.mode, this.#retry.destination, this.#retry.existingTab) : null;
  }
  async clearRecent(): Promise<void> {
    try { await execute("folders.recent_clear"); await this.refresh(); }
    catch (error) { this.#change({ error: error instanceof Error ? error.message : String(error) }); }
  }
}
