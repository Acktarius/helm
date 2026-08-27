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
  pageRows?: (pane?: ExecutedPane) => number | undefined;
  /**
   * Invoked when a resolved command contributes to the optimistic preview.
   * Absorbed movement calls it at absorption time; the later combined
   * dispatch does not call it again. `discardQueued` marks Home/End replacing
   * earlier queued movement, while `inFlight` names the one landing that can
   * still arrive first. Must stay cheap and receives no success guarantee.
   */
  onWillExecute?: (
    id: string,
    rows?: number,
    discardQueued?: boolean,
    inFlight?: MovementPreviewInFlight,
    pane?: ExecutedPane,
  ) => void;
}

export interface MovementPreviewInFlight {
  id: string;
  rows?: number;
  pane?: ExecutedPane;
}

interface ResolvedChord {
  resolution: ChordResolution;
  cacheableMovement: boolean;
}

interface HeldResolution {
  generation: number;
  request: Promise<ResolvedChord>;
}

/** What happened to a key press, for a caller that wants to show something. */
export type FeedOutcome =
  | { kind: "ignored" }
  | { kind: "pending"; sequence: readonly string[] }
  | { kind: "executed"; id: string; pane?: ExecutedPane; rows?: number }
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
  | { kind: "failed"; message: string; pane?: ExecutedPane };

/**
 * Accumulates chords until core resolves them.
 *
 * Deliberately a tiny class rather than free functions: the pending sequence
 * is state, and making it explicit is what stops it being smuggled into a
 * module-level variable that two panes would then share.
 */
interface MovementDispatch {
  id: string;
  args: Record<string, unknown> | undefined;
  direction?: 1 | -1;
  rows?: number;
}

interface QueuedMovement extends MovementDispatch {
  finish: (outcome: FeedOutcome) => void;
}

interface MovementDelivery {
  before: Promise<void>;
  blocked: boolean;
  release: () => void;
}

