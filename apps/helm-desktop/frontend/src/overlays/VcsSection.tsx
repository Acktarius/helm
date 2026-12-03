import { createSignal, For, Show } from "solid-js";
import { Glyph } from "./Glyph";

/** `GitSettings` / `SvnSettings` query result. */
export interface VcsToggle {
  installed: boolean;
  enabled: boolean;
}

export interface VcsSectionProps {
  git?: VcsToggle;
  onGitChange?: (enabled: boolean) => Promise<void>;
  /** SVN joins through this slot (vcs-svn-changes); absent = not offered. */
  svn?: VcsToggle;
  onSvnChange?: (enabled: boolean) => Promise<void>;
  /** Routes each write through the footer's save tracker. */
  trackWrite?: <A extends unknown[], R>(write: (...args: A) => Promise<R>) => (...args: A) => Promise<R>;
}

interface Provider {
  key: "git" | "svn";
  name: string;
  label: string;
  help: string;
  install: string;
  view: string;
}

/** Git first, SVN second; one card each, same anatomy. */
const PROVIDERS: readonly Provider[] = [
  {
    key: "git",
    name: "Git",
    label: "Git integration",
    help: "Adds Git Changes to the Tools menu for local worktrees. Helm runs Git only while this is on.",
    install: "Install Git, then restart Helm.",
    view: "Git Changes",
  },
  {
    key: "svn",
    name: "SVN",
    label: "SVN integration",
    help: "Adds SVN Changes to the Tools menu for local working copies. Helm contacts the server only when you ask, and never stores SVN credentials.",
    install:
      "Install the SVN command-line tools (with TortoiseSVN, rerun its installer and add the command line client tools), then restart Helm.",
    view: "SVN Changes",
  },
];

const missing = (p: Provider) => `${p.name} was not found on this computer. ${p.install}`;

/** Core's "… is unavailable" refusal gets the install fix; anything else keeps core's reason. */
export function vcsWriteError(provider: Pick<Provider, "label" | "install">, reason: string): string {
  return /unavailable/i.test(reason)
    ? `${reason.replace(/\.?$/, ".")} ${provider.install}`
    : `Couldn't save ${provider.label}. ${reason}`;
}

/**
 * Settings → Version control (ADR-0162: one `[vcs]` switch per provider).
 *
 * Each provider is a bounded card: label + help, then its switch, or a
 * "Not installed" chip when the executable was not on PATH at startup (no
 * switch then, per the vcs-git-changes spec). While on, the card names where
 * the integration's view lives. Cards carry `data-setting-id` and forward
 * focus to the switch, so search lands on the control when there is one and
 * on the install hint when there is not.
 */
export function VcsSection(props: VcsSectionProps) {
  const state = (key: Provider["key"]) => props[key];
  const offered = () => PROVIDERS.filter((p) => p.key === "git" || props.svn);
  const noneInstalled = () => offered().every((p) => state(p.key) && !state(p.key)!.installed);

  return (
    <>
      <h3 class="settings-overlay__panel-title">Version control</h3>
      <p class="settings-overlay__panel-copy">
        {noneInstalled()
          ? "No version control tools were found on this computer. Install one below, then restart Helm."
          : "Show changed files using the version control tools already on this computer. Each integration is off until you turn it on."}
      </p>
      <div class="vcs-cards">
        <For each={offered()}>
          {(provider) => (
            <ProviderCard
              provider={provider}
              toggle={state(provider.key)}
              onChange={provider.key === "git" ? props.onGitChange : props.onSvnChange}
              trackWrite={props.trackWrite}
            />
          )}
        </For>
      </div>
    </>
  );
}

function ProviderCard(props: {
  provider: Provider;
  toggle?: VcsToggle;
  onChange?: (enabled: boolean) => Promise<void>;
  trackWrite?: VcsSectionProps["trackWrite"];
}) {
  const id = `vcs-${props.provider.key}`;
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  let input: HTMLInputElement | undefined;

  async function write(target: HTMLInputElement) {
    const wanted = target.checked;
    setBusy(true);
    setError(null);
    try {
      const send = props.onChange ?? (async () => {});
      await (props.trackWrite ? props.trackWrite(send) : send)(wanted);
    } catch (err) {
      target.checked = props.toggle?.enabled ?? false;
      setError(vcsWriteError(props.provider, err instanceof Error ? err.message : String(err)));
    } finally {
      setBusy(false);
    }
  }

  return (
    <section
      class="vcs-card"
      classList={{
        "vcs-card--on": !!props.toggle?.installed && props.toggle.enabled,
        "vcs-card--missing": props.toggle?.installed === false,
      }}
      data-testid={`${id}-card`}
      data-setting-id={`vcs.${props.provider.key}`}
      aria-labelledby={`${id}-label`}
      aria-busy={busy() ? "true" : undefined}
      tabIndex={-1}
      onFocus={(event) => {
        if (event.target === event.currentTarget) input?.focus();
      }}
    >
      <div class="vcs-card__head">
        <div class="appearance-choice__copy">
          <label class="appearance-choice__label" id={`${id}-label`} for={id}>
            {props.provider.label}
          </label>
          <p class="appearance-choice__help" id={`${id}-help`}>
            <Show when={props.toggle} fallback={`Checking for ${props.provider.name}…`}>
              {(toggle) => (toggle().installed ? props.provider.help : missing(props.provider))}
            </Show>
          </p>
        </div>
        <Show when={props.toggle}>
          {(toggle) => (
            <Show
              when={toggle().installed}
              fallback={<span class="settings-chip" data-testid={`${id}-missing`}>Not installed</span>}
            >
              <input
                ref={input}
                id={id}
                class="settings-switch"
                type="checkbox"
                data-testid={id}
                aria-describedby={`${id}-help`}
                // aria-disabled, not disabled: a disabled control drops focus mid-write.
                aria-disabled={busy() ? "true" : undefined}
                checked={toggle().enabled}
                onClick={(event) => {
                  if (busy()) event.preventDefault();
                }}
                onChange={(event) => void write(event.currentTarget)}
              />
            </Show>
          )}
        </Show>
      </div>
      <Show when={props.toggle?.installed && props.toggle.enabled}>
        <p class="vcs-card__where" data-testid={`${id}-where`}>
          <Glyph name="gitBranch" class="vcs-card__where-icon" />
          <span>
            Open it from <strong>Tools › Version control › {props.provider.view}</strong>
          </span>
        </p>
      </Show>
      <Show when={error()}>
        {(text) => (
          <p class="vcs-card__error" role="alert" data-testid={`${id}-error`}>
            <Glyph name="warning" class="vcs-card__error-icon" />
            <span>{text()}</span>
          </p>
        )}
      </Show>
    </section>
  );
}
