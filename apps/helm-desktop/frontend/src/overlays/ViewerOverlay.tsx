/**
 * F3 viewer window — modal over the active viewer session.
 *
 * Renders bounded text/hex windows from `createViewerController` (never
 * whole-file). Image mode shows a data-URI preview when core provides bytes,
 * otherwise an honest too-large state with format/dimensions.
 *
 * Dismiss path matches HistoryOverlay / HotlistOverlay: Esc and Close call
 * `closeShellDialog`; parent reacts to `onClose` and runs `dismissViewer`
 * (`view.close` + focus restore). Re-F3 while open also requests close —
 * workspace chords are suppressed, so F3 is handled here.
 */
import {
  createMemo,
  createSignal,
  For,
  onMount,
  Show,
  type Accessor,
} from "solid-js";

import { query } from "../api";
import { dispatch } from "../coreCommandGateway";
import type { ViewHexRow, ViewImageInfo, ViewTextLine } from "../generated/api";
import { closeShellDialog } from "./dialog";
import {
  createViewerController,
  type ViewerController,
  type ViewerModeArg,
  type ViewerSnapshot,
} from "./viewer";

const MODE_OPTIONS: { id: ViewerModeArg; label: string }[] = [
  { id: "auto", label: "Auto" },
  { id: "text", label: "Text" },
  { id: "hex", label: "Hex" },
  { id: "image", label: "Image" },
];

export interface ViewerOverlayProps {
  /** Dialog closed (Esc / Close) — parent clears its open signal. */
  onClose: () => void;
  /** Injected controller (tests / parent). When omitted, builds via createViewerController. */
  controller?: ViewerController;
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

/** Build a data URI when preview bytes are present; otherwise null (too-large). */
export function previewDataUri(info: ViewImageInfo): string | null {
  const bytes = info.preview;
  if (bytes == null || bytes.length === 0) return null;
  const u8 = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes);
  let binary = "";
  for (let i = 0; i < u8.length; i++) {
    binary += String.fromCharCode(u8[i]!);
  }
  return `data:${imageMime(info.format)};base64,${btoa(binary)}`;
}

