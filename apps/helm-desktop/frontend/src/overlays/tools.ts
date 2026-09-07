/**
 * Pure logic for the Tools section of the Config UI (task 6.1): the external
 * editor command and the viewer's default mode.
 *
 * Both go through `./setting-controls.ts` — the dispatch → re-query write
 * path and the two control state machines every settings control in this
 * shell shares. See that file's header for the rule they exist to enforce:
 * the value shown is always the value the store actually holds.
 *
 * # Why these two live together
 *
 * `tools.editor` and `viewer.default_mode` are the two settings about *what
 * opens a file* — the external editor Helm hands a file to, and the mode the
 * built-in viewer starts in. `[panel]` and `[safety]` are about how the
 * browser itself behaves and are the General section's (`./general.ts`).
 */
import type { SettingsSnapshot, ViewerDefaultMode } from "../generated/api";
import {
  SettingChoiceController,
  SettingTextController,
  SettingToggleController,
  loadSettingsSnapshot,
  updateSettings,
  type SettingChoiceCallbacks,
  type SettingChoiceOption,
  type SettingTextCallbacks,
  type SettingToggleCallbacks,
} from "./setting-controls";

/**
 * Display label per viewer mode.
 *
 * Typed `Record<ViewerDefaultMode, …>` so the compiler — not a reviewer —
 * catches a mode added to the wire enum without a label here, the same
 * derive-don't-retype rule `THEME_OPTIONS` follows against `EXPLICIT_THEMES`.
 * `ViewerDefaultMode` is already the settings file's own lowercase spelling
 * (`auto | text | hex`) in both directions, so no wire translation is needed
 * — unlike `panel.sort_key`, see `./general.ts`.
 */
const VIEWER_MODE_LABELS: Record<ViewerDefaultMode, string> = {
  auto: "Auto",
  text: "Text",
  hex: "Hex",
};

/** The viewer-mode picker's rows, derived from the label record above. */
export const VIEWER_MODE_OPTIONS: readonly SettingChoiceOption<ViewerDefaultMode>[] = (
  Object.keys(VIEWER_MODE_LABELS) as ViewerDefaultMode[]
).map((id) => ({ id, label: VIEWER_MODE_LABELS[id] }));

/** The Tools section's two settings, as the store holds them. */
export interface ToolsSettings {
  editor: string;
  viewerMode: ViewerDefaultMode;
  wrapF3: boolean;
  wrapQuickView: boolean;
}

/** Project the Tools fields out of a settings snapshot. */
export function toolsSettingsFrom(snapshot: SettingsSnapshot): ToolsSettings {
  return {
    editor: snapshot.tools.editor,
    viewerMode: snapshot.viewer.default_mode,
    wrapF3: snapshot.viewer.wrap_f3,
    wrapQuickView: snapshot.viewer.wrap_quick_view,
  };
}

/** Read both Tools settings fresh from core — what `ToolsSection` mounts on,
 *  so a value changed by the CLI or a hand-edited `settings.toml` shows up. */
export async function loadToolsSettings(): Promise<ToolsSettings> {
  return toolsSettingsFrom(await loadSettingsSnapshot());
}

/**
 * The editor field's status line (task 02-7): pure so the "is this saved"
 * copy is unit tested once rather than assembled inline in the `.tsx`. The
 * draft/stored comparison is the same truth `ToolsSection.tsx`'s Save button
 * `disabled` check uses — a value the store has not confirmed is never
 * described as saved.
 */
export function editorStatus(draft: string, stored: string): string {
  if (draft !== stored) {
    return "Unsaved — press Enter or Save editor to keep it.";
  }
  return stored === ""
    ? "Saved: automatic (VISUAL, EDITOR, then the platform default)"
    : `Saved: ${stored}`;
}

/** Persist `tools.editor` and answer what the store holds afterwards. The
 *  empty string is a real value (VISUAL, EDITOR, then platform default), not
 *  a no-op. */
export async function writeEditor(editor: string): Promise<string> {
  const snapshot = await updateSettings({ editor });
  return snapshot.tools.editor;
}

/** Persist `viewer.default_mode` and answer what the store holds afterwards. */
export async function writeViewerMode(mode: ViewerDefaultMode): Promise<ViewerDefaultMode> {
  const snapshot = await updateSettings({ default_mode: mode });
  return snapshot.viewer.default_mode;
}

/** Persist F3 line wrapping and answer what the store holds afterwards. */
export async function writeF3Wrap(value: boolean): Promise<boolean> {
  const snapshot = await updateSettings({ wrap_f3: value });
  return snapshot.viewer.wrap_f3;
}

/** Persist quick-view line wrapping and answer what the store holds afterwards. */
export async function writeQuickViewWrap(value: boolean): Promise<boolean> {
  const snapshot = await updateSettings({ wrap_quick_view: value });
  return snapshot.viewer.wrap_quick_view;
}

/** The editor field's controller — `ToolsSection.tsx`'s runtime caller. */
export function createEditorController(callbacks: SettingTextCallbacks): SettingTextController {
  return new SettingTextController(writeEditor, callbacks);
}

/** The viewer-mode list's controller — `ToolsSection.tsx`'s runtime caller. */
export function createViewerModeController(
  callbacks: SettingChoiceCallbacks<ViewerDefaultMode>,
): SettingChoiceController<ViewerDefaultMode> {
  return new SettingChoiceController(VIEWER_MODE_OPTIONS, writeViewerMode, callbacks);
}

/** The F3 Wrap checkbox's shared ordered-write controller. */
export function createF3WrapController(callbacks: SettingToggleCallbacks): SettingToggleController {
  return new SettingToggleController(writeF3Wrap, callbacks);
}

/** The Quick View Wrap checkbox's shared ordered-write controller. */
export function createQuickViewWrapController(
  callbacks: SettingToggleCallbacks,
): SettingToggleController {
  return new SettingToggleController(writeQuickViewWrap, callbacks);
}
