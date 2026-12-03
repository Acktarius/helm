import { createSignal, Show } from "solid-js";

/** `GitSettings` query result (and, later, its SVN twin). */
export interface VcsToggle {
  installed: boolean;
  enabled: boolean;
}

export interface VcsSettingsProps {
  git?: VcsToggle;
  onGitChange?: (enabled: boolean) => Promise<void>;
}

/**
 * General → Version control. One row per provider, each its own `[vcs]` switch
 * (ADR-0162); SVN joins as a second row with `general.vcs-svn`.
 *
 * The switch exists only when the executable is installed (vcs-git-changes spec).
 * Otherwise the row explains why it is missing, so search still lands somewhere
 * useful. The row carries `data-setting-id` and forwards focus to the switch.
 */
export function VcsSettingsGroup(props: VcsSettingsProps) {
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  let gitSwitch: HTMLInputElement | undefined;

  async function setGit(input: HTMLInputElement) {
    setBusy(true);
    setError(null);
    try {
      await props.onGitChange?.(input.checked);
    } catch (err) {
      input.checked = props.git?.enabled ?? false;
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Show when={props.git}>
      {(git) => (
        <>
          <hr class="settings-overlay__divider" />
          <div class="appearance-group__head">
            <p class="appearance-group__label">Version control</p>
          </div>
          <div
            class="appearance-choice settings-row"
            data-testid="general-vcs-git-row"
            data-setting-id="general.vcs-git"
            tabIndex={-1}
            onFocus={() => gitSwitch?.focus()}
          >
            <div class="appearance-choice__copy">
              <label class="appearance-choice__label" for="general-vcs-git">Git integration</label>
              <p class="appearance-choice__help" id="general-vcs-git-help">
                <Show
                  when={git().installed}
                  fallback="Git was not found on this computer. Install Git, then restart Helm."
                >
                  Adds Git Changes to the Tools menu for local worktrees. Helm runs Git only while this is on.
                </Show>
              </p>
            </div>
            <Show
              when={git().installed}
              fallback={<span class="settings-chip" data-testid="general-vcs-git-missing">Not installed</span>}
            >
              <input
                ref={gitSwitch}
                id="general-vcs-git"
                class="settings-switch"
                type="checkbox"
                data-testid="general-vcs-git"
                aria-describedby="general-vcs-git-help"
                checked={git().enabled}
                disabled={busy()}
                onChange={(event) => void setGit(event.currentTarget)}
              />
            </Show>
          </div>
          <Show when={error()}>
            {(text) => (
              <p class="shell-overlay__error" role="alert" data-testid="general-vcs-error">
                {text()}
              </p>
            )}
          </Show>
        </>
      )}
    </Show>
  );
}
