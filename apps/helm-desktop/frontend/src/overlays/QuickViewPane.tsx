/**
 * Ctrl+Q quick-view — inactive-pane content (NOT a dialog).
 *
 * Renders the first content window + session meta from
 * `createQuickViewController`. Workspace chords stay live: this surface
 * never registers suppress, never opens a modal. Parent (task 3.2) swaps
 * the inactive pane body for this component and bumps `revision` after
 * cursor moves / executed commands so we re-query.
 */
import {
  createEffect,
  createMemo,
  createSignal,
  For,
  onMount,
  Show,
  type Accessor,
} from "solid-js";

import { query } from "../api";
import type { ViewHexRow, ViewImageInfo, ViewTextLine } from "../generated/api";
import { previewDataUri } from "./ViewerOverlay";
import {
  createQuickViewController,
  type QuickViewController,
  type QuickViewSnapshot,
} from "./quickview";

export interface QuickViewProps {
  /** Injected controller (tests / parent). When omitted, builds via createQuickViewController. */
  controller?: QuickViewController;
  /**
   * Bump after cursor moves or commands execute so the inactive pane
   * re-queries the first window. Initial mount always loads once.
   */
  revision?: number;
}

function formatSize(bytes: number | null): string {
  if (bytes == null) return "—";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MiB`;
}

function formatOffset(offset: number): string {
  return offset.toString(16).padStart(8, "0");
}

export function QuickView(props: QuickViewProps) {
  const controller =
    props.controller ?? createQuickViewController({ query });

  const [tick, setTick] = createSignal(0);
  const [busy, setBusy] = createSignal(false);

  const snap: Accessor<QuickViewSnapshot> = createMemo(() => {
    tick();
    return controller.snapshot();
  });

  async function run(op: () => Promise<void>) {
    setBusy(true);
    try {
      await op();
    } finally {
      setTick((n) => n + 1);
      setBusy(false);
    }
  }

  onMount(() => {
    void run(() => controller.load());
  });

  createEffect(() => {
    const rev = props.revision ?? 0;
    // Skip the mount revision (0) — onMount already loaded.
    if (rev === 0) return;
    void run(() => controller.load());
  });

  return (
    <div class="quick-view" data-testid="quick-view" aria-label="Quick view">
      <header class="quick-view__header">
        <p class="quick-view__meta" data-testid="quick-view-meta">
          <span data-testid="quick-view-path">{snap().path ?? "—"}</span>
          {" · "}
          <span data-testid="quick-view-mode">{snap().mode ?? "—"}</span>
          {" · "}
          <span data-testid="quick-view-encoding">
            {snap().encoding ?? "—"}
          </span>
          {" · "}
          <span data-testid="quick-view-size">
            {formatSize(snap().fileSize)}
          </span>
        </p>
      </header>

      <div class="quick-view__body">
        <Show when={snap().error}>
          {(text) => (
            <p
              class="quick-view__error"
              data-testid="quick-view-error"
              role="alert"
              data-disabled={String(snap().disabled)}
              data-error-kind={
                typeof snap().errorKind === "string"
                  ? snap().errorKind
                  : undefined
              }
            >
              {text()}
            </p>
          )}
        </Show>

        <Show when={(snap().loading || busy()) && !snap().error}>
          <p class="quick-view__loading">Loading…</p>
        </Show>

        <Show when={snap().textLines}>
          {(lines) => (
            <ul
              class="quick-view__list"
              role="list"
              data-testid="quick-view-text-list"
            >
              <For each={lines() as ViewTextLine[]}>
                {(line) => (
                  <li
                    class="quick-view__row"
                    data-testid={`quick-view-text-line-${line.line_index}`}
                  >
                    <span class="quick-view__row-id">{line.line_index}</span>
                    <span class="quick-view__row-title">{line.text}</span>
                  </li>
                )}
              </For>
            </ul>
          )}
        </Show>

        <Show when={snap().hexRows}>
          {(rows) => (
            <ul
              class="quick-view__list"
              role="list"
              data-testid="quick-view-hex-list"
            >
              <For each={rows() as ViewHexRow[]}>
                {(row) => (
                  <li
                    class="quick-view__row"
                    data-testid={`quick-view-hex-row-${row.offset}`}
                  >
                    <span class="quick-view__row-id">
                      {formatOffset(row.offset)}
                    </span>
                    <span class="quick-view__row-title">{row.hex}</span>
                    <span class="quick-view__row-ascii">{row.ascii}</span>
                  </li>
                )}
              </For>
            </ul>
          )}
        </Show>

        <Show when={snap().imageInfo}>
          {(infoAcc) => {
            const info = () => infoAcc() as ViewImageInfo;
            const uri = () => previewDataUri(info());
            return (
              <Show
                when={uri()}
                fallback={
                  <p
                    class="quick-view__hint"
                    data-testid="quick-view-image-too-large"
                    role="status"
                  >
                    Image too-large for preview ({info().format}, {info().width}×
                    {info().height}).
                  </p>
                }
              >
                {(src) => (
                  <img
                    class="quick-view__image"
                    data-testid="quick-view-image-preview"
                    alt={`${info().format} ${info().width}×${info().height}`}
                    src={src()}
                  />
                )}
              </Show>
            );
          }}
        </Show>
      </div>
    </div>
  );
}
