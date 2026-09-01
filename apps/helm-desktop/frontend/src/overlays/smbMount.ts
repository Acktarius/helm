/** State and request sequencing for the assisted SMB handoff dialog. */
import type {
  Query,
  QueryResult,
  SmbMountAssistance,
} from "../generated/api";

export type SmbMountAssistanceStatus = "idle" | "loading" | "ready" | "error";

export interface SmbMountAssistanceSnapshot {
  host: string;
  share: string;
  plan: SmbMountAssistance | null;
  error: string | null;
  status: SmbMountAssistanceStatus;
}

export interface SmbMountAssistanceController {
  snapshot: () => SmbMountAssistanceSnapshot;
  setShare: (share: string) => void;
  preview: () => Promise<void>;
  dispose: () => void;
}

export type SmbMountQuery = (request: Query) => Promise<QueryResult>;
export type ClipboardWrite = (text: string) => Promise<void>;
export type SmbMountExecute = (
  id: string,
  args?: Record<string, unknown>,
) => Promise<unknown>;
export type SmbMountAction = "preview" | "copy" | "open";

export interface SmbMountActionSnapshot {
  share: string;
  busyAction: SmbMountAction | null;
  error: string | null;
  announcement: string;
}

export interface SmbMountActionGate {
  snapshot: () => SmbMountActionSnapshot;
  setShare: (share: string) => void;
  run: (
    action: SmbMountAction,
    operation: () => Promise<void>,
    success: string,
  ) => Promise<void>;
  dispose: () => void;
}

/**
 * Keep async action feedback attached to the share that started it. Changing
 * the share invalidates both success and failure from older work.
 */
export function createSmbMountActionGate(): SmbMountActionGate {
  let share = "";
  let busyAction: SmbMountAction | null = null;
  let error: string | null = null;
  let announcement = "";
  let generation = 0;
  let alive = true;

  return {
    snapshot: () => ({ announcement, busyAction, error, share }),
    setShare: (nextShare) => {
      if (nextShare === share) return;
      share = nextShare;
      generation += 1;
      busyAction = null;
      error = null;
      announcement = "";
    },
    run: async (action, operation, success) => {
      const actionGeneration = ++generation;
      const actionShare = share;
      busyAction = action;
      error = null;
      announcement = "";
      try {
        await operation();
        if (alive && actionGeneration === generation && actionShare === share) {
          announcement = success;
        }
      } catch (reason) {
        if (alive && actionGeneration === generation && actionShare === share) {
          error = reason instanceof Error ? reason.message : String(reason);
        }
      } finally {
        if (alive && actionGeneration === generation && actionShare === share) {
          busyAction = null;
        }
      }
    },
    dispose: () => {
      alive = false;
      generation += 1;
      busyAction = null;
    },
  };
}

/** Write only the exact copyable command returned by core. */
export async function copySmbMountCommand(
  command: string,
  writeText: ClipboardWrite = (text) => navigator.clipboard.writeText(text),
): Promise<void> {
  await writeText(command);
}

/** Ask core to rebuild and open the plan from host/share, targeting a pane when given. */
export async function openSmbMountAssistance(
  host: string,
  share: string,
  execute: SmbMountExecute,
  pane?: "left" | "right",
): Promise<void> {
  await execute(
    "locations.open_smb_assist",
    pane == null ? { host, share } : { host, share, pane },
  );
}

export function createSmbMountAssistanceController(
  host: string,
  runQuery: SmbMountQuery,
): SmbMountAssistanceController {
  let share = "";
  let plan: SmbMountAssistance | null = null;
  let error: string | null = null;
  let status: SmbMountAssistanceStatus = "idle";
  let newestRequest = 0;
  let alive = true;

  return {
    snapshot: () => ({ error, host, plan, share, status }),
    setShare: (nextShare) => {
      if (nextShare === share) return;
      share = nextShare;
      plan = null;
      error = null;
      status = "idle";
      newestRequest += 1;
    },
    preview: async () => {
      const request = ++newestRequest;
      const requestedShare = share;
      if (requestedShare.trim() === "") {
        plan = null;
        error = "Enter a share name to preview assistance.";
        status = "error";
        return;
      }

      plan = null;
      error = null;
      status = "loading";
      try {
        const result = await runQuery({
          SmbMountAssistance: { host, share: requestedShare },
        });
        if (!alive || request !== newestRequest) return;
        if (!("SmbMountAssistance" in result)) {
          throw new Error(
            `expected an SmbMountAssistance result, got ${Object.keys(result)[0]}`,
          );
        }
        plan = result.SmbMountAssistance;
        error = null;
        status = "ready";
      } catch (reason) {
        if (!alive || request !== newestRequest) return;
        plan = null;
        error = reason instanceof Error ? reason.message : String(reason);
        status = "error";
      }
    },
    dispose: () => {
      alive = false;
      newestRequest += 1;
    },
  };
}
