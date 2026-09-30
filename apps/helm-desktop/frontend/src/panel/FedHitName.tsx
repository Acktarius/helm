import { Show } from "solid-js";

import { nameEllipsisParts, relativeHitLocation, splitHitPath, type NameSegment } from "../overlays/find";

const text = (parts: NameSegment[]) => parts.map((part) => part.text).join("");

/**
 * A fed pane row's name (workspace-find-redesign 4.3; FIND.md "The
 * results-pane exit"): the hit's FILE name, then where it is relative to the
 * submitted search root as secondary text — the Find dialog's own helpers,
 * so both read the same. A long name truncates in the middle and keeps its
 * extension; the location gives way first. The core row's full path (`path`)
 * stays the tooltip and is what file actions use — presentation only.
 */
export function FedHitName(props: { path: string; root: string }) {
  const parts = () => nameEllipsisParts(splitHitPath(props.path).name, null);
  return (
    <span class="row__hit" title={props.path}>
      <span class="row__hit-name">
        <span class="row__hit-name-head">{text(parts().head)}</span>
        <Show when={parts().tail.length > 0}>
          <span class="row__hit-name-tail">{text(parts().tail)}</span>
        </Show>
      </span>
      <span class="row__hit-location">{relativeHitLocation(props.path, [props.root])}</span>
    </span>
  );
}
