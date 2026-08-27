/**
 * Feeding chords to core and acting on what comes back.
 *
 * Core owns resolution, including the multi-key prefix state — a sequence
 * like `Ctrl+K, Ctrl+S` resolves only once its second chord arrives. What the
 * frontend owns is the *accumulating sequence*: which chords have been fed
 * and not yet resolved. That is not a keymap, it is a cursor into one, and
 * core tells it on every feed whether to keep going.
 */
import { query } from "../api";
import { execute } from "../coreCommandGateway";
import type { ChordResolution, QueryResult } from "../generated/api";
import { requiresHotlistPicker } from "../overlays/hotlist";
import { opensFindPanelWithoutExecute } from "../overlays/routing";
import { isPageCommand } from "../panel/viewports";
import { chordFromEvent, type KeyEventLike } from "./chord";
import {
  confirmableDeleteCommand,
  confirmationRequiredReason,
  confirmationRequiredTarget,
} from "./confirmDelete";
import { requiresNamePrompt } from "./namePrompt";

/** Pane side carried on executed outcomes when chord args include `pane`. */
export type ExecutedPane = "left" | "right";

/** Optional collaborators a `ChordResolver` consults at execute time. */
export interface ChordResolverOptions {
  /**
   * The active pane's current page size in rows, consulted when a resolved
   * `cursor.page_up`/`cursor.page_down` carries no `rows` of its own. Core
   * defaults a missing page size to 1 — "PgUp moves one row" — because
   * viewport geometry is the frontend's to supply (see `PageArgs` in
   * `command/args.rs`). Returning `undefined` (panel not mounted yet) keeps
   * that core default.
   */
  pageRows?: () => number | undefined;
  /**
   * Invoked synchronously the moment resolution names a command, BEFORE its
   * dispatch is awaited. This is the only point where the UI can react with
   * zero latency — everything after is an IPC round trip. Used by the shell
   * to preview relative cursor steps (ADR-0079); must stay cheap and
   * side-effect-light, and receives no guarantee the dispatch will succeed.
   */
  onWillExecute?: (id: string) => void;
}

/** What happened to a key press, for a caller that wants to show something. */
export type FeedOutcome =
  | { kind: "ignored" }
  | { kind: "pending"; sequence: readonly string[] }
  | { kind: "executed"; id: string; pane?: ExecutedPane }
  /** mkdir / rename — collect a name in the UI before Execute. */
  | { kind: "needsName"; id: string }
  /** hotlist.go without a name — open the hotlist picker, not NamePrompt. */
  | { kind: "needsHotlist" }
  /**
   * Core refused the command for want of confirmation
   * (`ApiErrorKind::ConfirmationRequired`) and submitted nothing. `target` is
   * core's own naming of what would have been deleted; the shell asks, and on
   * acceptance re-issues `id` confirmed (`keys/confirmDelete.ts`).
   *
   * Reached only because core refused: the command is dispatched first, with
   * exactly the args its chord carries.
   */
  | { kind: "needsConfirmation"; id: string; target: string }
  | { kind: "unbound"; sequence: readonly string[] }
  | { kind: "failed"; message: string };

/**
 * Accumulates chords until core resolves them.
 *
 * Deliberately a tiny class rather than free functions: the pending sequence
 * is state, and making it explicit is what stops it being smuggled into a
 * module-level variable that two panes would then share.
 */
/**
 * Bare movement chords whose auto-repeat may be dropped when the app cannot
 * keep up. Each press costs a resolve + execute round trip; OS auto-repeat
 * (~25-33/s) can outrun that, and without a cap a held key builds a backlog
 * of queued commands that keeps the cursor moving for seconds after the key
 * is released. Dropping an excess movement repeat is lossless — the next
 * press moves from wherever the cursor really is. State-changing repeats
 * (`Space`, `Insert`) are never dropped: each one toggles something.
 */
const DROPPABLE_MOVEMENT_CHORDS = new Set(["Up", "Down", "PgUp", "PgDn", "Home", "End"]);

/** Unresolved presses allowed per movement chord before repeats are shed. */
const MOVEMENT_BACKLOG_LIMIT = 2;

/**
 * A movement press older than this when it reaches the resolver was stuck
 * in the toolkit's input queue behind a saturated main thread (VMs with
 * software rendering hit this under key auto-repeat). It describes where
 * the user's finger was, not where it is — after the key is released, a
 * multi-second avalanche of these would keep the cursor racing and the
 * view scrolling. The in-flight cap above cannot shed them (they have not
 * reached JS yet while queued), so age does.
 */
const STALE_MOVEMENT_MS = 300;

/** Age of a movement press, zero when the event clock is not comparable. */
function movementPressAge(event: KeyEventLike, now: number): number {
  const stamp = typeof event.timeStamp === "number" ? event.timeStamp : 0;
  // Guard against a foreign epoch: a stamp in the future (or absent) reads
  // as fresh rather than shedding every keystroke.
  return stamp > 0 && stamp <= now ? now - stamp : 0;
}

export class ChordResolver {
  #sequence: string[] = [];
  #pageRows: (() => number | undefined) | undefined;
  #onWillExecute: ((id: string) => void) | undefined;
  #movementBacklog = new Map<string, number>();
  /**
   * Core's `reason` for the most recently resolved `needsConfirmation`
   * outcome, or `null`.
   *
   * Deliberately not a field on {@link FeedOutcome} itself: callers assert
   * that outcome's exact shape (`resolver.test.ts`), and adding a field there
   * would change what a `toEqual` on it already checks. This is the side
   * channel `keys/keyboardRoute.ts` reads it through instead, to fill
   * {@link ConfirmDeleteRequest.reason}. Reset on every feed, so a stale
   * reason from an earlier refusal can never attach to a later, unrelated
   * one.
   */
  #lastConfirmationReason: string | null = null;

