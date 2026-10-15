import { For, Show } from "solid-js";
import type { JobConflict } from "../generated/api";
import { formatBytes, formatModified } from "../panel/format";

/** Captured question data only. No provider lookup or current-job refresh. */
export function CollisionComparison(props: { collision: JobConflict }) {
  const sides = () => [
    { label: "Incoming item", path: props.collision.source, facts: props.collision.incoming },
    { label: "Existing destination", path: props.collision.target, facts: props.collision.existing },
  ];
  return <div class="collision-comparison">
    <For each={sides()}>{(side) => {
      const modified = () => {
        const seconds = side.facts?.modified;
        if (seconds == null) return undefined;
        const date = new Date(seconds * 1000);
        return Number.isNaN(date.getTime()) ? undefined : date;
      };
      return <section aria-label={side.label}>
        <h3>{side.label}</h3>
        <p class="collision-comparison__path">{side.path ?? "No source path"}</p>
        <Show when={side.label === "Incoming item" && side.facts?.kind === "Symlink"}>
          <p>Source symlink metadata; target payload size unavailable.</p>
        </Show>
        <dl>
          <dt>Kind</dt><dd>{side.facts?.kind ?? "Unavailable"}</dd>
          <dt>{side.facts?.kind === "File" ? "File size" : "Size"}</dt>
          <dd>{side.facts?.size == null ? "Unavailable" : formatBytes(side.facts.size)}</dd>
          <dt>Modified</dt><dd><Show when={modified()} fallback="Unavailable">{(date) =>
            <time dateTime={date().toISOString()}>{formatModified(side.facts?.modified)}:{String(date().getSeconds()).padStart(2, "0")}</time>
          }</Show></dd>
        </dl>
      </section>;
    }}</For>
  </div>;
}
