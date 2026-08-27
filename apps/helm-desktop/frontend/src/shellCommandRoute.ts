import {
  confirmableDeleteCommand,
  confirmationRequiredReason,
  confirmationRequiredTarget,
  type ChosenSetMark,
  type ConfirmDeleteRequest,
} from "./keys/confirmDelete";
import { requiresNamePrompt } from "./keys/namePrompt";
import { requiresHotlistPicker } from "./overlays/hotlist";
import { opensFindPanelWithoutExecute } from "./overlays/routing";

interface ShellConfirmDeleteGate {
  mark: (tab: number | null) => ChosenSetMark;
  request: (request: ConfirmDeleteRequest, mark: ChosenSetMark) => boolean;
}

export interface ShellCommandRouteDependencies {
  execute: (id: string) => Promise<unknown>;
  activeTab: () => number | null;
  confirmDelete: ShellConfirmDeleteGate;
  onExecuted: (id: string) => void;
  onNeedsName: (id: string) => void;
  onNeedsHotlist: () => void;
  onFailed: (message: string) => void;
}

export type ShellCommandRouteOutcome =
  | { kind: "executed" }
  | { kind: "needsName" }
  | { kind: "needsHotlist" }
  | { kind: "needsConfirmation" }
  | { kind: "failed" };

/** Bind shell dependencies once; palette and discoverability chrome share this caller. */
export function createShellCommandActivator(
  dependencies: ShellCommandRouteDependencies,
): (id: string) => Promise<ShellCommandRouteOutcome> {
  return (id) => routeShellCommand(id, dependencies);
}

/** Route a command id chosen by shell chrome through one tested entry point. */
export async function routeShellCommand(
  id: string,
  dependencies: ShellCommandRouteDependencies,
): Promise<ShellCommandRouteOutcome> {
  if (requiresHotlistPicker(id)) {
    dependencies.onNeedsHotlist();
    return { kind: "needsHotlist" };
  }
  if (requiresNamePrompt(id)) {
    dependencies.onNeedsName(id);
    return { kind: "needsName" };
  }
  // Shell chrome invokes find.start with no args — open the panel, never
  // start a match-all walk (overlays/routing.ts, opensFindPanelWithoutExecute).
  if (opensFindPanelWithoutExecute(id)) {
    dependencies.onExecuted(id);
    return { kind: "executed" };
  }

  const mark = dependencies.confirmDelete.mark(dependencies.activeTab());
  try {
    await dependencies.execute(id);
    dependencies.onExecuted(id);
    return { kind: "executed" };
  } catch (err) {
    const target = confirmableDeleteCommand(id) ? confirmationRequiredTarget(err) : null;
    if (target !== null) {
      const reason = confirmationRequiredReason(err) ?? undefined;
      dependencies.confirmDelete.request({ commandId: id, target, reason }, mark);
      return { kind: "needsConfirmation" };
    }
    dependencies.onFailed(err instanceof Error ? err.message : String(err));
    return { kind: "failed" };
  }
}
