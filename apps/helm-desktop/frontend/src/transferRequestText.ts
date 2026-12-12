import type { TransferDraft, TransferRefusal } from "./generated/api";
import { formatBytes } from "./panel/format";

export function transferSummary(draft: TransferDraft): string {
  const origin = draft.origin?.kind === "pane" ? `${draft.origin.pane} pane` : draft.origin?.kind === "dropped" ? "dropped items" : "Unknown source";
  return `Source: ${origin} · ${draft.count} ${draft.count === 1 ? "item" : "items"} · Total: ${draft.total_bytes == null ? "Unknown" : formatBytes(draft.total_bytes)}`;
}

export function transferRefusal(reason: TransferRefusal): string {
  switch (reason) {
    case "InterpretationChanged": return "The destination's meaning changed. Check the displayed interpretation and confirm again.";
    case "StaleCapture": return "The selection or location changed. Cancel and reopen Copy or Move to choose it again.";
    case "Busy": return "Waiting for the previous destination check.";
    case "InvalidPath": return "Enter a full path of at most 1024 bytes, without control characters.";
    case "Unavailable": return "The source or destination location is unavailable.";
    case "MissingDirectory": return "The destination directory does not exist. Choose an existing directory.";
    case "NotDirectory": return "The destination must be a directory for these items.";
    case "UnsupportedDirectoryAlias": return "This directory link cannot be used safely as a destination.";
    case "ReadOnly": return "The provider does not support the writes required for this transfer.";
    case "UnsupportedSource": return "This source cannot be transferred by its provider.";
    case "SameSource": return "The destination is the source itself. Choose another path.";
    case "Descendant": return "A directory cannot be transferred into itself or one of its children.";
    case "IdentityUnavailable": return "Cannot establish whether these directory locations share storage. Choose locations with comparable directory identities.";
  }
}
