import { Show } from "solid-js";
import type { IconSet } from "../generated/api";
import { PHOSPHOR_VIEWBOX, phosphorPaths, type PhosphorIconName } from "./phosphor";

type Drawing = { line: string; color: string; detail?: string };
const drawings: Partial<Record<PhosphorIconName, Drawing>> = {
  arrowLeft: { line: "M20 12H4M11 5L4 12L11 19", color: "blue" },
  arrowRight: { line: "M4 12H20M13 5L20 12L13 19", color: "blue" },
  arrowUp: { line: "M12 20V4M5 11L12 4L19 11", color: "teal" },
  file: { line: "M5 2H14L20 8V22H5Z", detail: "M13 3V9H19M9 13H16M9 17H14", color: "blue" },
  dir: { line: "M2 5Q2 4 4 4H9L12 7H20Q22 7 22 9V18Q22 20 20 20H4Q2 20 2 18Z", detail: "M3 11H13L16 9H21", color: "orange" },
  star: { line: "M12 2L15.2 8.5 22 9.5 17 14.5 18.3 21.5 12 18 5.7 21.5 7 14.5 2 9.5 8.8 8.5Z", color: "yellow" },
  eye: { line: "M1.5 12Q12 -3 22.5 12Q12 27 1.5 12Z", detail: "M15.5 12A3.5 3.5 0 1 1 8.5 12A3.5 3.5 0 1 1 15.5 12Z", color: "teal" },
  magnifyingGlass: { line: "M17 10A7 7 0 1 1 3 10A7 7 0 1 1 17 10ZM15 15L22 22", detail: "M7 10Q7 7 10 7", color: "purple" },
  wrench: { line: "M14 4Q16 2 20 3L16 7 18 9 22 5Q23 14 15 13L7 21Q3 23 2 18L11 9Q10 6 14 4Z", color: "orange" },
  gear: { line: "M10 2H14L15 5 17 6 20 5 22 9 20 11V13L22 15 20 19 17 18 15 19 14 22H10L9 19 7 18 4 19 2 15 4 13V11L2 9 4 5 7 6 9 5Z", detail: "M15 12A3 3 0 1 1 9 12A3 3 0 1 1 15 12Z", color: "muted" },
};

export function ToolbarArtwork(props: { name: PhosphorIconName; set: IconSet; class?: string }) {
  const shape = () => props.set === "system" ? undefined : drawings[props.name];
  const color = () => props.set === "prism" ? "var(--file-color-" + shape()?.color + ")" : "currentColor";
  return (
    <svg class={props.class} viewBox={shape() ? "0 0 24 24" : PHOSPHOR_VIEWBOX} data-toolbar-set={props.set}
      fill="currentColor" aria-hidden="true">
      <Show when={shape()} fallback={<path d={phosphorPaths[props.name]} />}>
        {(art) => (
          <g stroke={color()} stroke-linejoin="round" stroke-linecap="round"
            stroke-width={props.set === "solid" ? 2.5 : 1.9}>
            <path d={art().line} fill={color()} fill-opacity={props.set === "solid" ? 1 : props.set === "prism" ? .26 : 0} />
            <path d={art().detail} fill="none" stroke-width="1.8"
              stroke={props.set === "solid" ? "var(--surface-chrome)" : color()} />
          </g>
        )}
      </Show>
    </svg>
  );
}
