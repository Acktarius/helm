import { For, Show } from "solid-js";
import type { SyncAction, SyncClassification, SyncRow, SyncStartArgs, SyncWindowAnswer } from "../generated/api";
import { displayPath } from "../nativePath";
import { formatBytes, formatModified } from "../panel/format";
import { Glyph } from "./Glyph";

const reasons: Record<SyncClassification, string> = {
  left_only: "Left only", right_only: "Right only", left_newer: "Left newer", right_newer: "Right newer",
  metadata_differs: "Metadata differs", content_differs: "Content differs",
  equal_content: "Identical content", equal_metadata: "Metadata matches",
  type_conflict: "Type conflict", unreadable: "Unreadable",
};
const actions: Record<SyncAction, string> = {
  automatic: "Automatic", copy_left_to_right: "Copy right", copy_right_to_left: "Copy left",
  delete_right: "Delete right", skip: "Skip",
};

export const hasIssue = (row: SyncRow) => row.classification === "type_conflict" || row.classification === "unreadable";
export const different = (row: SyncRow) => !row.classification.startsWith("equal_");

function choices(row: SyncRow, options: SyncStartArgs): SyncAction[] {
  const [left, right] = row.kinds;
  const result: SyncAction[] = ["automatic"];
  if (left) result.push("copy_left_to_right");
  if (right) result.push("copy_right_to_left");
  if (!left && options.asymmetric && (right === "file" || (right === "directory" && options.subdirs))) {
    result.push("delete_right");
  }
  return [...result, "skip"];
}

function replacesNewer(row: SyncRow) {
  const [left, right] = row.mtimes;
  if (left == null || right == null || !row.kinds.every(kind => kind === "file")) return false;
  return row.action === "copy_left_to_right" && left < right || row.action === "copy_right_to_left" && right < left;
}

function explanation(row: SyncRow) {
  if (row.issue) return row.issue;
  if (row.classification === "type_conflict") return "Resolve the file and folder conflict in the panes.";
  if (row.action === "delete_right") return "Remove the right entry. Review the deletion method in the plan.";
  if (row.action === "skip") return "Neither side will change.";
  const target = row.action === "copy_left_to_right" ? 1 : 0;
  const side = target === 1 ? "right" : "left";
  if (row.kinds[1 - target] === "directory") return `Folder on the ${side}. Review its contents separately.`;
  if (!row.kinds[target]) return `Create a file on the ${side}.`;
  return `Overwrite the ${replacesNewer(row) ? "newer " : ""}file on the ${side}.`;
}

const sides = ["Left", "Right"] as const;

// Keep suffixes such as "_count.final" visible when a common prefix is very long.
function PathName(props: { path: string }) {
  const tail = () => props.path.length > 24 ? props.path.match(/.{16}$/u)?.[0] ?? "" : "";
  return <bdi>{tail()
    ? <><span>{props.path.slice(0, -tail().length)}</span><span class="sync-name-end">{tail()}</span></>
    : props.path}</bdi>;
}

function Observation(props: { row: SyncRow; index: 0 | 1; open: boolean; toggle: () => void }) {
  const { row, index } = props;
  const kind = row.kinds[index];
  const size = row.size_bytes[index];
  const path = row.relative_path || "Roots";
  const newer = row.classification === (index === 0 ? "left_newer" : "right_newer");
  const missing = !kind && row.classification !== "unreadable";
  return <td>
    <button type="button" class="sync-file" classList={{ "sync-missing": missing }}
      aria-label={`${sides[index]}: ${path}`} aria-expanded={props.open} title={path} onClick={props.toggle}>
      <Show when={!missing} fallback={`Not on ${sides[index].toLowerCase()}`}>
        <span class="sync-name">
          <Glyph class="sync-icon" name={kind === "directory" ? "dir" : kind === "link" ? "symlink" : kind ? "file" : "warning"} />
          <PathName path={path} />
        </span>
        <span class="sync-meta">
          <span title={size == null ? undefined : `${size.toLocaleString()} bytes`}>
            {kind === "directory" ? "Folder" : kind === "link" ? "Link" : size == null ? "Unknown" : formatBytes(size)}
          </span>
          <span classList={{ "sync-newer": newer }}>{formatModified(row.mtimes[index])}</span>
        </span>
      </Show>
    </button>
  </td>;
}

export function SyncTable(props: {
  view: SyncWindowAnswer;
  rows: SyncRow[];
  options: SyncStartArgs;
  locked: boolean;
  selected?: string;
  select: (path?: string) => void;
  override: (path: string, action: SyncAction) => void;
}) {
  const root = (index: 0 | 1) => {
    const path = () => displayPath(index === 0 ? props.view.left : props.view.right);
    return <th scope="col">
      <div class="sync-side"><strong>{sides[index]}</strong>{props.view.observed_entries[index].toLocaleString()} scanned</div>
      <span class="sync-name" title={path()}><Glyph name="dir" class="sync-icon" /><PathName path={path()} /></span>
    </th>;
  };
  return <table class="comparison-sync">
    <thead data-testid="comparison-roots"><tr>{root(0)}<th scope="col">Proposed action</th>{root(1)}</tr></thead>
    <tbody><For each={props.rows} fallback={<tr><td colSpan={3}>
      {props.view.status === "scanning" ? "Comparing folders…" : "No results on this page"}
    </td></tr>}>{(row) => {
      const open = () => props.selected === row.relative_path;
      const toggle = () => props.select(open() ? undefined : row.relative_path);
      const editable = () => !props.locked && !!row.relative_path && !hasIssue(row) && (different(row) || open() || row.action !== "skip");
      const risk = replacesNewer(row);
      return <>
        <tr classList={{ "comparison-selected": open() }}>
          <Observation row={row} index={0} open={open()} toggle={toggle} />
          <td class="sync-action" classList={{ "sync-risk": risk || row.action === "delete_right" }}>
            <span class="sync-choice" data-action={row.action}>
              <Show when={row.action === "copy_left_to_right" || row.action === "copy_right_to_left"}>
                <Glyph class="sync-icon" name={row.action === "copy_left_to_right" ? "arrowRight" : "arrowLeft"} />
              </Show>
              {actions[row.action]}
              <Show when={editable()}>
                <Glyph class="sync-icon" name="caretDown" />
                <select aria-label={`Action for ${row.relative_path}`} value={row.action} onChange={(e) => {
                  const value = e.currentTarget.value as SyncAction;
                  e.currentTarget.value = row.action;
                  props.override(row.relative_path, value);
                }}>
                  <For each={choices(row, props.options)}>{action =>
                    <option value={action} selected={action === row.action}>{actions[action]}</option>
                  }</For>
                </select>
              </Show>
            </span>
            <div classList={{ "sync-warning": hasIssue(row) }}>{reasons[row.classification]}</div>
            <Show when={risk}><strong>Overwrites newer</strong></Show>
          </td>
          <Observation row={row} index={1} open={open()} toggle={toggle} />
        </tr>
        <Show when={open() || row.issue}>
          <tr class="sync-detail"><td colSpan={3}>
            <bdi>{row.relative_path || "Roots"}</bdi> · {explanation(row)}
          </td></tr>
        </Show>
      </>;
    }}</For></tbody>
  </table>;
}
