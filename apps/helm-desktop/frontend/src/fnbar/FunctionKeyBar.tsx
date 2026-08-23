/**
 * The bottom function-key bar (V2-b, D12).
 *
 * DOM glue only: the button model is the pure {@link fnBarButtons} projection of
 * the live command registry, and dispatch is the caller's `onActivate` — which
 * main.tsx routes through the same execute-then-shell-overlay path the command
 * palette uses, so a bar click behaves exactly like the palette or the chord.
 * The bar owns no file-panel, registry, or keymap state. Real click behaviour is
 * proven in `e2e/function-key-bar.spec.ts` (the shell has no DOM-render unit
 * harness; pure logic is covered in `fnBar.test.ts`).
 */
import { createSignal, For, Show } from "solid-js";

import type { CommandInfo } from "../generated/api";
import {
  FN_BAR_MENU_TEST_ID,
  fnBarButtons,
  fnBarMenuItems,
  fnBarMenuItemTestId,
} from "./fnBar";

export interface FunctionKeyBarProps {
  /** The live registry from `Query::Commands`; labels and caps derive from it. */
  commands: readonly CommandInfo[];
  /** Dispatch a command id through the shell's one gateway + routing. */
  onActivate: (id: string) => void;
}

export function FunctionKeyBar(props: FunctionKeyBarProps) {
  const [menuOpen, setMenuOpen] = createSignal(false);
  const buttons = () => fnBarButtons(props.commands);
  const menuItems = () => fnBarMenuItems(props.commands);

  function activate(id: string) {
    setMenuOpen(false);
    props.onActivate(id);
  }

  return (
    <div
      class="fnbar"
      role="toolbar"
      aria-label="Function keys"
      data-testid="function-key-bar"
      onKeyDown={(event) => {
        if (event.key === "Escape" && menuOpen()) {
          event.stopPropagation();
          setMenuOpen(false);
        }
      }}
    >
      <For each={buttons()}>
        {(button) => (
          <button
            type="button"
            class="fnbar__button"
            data-testid={button.testId}
            aria-label={
              button.keyCap ? `${button.title} (${button.keyCap})` : button.title
            }
            title={button.keyCap ? `${button.title} · ${button.keyCap}` : button.title}
            onClick={() => activate(button.id)}
          >
            <span class="fnbar__cap" aria-hidden="true">
              {button.keyCap}
            </span>
            <span class="fnbar__label">{button.title}</span>
          </button>
        )}
      </For>

      <span class="fnbar__spacer" aria-hidden="true" />

      <div class="fnbar__menu">
        <button
          type="button"
          class="fnbar__button fnbar__menu-trigger"
          data-testid={FN_BAR_MENU_TEST_ID}
          aria-haspopup="menu"
          aria-expanded={menuOpen()}
          onClick={() => setMenuOpen((open) => !open)}
        >
          <span class="fnbar__label">Menu</span>
        </button>
        <Show when={menuOpen()}>
          <ul class="fnbar__menu-list" role="menu" aria-label="Menu">
            <For each={menuItems()}>
              {(item) => (
                <li role="none">
                  <button
                    type="button"
                    role="menuitem"
                    class="fnbar__menu-item"
                    data-testid={fnBarMenuItemTestId(item.id)}
                    onClick={() => activate(item.id)}
                  >
                    {item.label}
                  </button>
                </li>
              )}
            </For>
          </ul>
        </Show>
      </div>
    </div>
  );
}
