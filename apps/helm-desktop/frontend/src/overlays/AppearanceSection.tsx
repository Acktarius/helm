/**
 * Appearance section (group 4 / F23) — the theme picker.
 *
 * All decision logic (the option list, reading the stored theme, and the
 * keyboard/click state machine driving a pick) lives in `./appearance.ts`
 * (`ThemeListController`), fully unit tested there. This component is only
 * the DOM glue vitest's node environment cannot exercise (see
 * `../theme.ts`'s note on why `applyTheme` itself is not unit tested) — the
 * same split every other overlay in this directory already uses:
 * `hotlist.ts`/`HotlistOverlay.tsx`, `locations.ts`/`LocationsOverlay.tsx`,
 * and so on.
 *
 * Same `role="listbox"`/`role="option"` list idiom as the section nav one
 * level up and every picker overlay (Palette/History/Hotlist/Locations) —
 * and the same `.shell-overlay__list`/`.shell-overlay__row` classes, so this
 * introduces zero new CSS, let alone a new colour (task 4.1;
 * `src/styles/no-color-literals.test.ts` is the durable guard for that).
 *
 * Keyboard: ArrowUp/ArrowDown/Enter on this list, `tabIndex={0}` +
 * `aria-activedescendant` for the same reason `SettingsOverlay.tsx`'s
 * section nav needs them — see that file's header comment for why each list
 * in this shell owns its own handler rather than one shared dialog-level
 * listener. There is no separate highlight-then-confirm state here either:
 * arrow keys call `ThemeListController.move()` immediately, exactly
 * mirroring what a click on a row already did — a keyboard user gets the
 * identical effect a mouse user always had, not a second, different
 * affordance.
 *
 * The highlighted row (`--active` class, `aria-activedescendant`) tracks
 * `highlightIndex` — a local signal `ThemeListController` updates
 * synchronously — rather than the persisted `theme` signal, which only
 * updates once `selectTheme`'s dispatch → re-query round trip resolves.
 * Binding the roving highlight to the async signal instead of a local one is
 * exactly the bug `ThemeListController`'s header comment describes: rapid
 * key presses fired before that round trip settles all read the same stale
 * "current" index, so intermediate presses were silently overwritten rather
 * than accumulating. `theme` itself is kept only to gate the initial
 * loading state and to know what to fall back the highlight to before the
 * first pick.
 */
import { createSignal, For, onMount, Show } from "solid-js";

import type { DensityChoice, IconSizeChoice, ThemeChoice } from "../generated/api";
import {
  DENSITY_OPTIONS,
  DensityListController,
  ICON_SIZE_OPTIONS,
  IconSizeListController,
  loadDensity,
  loadIconSize,
  loadTheme,
  THEME_OPTIONS,
  ThemeListController,
} from "./appearance";