  constructor(options: ChordResolverOptions = {}) {
    this.#pageRows = options.pageRows;
    this.#onWillExecute = options.onWillExecute;
  }

  /** Chords fed so far and not yet resolved — for a "pending" indicator. */
  get sequence(): readonly string[] {
    return this.#sequence;
  }

  /** See {@link ChordResolver.#lastConfirmationReason}. */
  get lastConfirmationReason(): string | null {
    return this.#lastConfirmationReason;
  }

  /** Abandon a partial sequence (a click elsewhere, a lost focus). */
  reset(): void {
    this.#sequence = [];
  }

  /**
   * Feed one key event.
   *
   * Every outcome clears or extends the sequence explicitly. An `Unbound`
   * result clears it rather than holding on: a user who typed a prefix and
   * then something unrelated has abandoned the sequence, and keeping it would
   * make the *next* unrelated key resolve strangely.
   */
  async feed(event: KeyEventLike): Promise<FeedOutcome> {
    const chord = chordFromEvent(event);
    if (chord === null) {
      return { kind: "ignored" };
    }

    // Shed excess auto-repeat: a bare movement chord with two presses still
    // unresolved gains nothing from a third in the queue. Never shed inside
    // a pending multi-chord sequence — there the key completes a prefix.
    const droppable = this.#sequence.length === 0 && DROPPABLE_MOVEMENT_CHORDS.has(chord);
    if (droppable && (this.#movementBacklog.get(chord) ?? 0) >= MOVEMENT_BACKLOG_LIMIT) {
      return { kind: "ignored" };
    }
    if (droppable && movementPressAge(event, performance.now()) > STALE_MOVEMENT_MS) {
      return { kind: "ignored" };
    }
    if (droppable) {
      this.#movementBacklog.set(chord, (this.#movementBacklog.get(chord) ?? 0) + 1);
    }
    try {
      return await this.#resolveAndExecute(chord);
    } finally {
      if (droppable) {
        this.#movementBacklog.set(chord, (this.#movementBacklog.get(chord) ?? 1) - 1);
      }
    }
  }

  async #resolveAndExecute(chord: string): Promise<FeedOutcome> {
    this.#lastConfirmationReason = null;
    const candidate = [...this.#sequence, chord];
    let resolution: ChordResolution;
    try {
      const result: QueryResult = await query({ ResolveChord: { sequence: candidate } });
      if (!("ChordResolution" in result)) {
        throw new Error(`expected a ChordResolution, got ${Object.keys(result)[0]}`);
      }
      resolution = result.ChordResolution;
    } catch (err) {
      this.#sequence = [];
      return { kind: "failed", message: err instanceof Error ? err.message : String(err) };
    }

    if (resolution === "Pending") {
      this.#sequence = candidate;
      return { kind: "pending", sequence: candidate };
    }
    if (resolution === "Unbound") {
      this.#sequence = [];
      return { kind: "unbound", sequence: candidate };
    }

    this.#sequence = [];
    const { id, args } = resolution.Command;
    // Ctrl+D resolves to hotlist.go with no name — open the picker, never
    // Execute with a missing argument (and never the generic NamePrompt).
    if (requiresHotlistPicker(id)) {
      return { kind: "needsHotlist" };
    }
    // Chord bindings for mkdir/rename omit the name; the shell prompts first.
    if (requiresNamePrompt(id)) {
      return { kind: "needsName", id };
    }
    // Alt+F7 opens the find panel; only the panel's form dispatches
    // find.start (see overlays/routing.ts, opensFindPanelWithoutExecute).
    if (opensFindPanelWithoutExecute(id, isRecord(args) ? args : undefined)) {
      return { kind: "executed", id };
    }
    try {
      const record = this.#withPageRows(id, isRecord(args) ? args : undefined);
      this.#onWillExecute?.(id);
      await execute(id, record);
      const pane = paneFromArgs(record);
      return pane === undefined
        ? { kind: "executed", id }
        : { kind: "executed", id, pane };
    } catch (err) {
      // A refusal for want of confirmation is not a failure to report and
      // forget: core deliberately submitted nothing and named what it would
      // have acted on, so the shell can ask and re-issue.
      const target = confirmableDeleteCommand(id) ? confirmationRequiredTarget(err) : null;
      if (target !== null) {
        this.#lastConfirmationReason = confirmationRequiredReason(err);
        return { kind: "needsConfirmation", id, target };
      }
      return { kind: "failed", message: err instanceof Error ? err.message : String(err) };
    }
  }

  /**
   * Supply the page size for the paging commands when the binding carried
   * none — the one piece of viewport geometry core cannot know
   * (`panel/viewports.ts` owns the id set; the key layer may not name it).
   * An explicit `rows` in the keymap binding always wins.
   */
  #withPageRows(
    id: string,
    args: Record<string, unknown> | undefined,
  ): Record<string, unknown> | undefined {
    if (!isPageCommand(id)) {
      return args;
    }
    if (args != null && args.rows != null) {
      return args;
    }
    const rows = this.#pageRows?.();
    if (rows == null) {
      return args;
    }
    return { ...args, rows };
  }
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** Extract `pane` from command args when it is a valid side. */
function paneFromArgs(args: Record<string, unknown> | undefined): ExecutedPane | undefined {
  if (args === undefined) return undefined;
  const pane = args.pane;
  if (pane === "left" || pane === "right") return pane;
  return undefined;
}
