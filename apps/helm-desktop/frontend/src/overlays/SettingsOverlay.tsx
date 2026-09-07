/**
 * Config UI overlay: a left section list (Appearance, Keymap, Tools,
 * General). The shell itself was group 3; group 4 (F23) filled in Appearance
 * with the theme picker (`AppearanceSection`, logic in `./appearance.ts`),
 * group 5 the Keymap editor (`KeymapSection`, logic in `./keymap.ts`), and
 * group 6 the last two: `ToolsSection` (`./tools.ts` — editor command and
 * viewer default mode) and `GeneralSection` (`./general.ts` — panel sort and
 * hidden entries, the permanent-delete confirmation, plus the shell's
 * config-load diagnostics from `./diagnostics.ts`). Every section is now
 * real; there is no placeholder body left.
 *
 * Same D8 / IntroOverlay dismiss path as the other shell overlays: Esc and
 * the Close button both call `.close()`; the parent reacts to `onClose`.
 * Unlike the picker overlays (Palette/History/Hotlist/Locations) there is no
 * confirm/cancel distinction here — nothing at the overlay level is
 * submitted, so every dismissal is the same "done looking" signal.
 *
 * Keyboard: ArrowUp/ArrowDown/Enter on the section list, the same idiom
 * `LocationsOverlay`/`HotlistOverlay`/`HistoryOverlay`/`PaletteOverlay` use —
 * except those overlays hold exactly one list per dialog, so attaching the
 * handler to the `<dialog>` is enough (nothing else in the dialog is
 * focusable). This shell holds *two* independently navigable lists at once
 * (this section nav, and the Appearance section's theme list one level
 * down), so each list owns its own `onKeyDown`, its own `tabIndex={0}`
 * (making it a real Tab stop — previously the Close button was the only
 * focusable element in the whole dialog, so a keyboard-only user could open
 * Settings and then never reach a section at all), and its own
 * `aria-activedescendant` naming the option the roving highlight is on. Tab
 * cycles list → (Appearance's list, when open) → Close, same as any other
 * native focus order; arrow keys act on whichever list has focus. This is
 * the pattern group 5's keymap editor (its own arm-and-capture list) should
 * extend rather than re-invent.
 */
import { createSignal, For, Match, onMount, Switch } from "solid-js";

import { AppearanceSection } from "./AppearanceSection";
import { closeShellDialog } from "./dialog";
import { GeneralSection } from "./GeneralSection";
import { KeymapSection } from "./KeymapSection";
import { ToolsSection } from "./ToolsSection";
import {
  clampSettingsIndex,
  defaultSettingsIndex,
  SETTINGS_SECTIONS,
  settingsSectionLabel,
  type SettingsSectionId,
} from "./settings";

export interface SettingsOverlayProps {
  /** Dialog closed (Esc or the Close button) — parent clears its open signal. */
  onDismissed: () => void;
  /** A keymap edit changed live command labels or bindings. */
  onCommandRegistryChange: () => void;
}

