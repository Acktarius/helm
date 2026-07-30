/**
 * Minimal expandable shell for the job panel.
 *
 * Group 5 owns the list, controls, and errors UI. This shell only exists so
 * the progress strip has something to expand into.
 */
import { Show } from "solid-js";

export interface JobPanelShellProps {
  open: boolean;
}

export function JobPanelShell(props: JobPanelShellProps) {
  return (
    <Show when={props.open}>
      <aside id="job-panel" class="job-panel" aria-label="Job queue">
        <p class="job-panel__placeholder">Job list — coming next</p>
      </aside>
    </Show>
  );
}