export class ChordResolver {
  #sequence: string[] = [];
  #pageRows: ((pane?: ExecutedPane) => number | undefined) | undefined;
  #onWillExecute:
    | ((
        id: string,
        rows?: number,
        discardQueued?: boolean,
        inFlight?: MovementPreviewInFlight,
        pane?: ExecutedPane,
      ) => void)
    | undefined;
  #heldMovement = new Map<string, HeldResolution>();
  #holdGeneration = 0;
  #ordinaryBarrierGeneration = 0;
  #movementInFlight = false;
  #movementQueue: QueuedMovement[] = [];
  #movementDeliveryTail = Promise.resolve();
  #movementDeliveriesReserved = 0;
  #activeMovement: MovementDispatch | null = null;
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
    this.#holdGeneration += 1;
    this.#sequence = [];
    this.#heldMovement.clear();
  }

  /** Forget the cached resolution for one physical key hold. */
  release(event: KeyEventLike): void {
    this.#holdGeneration += 1;
    this.#heldMovement.delete(physicalHoldKey(event));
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
    const generation = ++this.#holdGeneration;
    const chord = chordFromEvent(event);
    if (chord === null) {
      this.#heldMovement.clear();
      return { kind: "ignored" };
    }

    const holdKey =
      this.#sequence.length === 0 && isBareKey(event) ? physicalHoldKey(event) : undefined;
    if (holdKey === undefined) {
      this.#heldMovement.clear();
    }

    const delivery = holdKey === undefined ? undefined : this.#reserveMovementDelivery();
    return await this.#resolveAndExecute(chord, generation, holdKey, delivery);
  }

  async #resolveAndExecute(
    chord: string,
    generation: number,
    holdKey?: string,
    delivery?: MovementDelivery,
  ): Promise<FeedOutcome> {
    this.#lastConfirmationReason = null;
    let candidate: string[] | undefined;
    let resolved: ResolvedChord;
    let held = holdKey === undefined ? undefined : this.#heldMovement.get(holdKey);
    let ownsHeldRequest = false;
    try {
      if (held !== undefined) {
        resolved = await held.request;
        if (!resolved.cacheableMovement) {
          // The first delivery owns a Pending/Unbound/non-movement answer.
          // Later repeats wait until it has updated the ordinary chord state,
          // then resolve again from that state rather than consuming the same
          // answer twice.
          await delivery?.before;
          return await this.#resolveAndExecute(chord, generation, undefined, delivery);
        }
      } else {
        // A new physical key cannot build its candidate ahead of an earlier
        // bare key whose answer may turn into a multi-chord prefix. Same-hold
        // repeats still share the request above and pay no extra round trip.
        if (delivery?.blocked) {
          await delivery.before;
        }
        candidate = [...this.#sequence, chord];
        const request = this.#resolve(candidate);
        if (holdKey !== undefined) {
          held = { generation, request };
          this.#heldMovement.set(holdKey, held);
          ownsHeldRequest = true;
        }
        resolved = await request;
      }
    } catch (err) {
      if (!ownsHeldRequest && delivery?.blocked) {
        await delivery?.before;
      }
      delivery?.release();
      if (holdKey !== undefined && this.#heldMovement.get(holdKey) === held) {
        this.#heldMovement.delete(holdKey);
      }
      this.#ordinaryBarrierGeneration = Math.max(
        this.#ordinaryBarrierGeneration,
        generation,
      );
      this.#sequence = [];
      return { kind: "failed", message: err instanceof Error ? err.message : String(err) };
    }

    const resolution = resolved.resolution;
    if (!resolved.cacheableMovement) {
      this.#ordinaryBarrierGeneration = Math.max(
        this.#ordinaryBarrierGeneration,
        generation,
      );
      this.#clearHeldThrough(generation);
    }

    if (resolution === "Pending") {
      delivery?.release();
      const pending = candidate ?? [...this.#sequence, chord];
      this.#sequence = pending;
      return { kind: "pending", sequence: pending };
    }
    if (resolution === "Unbound") {
      delivery?.release();
      this.#sequence = [];
      const unbound = candidate ?? [...this.#sequence, chord];
      return { kind: "unbound", sequence: unbound };
    }

    this.#sequence = [];
    const { id, args } = resolution.Command;
    // Ctrl+D resolves to hotlist.go with no name — open the picker, never
    // Execute with a missing argument (and never the generic NamePrompt).
    if (requiresHotlistPicker(id)) {
      delivery?.release();
      return { kind: "needsHotlist" };
    }
    // Chord bindings for mkdir/rename omit the name; the shell prompts first.
    if (requiresNamePrompt(id)) {
      delivery?.release();
      return { kind: "needsName", id };
    }
    // Alt+F7 opens the find panel; only the panel's form dispatches
    // find.start (see overlays/routing.ts, opensFindPanelWithoutExecute).
    if (opensFindPanelWithoutExecute(id, isRecord(args) ? args : undefined)) {
      delivery?.release();
      return { kind: "executed", id };
    }
    const record = isRecord(args) ? args : undefined;
    const movement = movementDispatch(id, record);
    if (movement !== null && holdKey !== undefined) {
      await delivery?.before;
      if (
        !ownsHeldRequest &&
        held !== undefined &&
        this.#ordinaryBarrierGeneration > held.generation &&
        this.#ordinaryBarrierGeneration < generation
      ) {
        return await this.#resolveAndExecute(chord, generation, holdKey, delivery);
      }
      const outcome = this.#queueOrExecuteMovement(movement);
      delivery?.release();
      return await outcome;
    }
    delivery?.release();
    return await this.#executeResolved(id, record);
  }

  #clearHeldThrough(generation: number): void {
    for (const [key, held] of this.#heldMovement) {
      if (held.generation <= generation) {
        this.#heldMovement.delete(key);
      }
    }
  }

  #reserveMovementDelivery(): MovementDelivery {
    const before = this.#movementDeliveryTail;
    const blocked = this.#movementDeliveriesReserved > 0;
    this.#movementDeliveriesReserved += 1;
    let release!: () => void;
    let released = false;
    this.#movementDeliveryTail = new Promise<void>((resolve) => {
      release = () => {
        if (released) return;
        released = true;
        this.#movementDeliveriesReserved -= 1;
        resolve();
      };
    });
    return { before, blocked, release };
  }

  #queueOrExecuteMovement(movement: MovementDispatch): Promise<FeedOutcome> {
    if (!this.#movementInFlight) {
      this.#movementInFlight = true;
      return this.#executeMovement(movement, true);
    }

    const movementPane = paneFromArgs(movement.args);
    const activePane = paneFromArgs(this.#activeMovement?.args);
    const samePaneInFlight =
      this.#activeMovement !== null && activePane === movementPane
        ? {
            id: this.#activeMovement.id,
            rows: this.#activeMovement.rows,
            ...(activePane === undefined ? {} : { pane: activePane }),
          }
        : undefined;
    this.#onWillExecute?.(
      movement.id,
      movement.rows,
      movement.direction === undefined,
      samePaneInFlight,
      movementPane,
    );

    if (movement.direction === undefined) {
      const retained: QueuedMovement[] = [];
      for (const queued of this.#movementQueue) {
        if (sameMovementPane(queued.args, movement.args)) {
          queued.finish({ kind: "ignored" });
        } else {
          retained.push(queued);
        }
      }
      this.#movementQueue = retained;
    } else {
      const last = this.#movementQueue[this.#movementQueue.length - 1];
      if (
        last?.direction === movement.direction &&
        sameMovementTarget(last.args, movement.args)
      ) {
        last.rows = (last.rows ?? 0) + (movement.rows ?? 0);
        last.args = { ...last.args, rows: last.rows };
        return Promise.resolve({ kind: "ignored" });
      }
    }

    return new Promise<FeedOutcome>((finish) => {
      this.#movementQueue.push({ ...movement, finish });
    });
  }

  async #executeMovement(
    movement: MovementDispatch,
    preview = false,
  ): Promise<FeedOutcome> {
    this.#activeMovement = movement;
    const outcome = await this.#executeResolved(
      movement.id,
      movement.args,
      movement.rows,
      preview,
    );
    // A later keydown may already have been delivered while its shared core
    // resolution is still settling. Let every delivery reserved before this
    // landing enter the ordered queue before choosing the next run.
    const deliveredBeforeLanding = this.#movementDeliveryTail;
    await deliveredBeforeLanding;
    const next = this.#movementQueue.shift();
    if (next === undefined) {
      this.#movementInFlight = false;
      this.#activeMovement = null;
    } else {
      const dispatch =
        next.direction === undefined
          ? next
          : {
              ...next,
              id: next.direction === 1 ? "cursor.page_down" : "cursor.page_up",
              args: { ...next.args, rows: next.rows ?? 0 },
            };
      void this.#executeMovement(dispatch).then(next.finish);
    }
    return outcome;
  }

  async #executeResolved(
    id: string,
    args: Record<string, unknown> | undefined,
    rows?: number,
    preview = true,
  ): Promise<FeedOutcome> {
    try {
      if (preview) {
        this.#onWillExecute?.(id, rows, false, undefined, paneFromArgs(args));
      }
      await execute(id, args);
      const pane = paneFromArgs(args);
      return {
        kind: "executed",
        id,
        ...(pane === undefined ? {} : { pane }),
        ...(rows === undefined ? {} : { rows }),
      };
    } catch (err) {
      const target = confirmableDeleteCommand(id) ? confirmationRequiredTarget(err) : null;
      if (target !== null) {
        this.#lastConfirmationReason = confirmationRequiredReason(err);
        return { kind: "needsConfirmation", id, target };
      }
      const pane = paneFromArgs(args);
      return {
        kind: "failed",
        message: err instanceof Error ? err.message : String(err),
        ...(pane === undefined ? {} : { pane }),
      };
    }
  }

  async #resolve(candidate: string[]): Promise<ResolvedChord> {
    const result: QueryResult = await query({ ResolveChord: { sequence: candidate } });
    if (!("ChordResolution" in result)) {
      throw new Error(`expected a ChordResolution, got ${Object.keys(result)[0]}`);
    }
    const resolution = result.ChordResolution;
    if (resolution === "Pending" || resolution === "Unbound") {
      return { resolution, cacheableMovement: false };
    }
    const { id, args } = resolution.Command;
    const record = this.#withPageRows(id, isRecord(args) ? args : undefined);
    return {
      resolution: { Command: { id, args: record } },
      cacheableMovement: isSupportedMovementCommand(id),
    };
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
    const rows = this.#pageRows?.(paneFromArgs(args));
    if (rows == null) {
      return args;
    }
    return { ...args, rows };
  }
}

