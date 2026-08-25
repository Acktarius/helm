/**
 * F3 viewer window — modal over the active viewer session, rendered through
 * the shared FilePreview surface (first-class-file-preview).
 *
 * The dialog keeps: mode buttons (`view.set_mode` + fresh attach), wrap
 * toggle, meta line with position percentage, Esc / re-F3 / Close through
 * the single close path (`view.close` runs in the parent's dismiss).
 * Replaced: the paged list, Next-page button, and byte-offset goto — the
 * preview scroller virtualizes over the whole file, and keyboard scrolling
 * (arrows / PgUp / PgDn / Home / End) is the focused scroller's native
 * behavior (workspace chords are suppressed while a modal is open, and the
 * eager nav-key claim only runs when chords are live).
 */
import { createSignal, For, onCleanup, onMount, Show } from "solid-js";

import { query } from "../api";
import { dispatch, execute } from "../coreCommandGateway";
import { closeShellDialog } from "./dialog";
import { FilePreview, previewMetaLabel } from "./FilePreview";
import {
  createFilePreviewController,
  type FilePreviewController,
} from "./filePreview";

/** Wire args for `view.set_mode` (command catalog, not a generated enum). */
export type ViewerModeArg = "text" | "hex" | "image" | "auto";

const MODE_OPTIONS: { id: ViewerModeArg; label: string }[] = [
  { id: "auto", label: "Auto" },
  { id: "text", label: "Text" },
  { id: "hex", label: "Hex" },
  { id: "image", label: "Image" },
];

export interface ViewerOverlayProps {
  /** Dialog closed (Esc / Close) — parent clears its open signal. */
  onClose: () => void;
  /** Injected controller (tests). When omitted, builds a view-source one. */
  controller?: FilePreviewController;
}

export function ViewerOverlay(props: ViewerOverlayProps) {
  const controller =
    props.controller ??
    createFilePreviewController({
      query,
      source: "view",
      execute: (id, args) => execute(id, args as Record<string, unknown>),
      settings: {
        readWrap: async () => {
          const result = await query("Settings");
          if (!("Settings" in result)) throw new Error("expected Settings result");
          return result.Settings.viewer.wrap_f3;
        },
        updateWrap: async (value) => {
          await dispatch({ UpdateSettings: { wrap_f3: value } });
        },
      },
    });

  const [tick, setTick] = createSignal(0);
  const [busy, setBusy] = createSignal(false);
  // The REQUESTED mode drives button highlighting: snapshot.mode is the
  // RESOLVED mode and is never "auto", so comparing it against the Auto
  // button left Auto permanently unlit (review nit 7).
  const [requestedMode, setRequestedMode] = createSignal<ViewerModeArg>("auto");
  let dialogRef: HTMLDialogElement | undefined;

  const snap = () => {
    tick();
    return controller.snapshot();
  };

  onMount(() => {
    onCleanup(controller.subscribe(() => setTick((n) => n + 1)));
    onCleanup(() => controller.dispose());
    dialogRef?.showModal();
    void controller.attach().then(() => {
      // Keyboard scrolling needs the scroller focused from the start.
      queueMicrotask(() => {
        dialogRef
          ?.querySelector<HTMLElement>('[data-testid="viewer-scroller"]')
          ?.focus();
      });
    });
  });

  function requestClose() {
    closeShellDialog(dialogRef);
  }

  function onKeyDown(event: KeyboardEvent) {
    if (event.ctrlKey && !event.altKey && !event.metaKey) {
      if (event.key.toLowerCase() === "f") {
        event.preventDefault();
        event.stopPropagation();
        controller.openSearch();
        return;
      }
      if (!event.shiftKey && event.key.toLowerCase() === "g") {
        event.preventDefault();
        event.stopPropagation();
        controller.openGoto();
        return;
      }
    }
    // Re-F3 while open: chords are suppressed, so close via the same path as Esc.
    if (event.key === "F3") {
      event.preventDefault();
      event.stopPropagation();
      requestClose();
    }
  }

  async function onMode(mode: ViewerModeArg) {
    setBusy(true);
    setRequestedMode(mode);
    try {
      await dispatch({ Execute: { id: "view.set_mode", args: { mode } } });
      await controller.attach();
      // After attach — attach() itself resets modeExplicit to false, so
      // recording the explicit request has to land once the reload settles.
      // "auto" is a request to re-resolve, not an override: explicit hex
      // still wins the document card per desktop-viewer spec, but explicit
      // auto is indistinguishable from a fresh open.
      controller.setModeExplicit(mode !== "auto");
    } catch (err) {
      console.error("view.set_mode failed", err);
    } finally {
      setBusy(false);
    }
  }

  return (
    <dialog
      ref={dialogRef}
      class="shell-overlay viewer-overlay"
      data-testid="viewer-overlay"
      aria-label="File viewer"
      onClose={() => props.onClose()}
      onKeyDown={onKeyDown}
    >
      <div class="shell-overlay__body viewer-overlay__body">
        <p class="shell-overlay__hint" data-testid="viewer-meta">
          <span data-testid="viewer-path">{snap().path ?? "—"}</span>
          {" · "}
          <span data-testid="viewer-mode">{snap().mode ?? "—"}</span>
          {" · "}
          <span data-testid="viewer-stats">{previewMetaLabel(snap())}</span>
        </p>

        <div class="shell-overlay__actions" data-testid="viewer-mode-controls">
          <For each={MODE_OPTIONS}>
            {(option) => (
              <button
                type="button"
                class="shell-overlay__btn"
                classList={{
                  "shell-overlay__btn--primary": requestedMode() === option.id,
                }}
                data-testid={`viewer-mode-${option.id}`}
                disabled={busy()}
                onClick={() => void onMode(option.id)}
              >
                {option.label}
              </button>
            )}
          </For>
          <Show when={snap().mode === "text"}>
            <button
              type="button"
              class="shell-overlay__btn"
              data-testid="viewer-wrap-toggle"
              aria-pressed={snap().wrap}
              onClick={() => void controller.setWrapPersisted(!snap().wrap)}
            >
              Wrap
            </button>
          </Show>
        </div>

        <FilePreview
          controller={controller}
          testIdPrefix="viewer"
          focusable
          onBarClosed={() =>
            dialogRef
              ?.querySelector<HTMLElement>('[data-testid="viewer-scroller"]')
              ?.focus()
          }
        />
      </div>

      <div class="shell-overlay__actions">
        <button
          type="button"
          class="shell-overlay__btn"
          data-testid="viewer-close"
          onClick={() => requestClose()}
        >
          Close
        </button>
      </div>
    </dialog>
  );
}
