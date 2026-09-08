/**
 * The app-owned toolbar (workspace-shell-redesign): back/forward/up, then
 * Locations/New folder/Quick view/Find files, then a flexible gap, then
 * Settings. Sits above the panes as the topmost app-owned chrome strip —
 * native OS decorations stay native (VISUAL-CONTRACT.md correction 7); this
 * draws only the client-area bar below them.
 *
 * DOM glue only, same split as `FunctionKeyBar.tsx`: every command id this
 * component knows about arrives as a prop typed out at the `main.tsx` call
 * site (`toolbarOverlayAccess.source.test.ts` asserts the wiring is visible
 * there, not buried in an opaque roster this component owns), and dispatch
 * is the caller's `onActivate` — main.tsx routes it through the same
 * `activateShellCommand` path the fn-bar and palette use. This component
 * owns no command truth, only which icon/label pairs with which prop.
 */
import { createSignal, For, Show } from "solid-js";

import type { CommandInfo } from "../generated/api";
import { PHOSPHOR_VIEWBOX, phosphorPaths, type PhosphorIconName } from "../icons/phosphor";
import {
  TOOLBAR_MENU_TEST_ID,
  toolbarMenuItemTestId,
  type ToolbarMenuItem,
} from "./toolbarMenu";

/**
 * Test hook for the Find files control — the replacement handle for the
 * bottom bar's retired `fnbar-find-start`, since Find left the eight-action
 * shortcut roster for the toolbar. The rest of the toolbar's test ids land
 * with the wider sweep in this change's group 3.
 */
export const TOOLBAR_FIND_TEST_ID = "toolbar-find-start";

/**
 * Test hook for New folder. Not part of group 3's wider test-id sweep — this
 * one is owed by name: the desktop-shell spec's "Toolbar action follows active
 * context" scenario needs a PRODUCT test that creating a folder with the right
 * pane focused creates it in the RIGHT pane's directory, and that test has to
 * be able to click this button on the real binary
 * (`e2e/toolbar-active-context.spec.ts`, deferral `02-2-toolbar-routing`).
 */
export const TOOLBAR_NEW_FOLDER_TEST_ID = "toolbar-file-mkdir";

export interface ToolbarProps {
  /** The live registry from `Query::Commands`; back/forward/up read their binding from it. */
  commands: readonly CommandInfo[];
  /** Ordered Settings/Help/Themes items, already projected from the live registry. */
  menuItems: readonly ToolbarMenuItem[];
  /** Dispatch a command id through the shell's one gateway + routing. */
  onActivate: (id: string) => void;
  backCommandId: string;
  forwardCommandId: string;
  upCommandId: string;
  locationsCommandId: string;
  newFolderCommandId: string;
  quickViewCommandId: string;
  findCommandId: string;
}

function Glyph(props: { name: PhosphorIconName; class?: string }) {
  return (
    <svg
      class={props.class ? `toolbar__icon ${props.class}` : "toolbar__icon"}
      viewBox={PHOSPHOR_VIEWBOX}
      fill="currentColor"
      aria-hidden="true"
    >
      <path d={phosphorPaths[props.name]} />
    </svg>
  );
}

/**
 * Icon-only back/forward/up (reference crop: no visible label, no visible key
 * cap). The binding still surfaces through `title`/`aria-label` — shell-
 * inventory.md §1.8 flags forward's `Alt+Right` default as a real binding the
 * toolbar must carry over, not silently drop; it just does not draw a cap
 * chip the way the eight-item fn-bar roster does.
 */
function NavButton(props: { icon: PhosphorIconName; label: string; keyCap: string; onClick: () => void }) {
  const accessibleName = () => (props.keyCap ? `${props.label} (${props.keyCap})` : props.label);
  return (
    <button
      type="button"
      class="toolbar__nav-button"
      aria-label={accessibleName()}
      title={accessibleName()}
      onClick={props.onClick}
    >
      <Glyph name={props.icon} />
    </button>
  );
}