export function SettingsOverlay(props: SettingsOverlayProps) {
  // The section nav has no separate "highlighted vs applied" state — moving
  // the highlight *is* selecting the section, same as clicking a row already
  // did before this fix, and there is no side effect to gate behind a
  // separate confirm step (unlike the picker overlays' Enter, which opens a
  // location or runs a command). `sectionIndex` is the single source of
  // truth; `activeSection()` derives the id from it so mouse and keyboard
  // can never disagree about which section is active.
  const [sectionIndex, setSectionIndex] = createSignal(defaultSettingsIndex());
  let dialogRef: HTMLDialogElement | undefined;
  let sectionListRef: HTMLUListElement | undefined;

  onMount(() => {
    dialogRef?.showModal();
    // Explicit focus on the primary list, same as `PaletteOverlay` focusing
    // its filter input — without this, `showModal()` (no `autofocus`
    // descendant here) leaves the dialog itself focused and a keyboard user
    // would need an extra Tab before ArrowDown/ArrowUp do anything.
    sectionListRef?.focus();
  });

  function highlightIndex(): number {
    return clampSettingsIndex(sectionIndex(), SETTINGS_SECTIONS.length);
  }

  function activeSection(): SettingsSectionId {
    return SETTINGS_SECTIONS[highlightIndex()]!.id;
  }

  function selectIndex(index: number) {
    setSectionIndex(clampSettingsIndex(index, SETTINGS_SECTIONS.length));
  }

  function requestClose() {
    closeShellDialog(dialogRef);
  }

  function onDialogClose() {
    props.onDismissed();
  }

  function onNavKeyDown(event: KeyboardEvent) {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      selectIndex(highlightIndex() + 1);
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      selectIndex(highlightIndex() - 1);
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      event.stopPropagation();
      // The highlight already applied the section (see the comment on
      // `sectionIndex` above) — Enter re-affirms the current highlight
      // rather than doing nothing, matching the sibling overlays' idiom of
      // handling Enter explicitly instead of silently ignoring it.
      selectIndex(highlightIndex());
    }
  }

  return (
    <dialog
      ref={dialogRef}
      class="shell-overlay"
      data-testid="settings-overlay"
      aria-label="Settings"
      onClose={onDialogClose}
    >
      <header class="shell-overlay__header">
        <h2 class="shell-overlay__title">Settings</h2>
        <p class="shell-overlay__hint">Appearance, keymap, tools, and general behavior.</p>
      </header>
      <div class="shell-overlay__body settings-overlay__body">
        <nav class="settings-overlay__nav">
          <ul
            ref={sectionListRef}
            class="shell-overlay__list"
            // The dialog reuses `.shell-overlay__list` for the sections list
            // AND for every option list inside a section, so the class alone
            // addresses four lists at once. The visual-foundation harness
            // measures this list's rect on its own; a named hook is what keeps
            // that measurement about the sidebar instead of the whole body.
            data-testid="settings-sections-list"
            role="listbox"
            aria-label="Settings sections"
            tabIndex={0}
            aria-activedescendant={`settings-section-option-${activeSection()}`}
            onKeyDown={onNavKeyDown}
          >
            <For each={SETTINGS_SECTIONS}>
              {(section, index) => (
                <li
                  id={`settings-section-option-${section.id}`}
                  class="shell-overlay__row"
                  classList={{
                    "shell-overlay__row--active": index() === highlightIndex(),
                  }}
                  role="option"
                  aria-selected={index() === highlightIndex()}
                  data-testid={`settings-section-tab-${section.id}`}
                  onClick={() => selectIndex(index())}
                >
                  <span class="shell-overlay__row-main">
                    <span class="shell-overlay__row-title">{section.label}</span>
                  </span>
                </li>
              )}
            </For>
          </ul>
        </nav>
        <div
          class="settings-overlay__panel"
          data-testid={`settings-section-${activeSection()}`}
          // Named after the section it holds: the panel's contents swap when
          // the nav highlight moves, and a region a screen reader can name is
          // what tells the user the swap happened.
          role="group"
          aria-label={settingsSectionLabel(activeSection())}
        >
          {/* One live component per section id. `Switch`/`Match` rather than
              nested `Show`s now that all four are real: each `Match` names
              exactly one section, so adding a fifth cannot accidentally fall
              through to another section's controls. Only the active section
              is mounted, so only it queries — a section nobody opened does
              not read settings. */}
          <Switch>
            <Match when={activeSection() === "appearance"}>
              <AppearanceSection />
            </Match>
            <Match when={activeSection() === "keymap"}>
              <KeymapSection onRegistryChange={props.onCommandRegistryChange} />
            </Match>
            <Match when={activeSection() === "tools"}>
              <ToolsSection />
            </Match>
            <Match when={activeSection() === "general"}>
              <GeneralSection />
            </Match>
          </Switch>
        </div>
      </div>
      <div class="shell-overlay__actions">
        <button type="button" class="shell-overlay__btn" onClick={() => requestClose()}>
          Close
        </button>
      </div>
    </dialog>
  );
}
