/**
 * Settings footer status: in-flight writes, the quiet outcome of the
 * highest-issued generation, and the idle copy per section.
 */
import type { SettingsSectionId } from "./settings";

export type SettingsSaveState =
  | { kind: "idle" }
  | { kind: "saving"; pending: number }
  | { kind: "error"; reason: string };

export const FOOTER_IDLE_COPY: Record<SettingsSectionId, string> = {
  appearance: "Changes apply immediately; use this sample to compare readability.",
  keymap: "Changes apply immediately.",
  tools: "The editor command is saved with Save editor; other choices apply immediately.",
  general: "Changes apply immediately.",
};

export class SettingsSaveTracker {
  #issued = 0;
  #pending = 0;
  #highestSettled = 0;
  #quiet: SettingsSaveState = { kind: "idle" };
  #state: SettingsSaveState = { kind: "idle" };

  constructor(private readonly onChange: (state: SettingsSaveState) => void) {}

  /** Wrap any write so its lifecycle is tracked; returns a function with the
   *  same signature that resolves/rejects exactly as the original did. */
  track<A extends unknown[], R>(write: (...args: A) => Promise<R>): (...args: A) => Promise<R> {
    return (...args: A): Promise<R> => {
      this.#issued += 1;
      const generation = this.#issued;
      this.#pending += 1;
      this.#set({ kind: "saving", pending: this.#pending });
      return write(...args).then(
        (value) => {
          this.#onSettle(generation, { kind: "idle" });
          return value;
        },
        (err: unknown) => {
          const reason = err instanceof Error ? err.message : String(err);
          this.#onSettle(generation, { kind: "error", reason });
          throw err;
        },
      );
    };
  }

  state(): SettingsSaveState {
    return this.#state;
  }

  #onSettle(generation: number, quiet: SettingsSaveState): void {
    this.#pending -= 1;
    if (generation >= this.#highestSettled) {
      this.#highestSettled = generation;
      this.#quiet = quiet;
    }
    if (this.#pending > 0) {
      this.#set({ kind: "saving", pending: this.#pending });
      return;
    }
    this.#set(this.#quiet);
  }

  #set(state: SettingsSaveState): void {
    this.#state = state;
    this.onChange(state);
  }
}
