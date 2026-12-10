import type { GitMarker, GitWindow, SvnMarker } from "../generated/api";

/** Git porcelain v2 status letters, in words. `.` means no change on that side. */
const MARKER_WORDS: Record<string, string> = {
  M: "Modified", T: "Type changed", A: "Added", D: "Deleted", R: "Renamed",
  C: "Copied", U: "Unmerged", "?": "Untracked", "!": "Ignored",
};

export function markerLabel(side: "Staged" | "Unstaged", marker: string): string {
  return marker === "." ? `${side}: no change` : `${side}: ${MARKER_WORDS[marker] ?? marker}`;
}

export function gitMarkerAt(git: GitWindow | null | undefined, row: number): GitMarker | null {
  if (!git || git.state === "pending" || git.state === "unavailable") return null;
  return git.markers[row] ?? null;
}

export function describeGitMarker(marker: GitMarker): { text: string; label: string } {
  if (marker === "ignored") return { text: "I", label: "Ignored" };
  if ("folder" in marker) {
    const count = marker.folder.changed_descendants;
    return { text: `+${count}`, label: `${count} changed ${count === 1 ? "descendant" : "descendants"}` };
  }
  const { index, worktree, conflicted } = marker.change;
  if (index === "?" && worktree === "?") return { text: "N", label: "Untracked" };
  return {
    text: conflicted ? "!" : `${index === "." ? " " : index}${worktree === "." ? " " : worktree}`,
    label: `${markerLabel("Staged", index)}, ${markerLabel("Unstaged", worktree)}${conflicted ? ", conflict" : ""}`,
  };
}

const SVN_WORDS: Record<string, string> = {
  " ": "No change", M: "Modified", A: "Added", D: "Scheduled for deletion", R: "Replaced",
  C: "Conflicted", "!": "Missing", B: "Incomplete", "?": "Unversioned", "~": "Obstructed",
  G: "Merged", "*": "Other SVN status", X: "External", I: "Ignored", S: "Switched", K: "Local lock",
};

export function describeSvnMarker(marker: SvnMarker) {
  if ("folder" in marker) return describeGitMarker(marker);
  const { content, properties, tree_conflicted } = marker.change;
  const labels = [];
  if (content !== " ") labels.push(SVN_WORDS[content] ?? content);
  if (properties !== " ") labels.push("Properties: " + (SVN_WORDS[properties] ?? properties));
  if (tree_conflicted) labels.push("Tree conflict");
  const conflict = tree_conflicted || content === "C" || properties === "C";
  const letter = content === "?" ? "N" : content === "!" ? "\u2212" : content;
  return { text: conflict ? "!" : (letter + properties).trim(), label: labels.join(", ") };
}

export function gitHeader(git: GitWindow): string {
  const state = git.state === "stale" ? "stale (markers may be out of date)"
    : git.state === "unavailable" && git.reason ? `unavailable (${git.reason})`
    : git.state;
  const branch = git.branch ?? (git.detached_commit ? `detached ${git.detached_commit.slice(0, 7)}` : null);
  const divergence = git.ahead_behind ? `↑${git.ahead_behind.ahead} ↓${git.ahead_behind.behind}` : null;
  return [`Git ${state}`, branch, divergence].filter(Boolean).join(" · ");
}
