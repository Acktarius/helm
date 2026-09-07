/**
 * Bounded six-row sample in Appearance. Reuses listing row classes and
 * Phosphor type marks so density/icon-size tokens show on this surface
 * without mounting a workspace or enumerating a directory.
 */
import { For } from "solid-js";

import { PHOSPHOR_VIEWBOX, phosphorPaths } from "../icons/phosphor";
import { lookup } from "../panel/fileTypeIconCatalog";
import { SAMPLE_ENTRIES, SAMPLE_LABEL, type SampleEntry } from "./sampleListing";

export function SampleListing() {
  return (
    <div
      class="appearance-sample"
      data-testid="appearance-sample"
      role="group"
      aria-label={SAMPLE_LABEL}
      data-active="true"
    >
      <p class="appearance-sample__label">{SAMPLE_LABEL}</p>
      <div class="appearance-sample__frame">
        <div class="appearance-sample__head">
          <span>Name</span>
          <span />
          <span>Size</span>
          <span>Modified</span>
        </div>
        <For each={SAMPLE_ENTRIES}>
          {(entry, index) => <SampleRow entry={entry} index={index()} />}
        </For>
      </div>
      <p class="appearance-sample__caption">Preview changes here before returning to your files.</p>
    </div>
  );
}

function SampleRow(props: { entry: SampleEntry; index: number }) {
  const glyph =
    props.entry.kind === "dir"
      ? phosphorPaths.dir
      : (lookup(props.entry.ext) ?? phosphorPaths.file);
  return (
    <div
      class="row"
      classList={{
        "row--dir": props.entry.kind === "dir",
        "row--file": props.entry.kind === "file",
        "row--selected": props.entry.selected,
        "row--cursor": props.entry.cursor,
      }}
      style={{ height: "var(--row-height)" }}
      data-testid={`appearance-sample-row-${props.index}`}
    >
      <span class="row__name-cell">
        <svg class="row__icon" viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true">
          <path d={glyph} />
        </svg>
        <span class="row__name">{rowStem(props.entry)}</span>
      </span>
      <span class="row__extension">{props.entry.ext}</span>
      <span class="row__size">{props.entry.size}</span>
      <span class="row__modified">{props.entry.modified}</span>
    </div>
  );
}

function rowStem(entry: SampleEntry): string {
  if (entry.kind === "dir" || entry.ext === "") return entry.name;
  const suffix = `.${entry.ext}`;
  return entry.name.endsWith(suffix) ? entry.name.slice(0, -suffix.length) : entry.name;
}
