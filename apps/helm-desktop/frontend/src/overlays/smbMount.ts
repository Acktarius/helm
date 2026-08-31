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

/** Write only the exact copyable command returned by core. */
export async function copySmbMountCommand(
  command: string,
  writeText: ClipboardWrite = (text) => navigator.clipboard.writeText(text),
): Promise<void> {
  await writeText(command);
}

/** Ask core to rebuild and open the plan from host/share only. */
export async function openSmbMountAssistance(
  host: string,
  share: string,
  execute: SmbMountExecute,
): Promise<void> {
  await execute("locations.open_smb_assist", { host, share });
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
