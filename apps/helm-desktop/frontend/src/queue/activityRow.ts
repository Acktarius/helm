import { displayPathText } from "../nativePath";
import type { Query, QueryResult, UndoInfo } from "../generated/api";

export interface UndoPresentation {
  enabled: boolean;
  explanation: string;
}

function operationName(label: string | null | undefined): string {
  const trimmed = label?.trim();
  if (!trimmed) return "last file action";
  return `${trimmed.charAt(0).toUpperCase()}${trimmed.slice(1)}`;
}

/** Project the bounded core status into the icon's visible and spoken state. */
export function undoPresentation(undo: UndoInfo | undefined): UndoPresentation {
  if (undo === undefined) {
    return { enabled: false, explanation: "Undo status loading" };
  }

  if (undo.state === "Ready") {
    return {
      enabled: true,
      explanation: `Undo ${operationName(undo.operation_label)} (Ctrl+Z)`,
    };
  }

  const coreReason = undo.disabled_reason?.trim();
  if (coreReason) return { enabled: false, explanation: displayPathText(coreReason) };

  switch (undo.state) {
    case "Empty":
      return { enabled: false, explanation: "Nothing to undo" };
    case "Busy":
      return {
        enabled: false,
        explanation: "Wait for file work to finish before undoing",
      };
    case "Unavailable":
      return { enabled: false, explanation: "This action cannot be undone" };
  }
}

export function canActivateUndo(undo: UndoInfo | undefined): boolean {
  return undo?.state === "Ready";
}

/** The resolved command, including custom bindings, shares button readiness. */
export async function suppressUnavailableUndo(
  id: string,
  query: (query: Query) => Promise<QueryResult>,
  explain: (text: string) => void,
): Promise<boolean> {
  if (id !== "file.undo") return false;
  try {
    const result = await query("Undo");
    if (!("Undo" in result)) throw new Error("Missing Undo status");
    if (canActivateUndo(result.Undo)) return false;
    explain(undoPresentation(result.Undo).explanation);
  } catch {
    explain("Undo status is unavailable; try again");
  }
  return true;
}
