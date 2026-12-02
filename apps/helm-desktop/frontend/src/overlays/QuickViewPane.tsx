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
import { displayPath } from "../nativePath";
import { createEffect, createSignal, on, onCleanup, onMount, Show } from "solid-js";

import { query } from "../api";
import { dispatch, execute } from "../coreCommandGateway";
import { FilePreview, previewMetaLabel } from "./FilePreview.tsx";
import {
  createFilePreviewController,
  type FilePreviewController,
} from "./filePreview";
import { isQuickViewPreviewFocusTarget } from "./quickview";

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

  // TC-style click-to-focus (quick-view-focus-and-rich-preview): DOM focus
  // only, routed around by `keys/keyboardRoute.ts` — core's `active_side`
  // never learns about it. `focused` drives the active-pane chrome
  // treatment below; `focusin`/`focusout` bubble, so one pair of handlers
  // on the root covers the scroller and any control that steals focus back
  // (search/goto inputs and buttons already focus themselves natively).
  const [focused, setFocused] = createSignal(false);
  let rootRef: HTMLDivElement | undefined;

  /** Click anywhere in the pane focuses the preview scroller — unless the
   *  click already natively focused something inside (a search/goto
   *  control), which must keep its own focus. */
  function focusPreviewOnClick() {
    const active = document.activeElement;
    if (active instanceof HTMLElement && rootRef?.contains(active)) return;
    rootRef?.querySelector<HTMLElement>('[data-testid="quick-view-scroller"]')?.focus();
  }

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
  // missing with no folder summary yet, retry on a slow tick. Once a folder
  // summary has landed and is settled (`complete`/`truncated`/`failed`), stop
  // polling altogether; while `counting`, refresh the folder summary quietly
  // in place so the card updates without flickering into "Loading…".
  createEffect(() => {
    if (!snap().missing) return;
    const folder = snap().folder;
    if (folder != null) {
      if (folder.state !== "counting") return;
      const timer = setInterval(() => {
        void controller.refreshFolderSummary();
      }, 300);
      onCleanup(() => clearInterval(timer));
      return;
    }
    const timer = setTimeout(() => controller.attachDebounced(), 600);
    onCleanup(() => clearTimeout(timer));
  });

  return (
    <div
      class="quick-view"
      classList={{ "quick-view--focused": focused() }}
      data-testid="quick-view"
      aria-label="Quick view"
      ref={rootRef}
      onClick={focusPreviewOnClick}
      onFocusIn={(event) => setFocused(isQuickViewPreviewFocusTarget(event.target))}
      onFocusOut={(event) =>
        setFocused(isQuickViewPreviewFocusTarget(event.relatedTarget))
      }
    >
      <header class="quick-view__header">
        <p class="quick-view__meta" data-testid="quick-view-meta">
          <span data-testid="quick-view-path">{displayPath(snap().path ?? snap().folder?.path ?? "—")}</span>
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
          focusable
          richEnabled
          onBarClosed={props.onBarClosed}
        />
      </div>
    </div>
  );
}