function isBareKey(event: KeyEventLike): boolean {
  return !event.ctrlKey && !event.altKey && !event.shiftKey && event.metaKey !== true;
}

function physicalHoldKey(event: KeyEventLike): string {
  if (event.code != null && event.code.length > 0) {
    return `code:${event.code}`;
  }
  const key = [...event.key].length === 1 ? event.key.toLowerCase() : event.key;
  return `key:${key}`;
}

function isSupportedMovementCommand(id: string): boolean {
  return (
    id === "cursor.up" ||
    id === "cursor.down" ||
    id === "cursor.page_up" ||
    id === "cursor.page_down" ||
    id === "cursor.first" ||
    id === "cursor.last"
  );
}

function movementDispatch(
  id: string,
  args: Record<string, unknown> | undefined,
): MovementDispatch | null {
  if (id === "cursor.up" || id === "cursor.down") {
    return {
      id,
      args,
      direction: id === "cursor.down" ? 1 : -1,
      rows: 1,
    };
  }
  if (id === "cursor.page_up" || id === "cursor.page_down") {
    return {
      id,
      args,
      direction: id === "cursor.page_down" ? 1 : -1,
      rows: normalizedPageRows(args),
    };
  }
  if (id === "cursor.first" || id === "cursor.last") {
    return { id, args };
  }
  return null;
}

