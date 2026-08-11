import type { Command, PaneSide, QueryResult, WorkspaceSnapshot } from "./generated/api";
import { sendCoreCommand } from "./coreCommandBridge";

export type CommandSender = (command: Command) => Promise<QueryResult | null>;
export type AddressedOutcome = "published" | "superseded" | "stale";

export interface AddressedRefresh<C, W> {
  tab: number;
  chrome: C;
  window: W;
}

export interface AddressedCommand<C, W> {
  pane: PaneSide;
  tab: number;
  mutation: Command;
  refreshWorkspace: () => Promise<WorkspaceSnapshot>;
  refetch: () => Promise<AddressedRefresh<C, W>>;
  publish: (result: AddressedRefresh<C, W>) => void;
}

/**
 * The workspace command exclusion domain. Public methods enqueue; the scoped
 * sender passed into a unit is deliberately private so an atomic unit cannot
 * re-enter its own queue and deadlock.
 */
export class CoreCommandGateway {
  #tail: Promise<void> = Promise.resolve();
  #tokens: Record<PaneSide, number> = { left: 0, right: 0 };

  constructor(private readonly send: CommandSender) {}

  dispatch(command: Command): Promise<QueryResult | null> {
    return this.#enqueue((raw) => raw(command));
  }

  execute(id: string, args?: Record<string, unknown>): Promise<QueryResult | null> {
    return this.dispatch({ Execute: { id, ...(args === undefined ? {} : { args }) } });
  }

  addressed<C, W>(intent: AddressedCommand<C, W>): Promise<AddressedOutcome> {
    const token = ++this.#tokens[intent.pane];
    return this.#enqueue(async (raw) => {
      await raw({ Execute: { id: "tab.activate", args: { tab: intent.tab } } });
      const workspace = await intent.refreshWorkspace();
      if (
        workspace.active_side !== intent.pane
        || activeTab(workspace, intent.pane) !== intent.tab
      ) {
        return "stale";
      }
      if (this.#tokens[intent.pane] !== token) return "superseded";

      await raw(intent.mutation);
      const result = await intent.refetch();
      if (this.#tokens[intent.pane] !== token) return "superseded";
      if (result.tab !== intent.tab) return "stale";
      intent.publish(result);
      return "published";
    });
  }

  #enqueue<T>(unit: (raw: CommandSender) => Promise<T>): Promise<T> {
    const run = this.#tail.then(() => unit(this.send));
    this.#tail = run.then(() => undefined, () => undefined);
    return run;
  }
}

function activeTab(workspace: WorkspaceSnapshot, pane: PaneSide): number {
  return pane === "left" ? workspace.left.active_tab : workspace.right.active_tab;
}

/** The sole production, workspace-wide gateway instance. */
export const coreCommands = new CoreCommandGateway(sendCoreCommand);
export const dispatch = coreCommands.dispatch.bind(coreCommands);
export const execute = coreCommands.execute.bind(coreCommands);