/**
 * icon + label + chevron; fires its one command directly (not a real submenu).
 *
 * The `aria-label`/`title` repeat the drawn word on purpose. Narrow windows
 * hide `.toolbar__label` (base.css, "toolbar width adaptation"), and
 * `display: none` takes the span out of the accessibility tree as well as the
 * paint — so without a name of its own this button would go from "Locations"
 * to an unnamed button at 52rem. Same name either way, so nothing changes for
 * a wide window.
 */
function GroupButton(props: {
  icon: PhosphorIconName;
  label: string;
  onClick: () => void;
  /** Optional stable hook; omitted buttons get theirs in group 3's sweep. */
  testId?: string;
}) {
  return (
    <button
      type="button"
      class="toolbar__group-button"
      data-testid={props.testId}
      aria-label={props.label}
      title={props.label}
      onClick={props.onClick}
    >
      <Glyph name={props.icon} />
      <span class="toolbar__label">{props.label}</span>
      <Glyph name="caretDown" class="toolbar__caret" />
    </button>
  );
}

export function Toolbar(props: ToolbarProps) {
  const [menuOpen, setMenuOpen] = createSignal(false);
  const keyCapFor = (id: string) => props.commands.find((c) => c.id === id)?.bindings[0] ?? "";

  function activate(id: string) {
    setMenuOpen(false);
    props.onActivate(id);
  }

  return (
    <div
      class="toolbar"
      role="toolbar"
      aria-label="Toolbar"
      data-testid="toolbar"
      onKeyDown={(event) => {
        if (event.key === "Escape" && menuOpen()) {
          event.stopPropagation();
          setMenuOpen(false);
        }
      }}
    >
      <NavButton
        icon="arrowLeft"
        label="Back"
        keyCap={keyCapFor(props.backCommandId)}
        onClick={() => activate(props.backCommandId)}
      />
      <NavButton
        icon="arrowRight"
        label="Forward"
        keyCap={keyCapFor(props.forwardCommandId)}
        onClick={() => activate(props.forwardCommandId)}
      />
      <NavButton
        icon="arrowUp"
        label="Up"
        keyCap={keyCapFor(props.upCommandId)}
        onClick={() => activate(props.upCommandId)}
      />

      <span class="toolbar__divider" aria-hidden="true" />

      <GroupButton icon="dir" label="Locations" onClick={() => activate(props.locationsCommandId)} />
      <GroupButton
        icon="folderPlus"
        label="New folder"
        testId={TOOLBAR_NEW_FOLDER_TEST_ID}
        onClick={() => activate(props.newFolderCommandId)}
      />
      <GroupButton icon="eye" label="Quick view" onClick={() => activate(props.quickViewCommandId)} />
      <GroupButton
        icon="magnifyingGlass"
        label="Find files"
        testId={TOOLBAR_FIND_TEST_ID}
        onClick={() => activate(props.findCommandId)}
      />

      <span class="toolbar__spacer" aria-hidden="true" />

      <div class="toolbar__menu">
        {/* Named independently of the drawn word, like `GroupButton` — this one
            matters most, because with `ui.fn_bar_hidden` set it is the only
            route to Settings, Help and Themes. */}
        <button
          type="button"
          class="toolbar__group-button"
          data-testid={TOOLBAR_MENU_TEST_ID}
          aria-haspopup="menu"
          aria-expanded={menuOpen()}
          aria-label="Settings"
          title="Settings"
          onClick={() => setMenuOpen((open) => !open)}
        >
          <Glyph name="gear" />
          <span class="toolbar__label">Settings</span>
          <Glyph name="caretDown" class="toolbar__caret" />
        </button>
        <Show when={menuOpen()}>
          <ul class="toolbar__menu-list" role="menu" aria-label="Settings">
            <For each={props.menuItems}>
              {(item) => (
                <li role="none">
                  <button
                    type="button"
                    role="menuitem"
                    class="toolbar__menu-item"
                    data-testid={toolbarMenuItemTestId(item.id)}
                    onClick={() => activate(item.id)}
                  >
                    {item.title}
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
