/**
 * Ctrl+Q quick-view — inactive-pane content (NOT a dialog), rendered
 * through the shared FilePreview surface (first-class-file-preview).
 *
 * Workspace chords stay live: this surface never registers suppress and
 * never joins the tab order — the mouse wheel scrolls it natively because
 * wheel events target the hovered element, while the keyboard keeps
 * driving the active pane. Cursor-follow reloads arrive as `revision`
 * bumps and collapse through the controller's trailing debounce, so a
 * held-arrow burst produces one clean reload per pause and a stale file's
 * window can never paint over a newer target (generation guard).
 */
import { createEffect, createSignal, on, onCleanup, onMount, Show } from "solid-js";

import { query } from "../api";
import { dispatch, execute } from "../coreCommandGateway";
import { FilePreview, previewMetaLabel } from "./FilePreview";
import {
  createFilePreviewController,
  type FilePreviewController,
} from "./filePreview";

export interface QuickViewProps {
  /** Injected controller (tests). When omitted, builds a quick-view one. */
  controller?: FilePreviewController;
  /** Bump after cursor moves / executed commands; mount always loads once. */
  revision?: number;
  onControllerReady?: (controller: FilePreviewController | null) => void;
  onBarClosed?: () => void;
}

export function QuickView(props: QuickViewProps) {
  const controller =
    props.controller ??
    createFilePreviewController({
      query,
      source: "quick-view",
      execute: (id, args) => execute(id, args as Record<string, unknown>),
      settings: {
        readWrap: async () => {
          const result = await query("Settings");
          if (!("Settings" in result)) throw new Error("expected Settings result");
          return result.Settings.viewer.wrap_quick_view;
        },
        updateWrap: async (value) => {
          await dispatch({ UpdateSettings: { wrap_quick_view: value } });
        },
      },
    });

  const [tick, setTick] = createSignal(0);
  const snap = () => {
    tick();
    return controller.snapshot();
  };

  onMount(() => {
    // The header renders path/meta from the controller too — its own
    // subscription, cleaned on unmount (FilePreview subscribes separately
    // for the body).
    onCleanup(controller.subscribe(() => setTick((n) => n + 1)));
    props.onControllerReady?.(controller);
    onCleanup(() => {
      props.onControllerReady?.(null);
      controller.dispose();
    });
    void controller.attach();
  });
  // Deferred: the mount already attached; without defer a remount carrying
  // a non-zero revision (pane swap) double-loaded (review nit 6).
  createEffect(on(() => props.revision ?? 0, (rev) => {
    if (rev === 0) return;
    controller.attachDebounced();
  }, { defer: true }));
  // Restore heals lazily (review F2): a restored session is enabled before
  // its listing lands, so the first attach finds no armed preview. While
  // the surface reports missing, retry on a slow tick — core's QuickView
  // query re-arms the session the moment the pending cursor rebind can
  // land, and the retry stops the instant content (or an error) arrives.
  createEffect(() => {
    if (!snap().missing) return;
    const timer = setTimeout(() => controller.attachDebounced(), 600);
    onCleanup(() => clearTimeout(timer));
  });

  return (
    <div class="quick-view" data-testid="quick-view" aria-label="Quick view">
      <header class="quick-view__header">
        <p class="quick-view__meta" data-testid="quick-view-meta">
          <span data-testid="quick-view-path">{snap().path ?? "—"}</span>
          <Show when={previewMetaLabel(snap()) !== ""}>
            {" · "}
            <span data-testid="quick-view-stats">{previewMetaLabel(snap())}</span>
          </Show>
        </p>
      </header>
      <div class="quick-view__body">
        <FilePreview
          controller={controller}
          testIdPrefix="quick-view"
          onBarClosed={props.onBarClosed}
        />
      </div>
    </div>
  );
}
