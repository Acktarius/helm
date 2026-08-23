/**
 * Shared file-preview surface — the one renderer behind the F3 viewer window
 * and the Ctrl+Q quick-view pane (first-class-file-preview).
 *
 * Presentation only: all fetch discipline lives in `filePreview.ts`. The
 * scroller virtualizes over `snapshot.totalRows` with the surface's own
 * row-height token (`--preview-row-height`), so the scrollbar represents the
 * whole file (the indexed prefix for still-indexing text). Repaints are
 * subscription-driven — no manual ticks.
 *
 * Wrap trade-off (design.md): with wrap ON, rows keep a minimum row height
 * but grow naturally, so deep-scroll geometry is approximate. Whole-file
 * scrollbar precision belongs to the default unwrapped mode.
 */
import { createEffect, createSignal, For, Index, onCleanup, onMount, Show } from "solid-js";

import type { ViewImageInfo } from "../generated/api";
import type { FilePreviewController, FilePreviewSnapshot } from "./filePreview";

export interface FilePreviewProps {
  controller: FilePreviewController;
  /** Test-id prefix: `${prefix}-scroller`, `${prefix}-line-<n>`, … */
  testIdPrefix: string;
  /** Modal surface joins the tab order (keyboard scrolling); pane does not. */
  focusable?: boolean;
}

function readPreviewRowHeight(el: HTMLElement): number {
  const raw = getComputedStyle(el).getPropertyValue("--preview-row-height");
  const parsed = Number.parseFloat(raw);
  return Number.isFinite(parsed) && parsed > 0 ? parsed : 20;
}

function imageMime(format: ViewImageInfo["format"]): string {
  switch (format) {
    case "png":
      return "image/png";
    case "jpeg":
      return "image/jpeg";
    case "gif":
      return "image/gif";
    case "webp":
      return "image/webp";
  }
}

function imageDataUri(info: ViewImageInfo): string | null {
  const bytes = info.preview;
  if (bytes == null || bytes.length === 0) return null;
  const u8 = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes);
  let binary = "";
  for (let i = 0; i < u8.length; i++) {
    binary += String.fromCharCode(u8[i]!);
  }
  return `data:${imageMime(info.format)};base64,${btoa(binary)}`;
}

export function FilePreview(props: FilePreviewProps) {
  const [tick, setTick] = createSignal(0);
  let scroller: HTMLDivElement | undefined;

  const snap = (): FilePreviewSnapshot => {
    tick();
    return props.controller.snapshot();
  };

  onMount(() => {
    // Subscription only — the controller is OWNED by the parent surface
    // (it created it and may outlive this component behind a <Show>), so
    // disposal is the parent's cleanup, never this renderer's.
    onCleanup(props.controller.subscribe(() => setTick((n) => n + 1)));
  });

  function currentViewport() {
    return {
      heightPx: scroller?.clientHeight ?? 0,
      scrollTopPx: scroller?.scrollTop ?? 0,
      rowHeightPx: scroller ? readPreviewRowHeight(scroller) : 20,
    };
  }

  function onScroll() {
    props.controller.ensureWindow(currentViewport());
  }

  // A landed window can shrink/grow totalRows; keep the held window covering
  // the viewport (e.g. the first attach happens before geometry exists).
  createEffect(() => {
    tick();
    if (scroller != null) props.controller.ensureWindow(currentViewport());
  });

  const rowHeight = () => (scroller ? readPreviewRowHeight(scroller) : 20);
  const held = () => snap().held;

  return (
    <div class="file-preview" data-testid={`${props.testIdPrefix}-preview`}>
      <Show when={snap().error}>
        {(text) => (
          <p
            class="file-preview__error"
            data-testid={`${props.testIdPrefix}-error`}
            role="alert"
            data-error-kind={snap().errorKind ?? undefined}
          >
            {text()}
          </p>
        )}
      </Show>

      <Show when={snap().missing && !snap().error}>
        <p class="file-preview__hint" data-testid={`${props.testIdPrefix}-empty`} role="status">
          Nothing to preview.
        </p>
      </Show>

      <Show when={snap().loading && snap().held == null && !snap().error && !snap().missing}>
        <p class="file-preview__hint" role="status">
          Loading…
        </p>
      </Show>

      <Show when={snap().imageInfo}>
        {(infoAcc) => {
          const info = () => infoAcc();
          const uri = () => imageDataUri(info());
          return (
            <Show
              when={uri()}
              fallback={
                <p
                  class="file-preview__hint"
                  data-testid={`${props.testIdPrefix}-image-too-large`}
                  role="status"
                >
                  Image too large for preview ({info().format}, {info().width}×{info().height}).
                </p>
              }
            >
              {(src) => (
                <img
                  class="file-preview__image"
                  data-testid={`${props.testIdPrefix}-image`}
                  alt={`${info().format} ${info().width}×${info().height}`}
                  src={src()}
                />
              )}
            </Show>
          );
        }}
      </Show>

      <Show when={snap().textRows != null || snap().hexRows != null}>
        <div
          class="file-preview__scroller"
          classList={{ "file-preview__scroller--wrap": snap().wrap }}
          data-testid={`${props.testIdPrefix}-scroller`}
          ref={scroller}
          onScroll={onScroll}
          tabindex={props.focusable ? 0 : undefined}
        >
          <div
            class="file-preview__spacer"
            style={{ height: `${snap().totalRows * rowHeight()}px` }}
          >
            <div
              class="file-preview__rows"
              style={{ transform: `translateY(${(held()?.offset ?? 0) * rowHeight()}px)` }}
            >
              <Show when={snap().textRows}>
                {(rows) => (
                  <Index each={rows()}>
                    {(row) => (
                      <div
                        class="file-preview__row"
                        data-testid={`${props.testIdPrefix}-line-${row().lineIndex}`}
                      >
                        <span class="file-preview__gutter" aria-hidden="true">
                          {row().lineIndex + 1}
                        </span>
                        <span class="file-preview__text">
                          <For each={row().segments}>
                            {(segment) => (
                              <span
                                classList={{
                                  "file-preview__seg--keyword": segment.kind === "keyword",
                                  "file-preview__seg--comment": segment.kind === "comment",
                                  "file-preview__seg--string": segment.kind === "string",
                                }}
                              >
                                {segment.text}
                              </span>
                            )}
                          </For>
                        </span>
                      </div>
                    )}
                  </Index>
                )}
              </Show>
              <Show when={snap().hexRows}>
                {(rows) => (
                  <Index each={rows()}>
                    {(row) => (
                      <div
                        class="file-preview__row"
                        data-testid={`${props.testIdPrefix}-hex-${row().offset}`}
                      >
                        <span class="file-preview__gutter" aria-hidden="true">
                          {row().offset.toString(16).padStart(8, "0")}
                        </span>
                        <span class="file-preview__text">{row().hex}</span>
                        <span class="file-preview__ascii">{row().ascii}</span>
                      </div>
                    )}
                  </Index>
                )}
              </Show>
            </div>
          </div>
        </div>
      </Show>
    </div>
  );
}

/** Meta-line helper both surfaces share: "text · utf8 · 1.2 MiB · 37%". */
export function previewMetaLabel(snapshot: FilePreviewSnapshot): string {
  const parts: string[] = [];
  if (snapshot.mode != null) parts.push(snapshot.mode);
  if (snapshot.encoding != null) parts.push(snapshot.encoding);
  if (snapshot.fileSize != null) parts.push(formatBytes(snapshot.fileSize));
  if (snapshot.position != null) parts.push(`${Math.round(snapshot.position * 100)}%`);
  return parts.join(" · ");
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MiB`;
}