export function AppearanceSection() {
  const [theme, setTheme] = createSignal<ThemeChoice | null>(null);
  const [highlightIndex, setHighlightIndex] = createSignal(0);
  const [error, setError] = createSignal<string | null>(null);
  const [density, setDensity] = createSignal<DensityChoice | null>(null);
  const [densityHighlightIndex, setDensityHighlightIndex] = createSignal(0);
  const [densityError, setDensityError] = createSignal<string | null>(null);
  const [iconSize, setIconSize] = createSignal<IconSizeChoice | null>(null);
  const [iconSizeHighlightIndex, setIconSizeHighlightIndex] = createSignal(0);
  const [iconSizeError, setIconSizeError] = createSignal<string | null>(null);

  const controller = new ThemeListController({
    onHighlightChange: setHighlightIndex,
    onThemeApplied: setTheme,
    onError: setError,
  });

  const densityController = new DensityListController({
    onHighlightChange: setDensityHighlightIndex,
    onDensityApplied: setDensity,
    onError: setDensityError,
  });

  // A third control, not a mode of the second: `ui.icon_size` is independent
  // of `ui.density`, so it gets its own controller, its own stored value and
  // its own error line.
  const iconSizeController = new IconSizeListController({
    onHighlightChange: setIconSizeHighlightIndex,
    onIconSizeApplied: setIconSize,
    onError: setIconSizeError,
  });

  onMount(() => {
    // A fresh query on mount, not a signal seeded with a default — the
    // picker must show whatever `Query::Settings` actually holds (F23 /
    // task 4.2), including a theme changed by another surface (the CLI, a
    // hand-edited settings.toml, a previous session) since this window last
    // opened this overlay.
    loadTheme()
      .then((current) => {
        setTheme(current);
        controller.initialize(current);
      })
      .catch((err: unknown) => {
        setError(err instanceof Error ? err.message : String(err));
      });
    // Same mount-time rule for the density picker (ADR-0072).
    loadDensity()
      .then((current) => {
        setDensity(current);
        densityController.initialize(current);
      })
      .catch((err: unknown) => {
        setDensityError(err instanceof Error ? err.message : String(err));
      });
    // …and for the icon-size picker.
    loadIconSize()
      .then((current) => {
        setIconSize(current);
        iconSizeController.initialize(current);
      })
      .catch((err: unknown) => {
        setIconSizeError(err instanceof Error ? err.message : String(err));
      });
  });

  function listKeyDownFor(
    target: ThemeListController | DensityListController | IconSizeListController,
  ) {
    return (event: KeyboardEvent) => {
      if (event.key === "ArrowDown") {
        event.preventDefault();
        target.move(1);
        return;
      }
      if (event.key === "ArrowUp") {
        event.preventDefault();
        target.move(-1);
        return;
      }
      if (event.key === "Enter") {
        event.preventDefault();
        event.stopPropagation();
        void target.confirmHighlighted();
      }
    };
  }

  const onListKeyDown = listKeyDownFor(controller);
  const onDensityListKeyDown = listKeyDownFor(densityController);
  const onIconSizeListKeyDown = listKeyDownFor(iconSizeController);

  return (
    <>
      <h3 class="settings-overlay__panel-title">Appearance</h3>
      <Show when={theme()} fallback={<p class="shell-overlay__loading">Loading…</p>}>
        <ul
          class="shell-overlay__list"
          role="listbox"
          aria-label="Theme"
          data-testid="appearance-theme-list"
          tabIndex={0}
          aria-activedescendant={`appearance-theme-option-${THEME_OPTIONS[highlightIndex()]?.id}`}
          onKeyDown={onListKeyDown}
        >
          <For each={THEME_OPTIONS}>
            {(option, index) => (
              <li
                id={`appearance-theme-option-${option.id}`}
                class="shell-overlay__row"
                classList={{ "shell-overlay__row--active": index() === highlightIndex() }}
                role="option"
                aria-selected={index() === highlightIndex()}
                data-testid={`appearance-theme-${option.id}`}
                onClick={() => controller.select(index())}
              >
                <span class="shell-overlay__row-main">
                  <span class="shell-overlay__row-title">{option.label}</span>
                </span>
              </li>
            )}
          </For>
        </ul>
      </Show>
      <Show when={error()}>{(text) => <p class="shell-overlay__error">{text()}</p>}</Show>
      <h3 class="settings-overlay__panel-title">Density</h3>
      <Show when={density()} fallback={<p class="shell-overlay__loading">Loading…</p>}>
        <ul
          class="shell-overlay__list"
          role="listbox"
          aria-label="Density"
          data-testid="appearance-density-list"
          tabIndex={0}
          aria-activedescendant={`appearance-density-option-${DENSITY_OPTIONS[densityHighlightIndex()]?.id}`}
          onKeyDown={onDensityListKeyDown}
        >
          <For each={DENSITY_OPTIONS}>
            {(option, index) => (
              <li
                id={`appearance-density-option-${option.id}`}
                class="shell-overlay__row"
                classList={{ "shell-overlay__row--active": index() === densityHighlightIndex() }}
                role="option"
                aria-selected={index() === densityHighlightIndex()}
                data-testid={`appearance-density-${option.id}`}
                onClick={() => densityController.select(index())}
              >
                <span class="shell-overlay__row-main">
                  <span class="shell-overlay__row-title">{option.label}</span>
                </span>
              </li>
            )}
          </For>
        </ul>
      </Show>
      <Show when={densityError()}>{(text) => <p class="shell-overlay__error">{text()}</p>}</Show>
      <h3 class="settings-overlay__panel-title">Icon size</h3>
      <Show when={iconSize()} fallback={<p class="shell-overlay__loading">Loading…</p>}>
        <ul
          class="shell-overlay__list"
          role="listbox"
          aria-label="Icon size"
          data-testid="appearance-icon-size-list"
          tabIndex={0}
          aria-activedescendant={`appearance-icon-size-option-${ICON_SIZE_OPTIONS[iconSizeHighlightIndex()]?.id}`}
          onKeyDown={onIconSizeListKeyDown}
        >
          <For each={ICON_SIZE_OPTIONS}>
            {(option, index) => (
              <li
                id={`appearance-icon-size-option-${option.id}`}
                class="shell-overlay__row"
                classList={{ "shell-overlay__row--active": index() === iconSizeHighlightIndex() }}
                role="option"
                aria-selected={index() === iconSizeHighlightIndex()}
                data-testid={`appearance-icon-size-${option.id}`}
                onClick={() => iconSizeController.select(index())}
              >
                <span class="shell-overlay__row-main">
                  <span class="shell-overlay__row-title">{option.label}</span>
                </span>
              </li>
            )}
          </For>
        </ul>
      </Show>
      <Show when={iconSizeError()}>{(text) => <p class="shell-overlay__error">{text()}</p>}</Show>
    </>
  );
}