export function ViewerOverlay(props: ViewerOverlayProps) {
  const controller =
    props.controller ?? createViewerController({ query, dispatch });

  const [tick, setTick] = createSignal(0);
  const [gotoDraft, setGotoDraft] = createSignal("0");
  const [busy, setBusy] = createSignal(false);
  let dialogRef: HTMLDialogElement | undefined;

  const snap: Accessor<ViewerSnapshot> = createMemo(() => {
    tick();
    return controller.snapshot();
  });

  onMount(() => {
    dialogRef?.showModal();
    void run(() => controller.loadWindow(0));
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

  function requestClose() {
    closeShellDialog(dialogRef);
  }

  function onDialogClose() {
    props.onClose();
  }

  function onKeyDown(event: KeyboardEvent) {
    // Re-F3 while open: chords are suppressed, so close via the same path as Esc.
    if (event.key === "F3") {
      event.preventDefault();
      event.stopPropagation();
      requestClose();
    }
  }

  function onMode(mode: ViewerModeArg) {
    void run(() => controller.setMode(mode));
  }

  function onGotoSubmit(event: Event) {
    event.preventDefault();
    const raw = gotoDraft().trim();
    const offset = Number.parseInt(raw, 10);
    if (!Number.isFinite(offset) || offset < 0) return;
    void run(() => controller.goto(offset));
  }

  function onScrollerScroll(event: Event) {
    const el = event.currentTarget as HTMLElement;
    if (el.scrollHeight - el.scrollTop - el.clientHeight > 48) return;
    const s = snap();
    if (s.loading || busy()) return;
    if (s.mode === "image") return;
    if (s.mode === "text" && s.exhausted === true) return;
    void run(() => controller.loadNextPage());
  }

  return (
    <dialog
      ref={dialogRef}
      class="shell-overlay"
      data-testid="viewer-overlay"
      aria-label="Viewer"
      onClose={onDialogClose}
      onKeyDown={onKeyDown}
    >
      <header class="shell-overlay__header">
        <h2 class="shell-overlay__title">Viewer</h2>
        <p class="shell-overlay__hint" data-testid="viewer-meta">
          <span data-testid="viewer-path">{snap().path ?? "—"}</span>
          {" · "}
          <span data-testid="viewer-mode">{snap().mode ?? "—"}</span>
          {" · "}
          <span data-testid="viewer-encoding">{snap().encoding ?? "—"}</span>
          {" · "}
          <span data-testid="viewer-size">{formatSize(snap().fileSize)}</span>
        </p>
      </header>

      <div class="shell-overlay__body">
        <div class="shell-overlay__actions" data-testid="viewer-mode-controls">
          <For each={MODE_OPTIONS}>
            {(option) => (
              <button
                type="button"
                class="shell-overlay__btn"
                classList={{
                  "shell-overlay__btn--primary":
                    snap().mode === option.id ||
                    (option.id === "auto" && snap().mode == null),
                }}
                data-testid={`viewer-mode-${option.id}`}
                disabled={busy() || snap().loading}
                onClick={() => onMode(option.id)}
              >
                {option.label}
              </button>
            )}
          </For>
          <form
            class="shell-overlay__actions"
            data-testid="viewer-goto-form"
            onSubmit={onGotoSubmit}
          >
            <label class="shell-overlay__hint" for="viewer-goto-input">
              Goto
            </label>
            <input
              id="viewer-goto-input"
              class="shell-overlay__filter"
              type="number"
              min={0}
              step={1}
              value={gotoDraft()}
              data-testid="viewer-goto-input"
              disabled={busy() || snap().loading}
              onInput={(e) => setGotoDraft(e.currentTarget.value)}
            />
            <button
              type="submit"
              class="shell-overlay__btn"
              data-testid="viewer-goto-submit"
              disabled={busy() || snap().loading}
            >
              Go
            </button>
          </form>
        </div>

        <Show when={snap().error}>
          {(text) => (
            <p class="shell-overlay__error" data-testid="viewer-error" role="alert">
              {text()}
            </p>
          )}
        </Show>

        <Show when={snap().loading && !snap().error}>
          <p class="shell-overlay__loading">Loading…</p>
        </Show>

        <Show when={snap().textLines}>
          {(lines) => (
            <ul
              class="shell-overlay__list"
              role="list"
              data-testid="viewer-text-list"
              tabIndex={0}
              onScroll={onScrollerScroll}
            >
              <For each={lines() as ViewTextLine[]}>
                {(line) => (
                  <li
                    class="shell-overlay__row"
                    data-testid={`viewer-text-line-${line.line_index}`}
                  >
                    <span class="shell-overlay__row-main">
                      <span class="shell-overlay__row-id">{line.line_index}</span>
                      <span class="shell-overlay__row-title">{line.text}</span>
                    </span>
                  </li>
                )}
              </For>
            </ul>
          )}
        </Show>

        <Show when={snap().hexRows}>
          {(rows) => (
            <ul
              class="shell-overlay__list"
              role="list"
              data-testid="viewer-hex-list"
              tabIndex={0}
              onScroll={onScrollerScroll}
            >
              <For each={rows() as ViewHexRow[]}>
                {(row) => (
                  <li
                    class="shell-overlay__row"
                    data-testid={`viewer-hex-row-${row.offset}`}
                  >
                    <span class="shell-overlay__row-main">
                      <span class="shell-overlay__row-id">{formatOffset(row.offset)}</span>
                      <span class="shell-overlay__row-title">{row.hex}</span>
                      <span class="shell-overlay__row-section">{row.ascii}</span>
                    </span>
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
                    class="shell-overlay__hint"
                    data-testid="viewer-image-too-large"
                    role="status"
                  >
                    Image too-large for preview ({info().format}, {info().width}×
                    {info().height}).
                  </p>
                }
              >
                {(src) => (
                  <img
                    class="shell-overlay__hint"
                    data-testid="viewer-image-preview"
                    alt={`${info().format} ${info().width}×${info().height}`}
                    src={src()}
                  />
                )}
              </Show>
            );
          }}
        </Show>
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
