import { createSignal } from "solid-js";
import type { Command, Query, QueryResult, TransferDraft, TransferOperation, TransferValidation } from "./generated/api";
import { trackStarting } from "./queue/starting";

export type TransferQuery = (query: Query) => Promise<QueryResult>;
export interface TransferRequestState {
  owner: number;
  operation: TransferOperation;
  draft?: TransferDraft;
  destination: string;
  revision: number;
  validation?: TransferValidation;
  confirming: boolean;
  error?: string;
  accepted: boolean;
}

/** One workspace owner survives component dismissal, including an outstanding probe. */
export class TransferRequests {
  readonly state;
  readonly #set;
  #owner = 0;
  #probe = false;
  #dirty = false;
  #retry: ReturnType<typeof setTimeout> | undefined;
  #dialog: { owner: number; close: () => void } | undefined;

  constructor(
    private readonly capture: <T>(read: () => Promise<T>) => Promise<T>,
    private readonly query: TransferQuery,
    private readonly send: (command: Command) => Promise<QueryResult | null>,
  ) {
    [this.state, this.#set] = createSignal<TransferRequestState | null>(null);
  }

  async open(operation: TransferOperation): Promise<null> {
    const previous = this.state();
    this.dismiss();
    clearTimeout(this.#retry);
    // A native close event may arrive after replacement unmounts its owner.
    if (previous?.draft && this.state()?.owner === previous.owner) {
      void this.query({ ReleaseTransfer: { capture: previous.draft.capture } }).catch(() => undefined);
    }
    const owner = ++this.#owner;
    this.#set({ owner, operation, destination: "", revision: 0, confirming: false, accepted: false });
    try {
      // Enqueued immediately, before another workspace command can change the chosen set.
      const result = await this.capture(() => this.query({ PrepareTransfer: { operation } }));
      if (typeof result === "string" || !("TransferDraft" in result)) throw new Error("Transfer preparation did not return a draft.");
      const draft = result.TransferDraft;
      if (this.state()?.owner !== owner) {
        void this.query({ ReleaseTransfer: { capture: draft.capture } }).catch(() => undefined);
        return null;
      }
      this.#set(s => s && { ...s, draft, destination: draft.destination });
      this.#dirty = true;
      void this.#validate();
    } catch (error) { this.#error(owner, error); }
    return null;
  }

  dismiss(owner = this.state()?.owner): void {
    const s = this.state();
    if (!s || s.owner !== owner) return;
    if (this.#dialog?.owner === owner) { this.#dialog.close(); return; }
    clearTimeout(this.#retry);
    this.#set(null);
    this.#dirty = false;
    if (s.draft) void this.query({ ReleaseTransfer: { capture: s.draft.capture } }).catch(() => undefined);
  }

  /** Native close owns disposal; replacement also calls close before unmount. */
  attachDialog(owner: number, close: () => void): () => void {
    this.#dialog = { owner, close };
    return () => { if (this.#dialog?.owner === owner) this.#dialog = undefined; };
  }

  edit(destination: string): void {
    this.#set(s => s && !s.confirming ? { ...s, destination, revision: s.revision + 1, validation: undefined, error: undefined } : s);
    this.#dirty = true;
    void this.#validate();
  }

  async confirm(): Promise<void> {
    const s = this.state();
    // A changed meaning is acknowledged by another explicit, freshly checked confirmation.
    if (!s?.draft || s.confirming || s.accepted || this.#probe || (s.validation?.refusal != null && s.validation.refusal !== "InterpretationChanged") || !s.validation?.interpretation) return;
    this.#probe = true;
    this.#set({ ...s, confirming: true, error: undefined });
    try {
      const result = await trackStarting(s.operation === "Copy" ? "file.copy" : "file.move", this.send({ ConfirmTransfer: {
        capture: s.draft.capture, destination: s.destination, interpretation: s.validation.interpretation,
      } }));
      if (this.state()?.owner !== s.owner) return;
      if (!result || typeof result === "string" || !("TransferConfirmation" in result)) throw new Error("Transfer confirmation did not return a result.");
      const confirmation = result.TransferConfirmation;
      this.#set(current => current && { ...current, confirming: false, validation: confirmation.validation, accepted: confirmation.job != null });
      if (confirmation.validation.refusal === "Busy") this.#retryCurrent();
    } catch (error) { this.#error(s.owner, error); }
    finally { this.#probe = false; void this.#validate(); }
  }

  #error(owner: number, error: unknown): void {
    if (this.state()?.owner === owner) this.#set(s => s && { ...s, confirming: false, error: String(error) });
  }

  async #validate(): Promise<void> {
    const s = this.state();
    if (this.#probe || !this.#dirty || !s?.draft || s.confirming || s.accepted) return;
    this.#probe = true;
    this.#dirty = false;
    try {
      const result = await this.query({ ValidateTransfer: { capture: s.draft.capture, destination: s.destination } });
      const current = this.state();
      if (current?.owner !== s.owner || current.revision !== s.revision) return;
      if (typeof result === "string" || !("TransferValidation" in result)) throw new Error("Destination validation did not return a result.");
      this.#set({ ...current, validation: result.TransferValidation });
      if (result.TransferValidation.refusal === "Busy") this.#retryCurrent();
    } catch (error) { this.#error(s.owner, error); }
    finally {
      this.#probe = false;
      // Even an obsolete owner's completion must service the current dialog/input.
      if (this.#dirty) void this.#validate();
    }
  }

  #retryCurrent(): void {
    clearTimeout(this.#retry);
    this.#retry = setTimeout(() => {
      if (!this.state()) return;
      this.#dirty = true;
      void this.#validate();
    }, 250);
  }
}
