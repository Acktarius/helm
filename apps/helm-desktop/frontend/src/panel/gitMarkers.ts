import type { GitMarker, GitWindow } from "../generated/api";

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
  if (marker === "ignored") return { text: "!!", label: "Ignored" };
  if ("folder" in marker) {
    const count = marker.folder.changed_descendants;
    return { text: `+${count}`, label: `${count} changed ${count === 1 ? "descendant" : "descendants"}` };
  }
  const { index, worktree, conflicted } = marker.change;
  return {
    text: `${index === "." ? " " : index}${worktree === "." ? " " : worktree}${conflicted ? "*" : ""}`,
    label: `${markerLabel("Staged", index)}, ${markerLabel("Unstaged", worktree)}${conflicted ? ", conflict" : ""}`,
  };
}

export function gitHeader(git: GitWindow): string {
  const state = git.state === "stale" ? "stale (markers may be out of date)"
    : git.state === "unavailable" && git.reason ? `unavailable (${git.reason})`
    : git.state;
  const branch = git.branch ?? (git.detached_commit ? `detached ${git.detached_commit.slice(0, 7)}` : null);
  const divergence = git.ahead_behind ? `↑${git.ahead_behind.ahead} ↓${git.ahead_behind.behind}` : null;
  return [`Git ${state}`, branch, divergence].filter(Boolean).join(" · ");
}