function normalizedPageRows(args: Record<string, unknown> | undefined): number {
  const rows = args?.rows;
  return typeof rows === "number" && Number.isFinite(rows) && rows >= 0
    ? Math.floor(rows)
    : 1;
}

/** Same movement destination/options, ignoring the row count being combined. */
function sameMovementTarget(
  left: Record<string, unknown> | undefined,
  right: Record<string, unknown> | undefined,
): boolean {
  const leftKeys = Object.keys(left ?? {}).filter((key) => key !== "rows");
  const rightKeys = Object.keys(right ?? {}).filter((key) => key !== "rows");
  if (leftKeys.length !== rightKeys.length) return false;
  return leftKeys.every(
    (key) =>
      Object.prototype.hasOwnProperty.call(right, key) &&
      sameNormalizedValue(left?.[key], right?.[key]),
  );
}

/** Whether two movement commands address the same pane. */
function sameMovementPane(
  left: Record<string, unknown> | undefined,
  right: Record<string, unknown> | undefined,
): boolean {
  return paneFromArgs(left) === paneFromArgs(right);
}

function sameNormalizedValue(left: unknown, right: unknown): boolean {
  if (Object.is(left, right)) return true;
  if (Array.isArray(left) || Array.isArray(right)) {
    return (
      Array.isArray(left) &&
      Array.isArray(right) &&
      left.length === right.length &&
      left.every((value, index) => sameNormalizedValue(value, right[index]))
    );
  }
  if (!isRecord(left) || !isRecord(right)) return false;
  const leftKeys = Object.keys(left);
  const rightKeys = Object.keys(right);
  return (
    leftKeys.length === rightKeys.length &&
    leftKeys.every(
      (key) =>
        Object.prototype.hasOwnProperty.call(right, key) &&
        sameNormalizedValue(left[key], right[key]),
    )
  );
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
