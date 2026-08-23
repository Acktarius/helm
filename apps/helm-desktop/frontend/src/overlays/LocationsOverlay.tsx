/**
 * Locations / drive-menu dropdown — Locations + saved connections, opened by
 * the pane's drive-menu button or `panel.drive_menu` (Alt+F1/F2). Confirm
 * dispatches `locations.open` / `connections.connect` with the target pane,
 * then closes via native `.close()`.
 *
 * Non-modal and anchored under the invoking pane's chrome: it is a menu for
 * one pane, not a workspace-blocking dialog. Esc and click-outside dismiss;
 * the single `onClose` path tells confirm from cancel via `confirmed`.
 */
import { createResource, createSignal, For, onCleanup, onMount, Show } from "solid-js";

import { PHOSPHOR_VIEWBOX } from "../icons/phosphor";
import type { ExecutedPane } from "../keys/resolver";
import {
  locationProviderKind,
  locationRowAriaLabel,
  providerGlyph,
  type LocationStripItem,
} from "../panel/paneLocations";
import { paneDriveMenuTestId } from "../panel/paneTestIds";
import { closeShellDialog } from "./dialog";
import {
  clampLocationsIndex,
  confirmCommand,
  connectLocation,
  filterLocationItems,
  groupLocationItems,
  loadLocationMenu,
  openLocation,
} from "./locations";

export interface LocationsOverlayProps {
  /** Pane the drive-menu button / chord targeted. */
  pane: ExecutedPane;
  /** The explicit Locations query succeeded, so pane chrome may reread cached capacity. */
  onLoaded: () => void;
  /** After a successful open/connect — parent closes + refetches workspace. */
  onConfirm: (commandId: "locations.open" | "connections.connect") => void;
  onCancel: () => void;
}

/** Right-aligned row state: the action, or the connected fact. */
function actionCopy(item: LocationStripItem): string {
  return item.actionCopy;
}

type MountedLocationItem = Extract<LocationStripItem, { action: "open" }>;

function MountedLocationDetails(props: { location: MountedLocationItem }) {
  return (
    <>
      <svg
        class="locations-menu__provider-icon"
        data-testid="location-provider-glyph"
        viewBox={PHOSPHOR_VIEWBOX}
        fill="currentColor"
        aria-hidden="true"
      >
        <For each={providerGlyph(locationProviderKind(props.location.kind)).paths}>
          {(path) => <path d={path} />}
        </For>
      </svg>
      <span class="locations-menu__row-main">
        <span class="locations-menu__row-title">{props.location.label}</span>
        <span class="locations-menu__row-id">{props.location.root}</span>
        <span class="locations-menu__capacity">{props.location.capacityCopy}</span>
        <Show when={props.location.usedRatio != null}>
          <span
            class="locations-menu__space-track"
            data-testid="location-space-track"
            aria-hidden="true"
          >
            <span
              class="locations-menu__space-fill"
              data-testid="location-space-fill"
              style={{ width: `${(props.location.usedRatio ?? 0) * 100}%` }}
            />
          </span>
        </Show>
      </span>
    </>
  );
}

export function LocationsOverlay(props: LocationsOverlayProps) {
  const [entries] = createResource(async () => {
    const loaded = await loadLocationMenu();
    props.onLoaded();
    return loaded;
  });
  const [needle, setNeedle] = createSignal("");
  const [selected, setSelected] = createSignal(0);
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  let dialogRef: HTMLDialogElement | undefined;
  /** Set before `.close()` so the single `onClose` path can tell confirm from cancel. */
  let confirmed: "locations.open" | "connections.connect" | null = null;

  function list(): LocationStripItem[] {
    return filterLocationItems(entries() ?? [], needle());
  }

  function highlight(): number {
    return clampLocationsIndex(selected(), list().length);
  }

  function requestClose() {
    closeShellDialog(dialogRef);
  }

  async function pick(item: LocationStripItem) {
    const command = confirmCommand(item);
    if (command == null) return;
    setBusy(true);
    setError(null);
    try {
      if (item.action === "open") await openLocation(item.locationIdForOpen, props.pane);
      else if (item.action === "connect") await connectLocation(item.nickname, props.pane);
      confirmed = command;
      requestClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
      setBusy(false);
    }
  }

  function confirmSelected() {
    const entry = list()[highlight()];
    if (!entry) return;
    void pick(entry);
  }

  function onDialogClose() {
    const command = confirmed;
    confirmed = null;
    if (command != null) props.onConfirm(command);
    else props.onCancel();
  }

  function onKeyDown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      requestClose();
      return;
    }
    if (event.key === "ArrowDown") {
      event.preventDefault();
      setSelected(clampLocationsIndex(highlight() + 1, list().length));
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      setSelected(clampLocationsIndex(highlight() - 1, list().length));
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      event.stopPropagation();
      confirmSelected();
    }
  }

  onMount(() => {
    // Non-modal: anchored to the invoking pane's chrome, not screen-centered.
    dialogRef?.show();
    const anchor = document.querySelector(`[data-testid="${paneDriveMenuTestId(props.pane)}"]`);
    const rect = anchor?.getBoundingClientRect();
    if (dialogRef && rect) {
      dialogRef.style.top = `${Math.round(rect.bottom) + 4}px`;
      dialogRef.style.left = `${Math.round(rect.left)}px`;
    } else if (dialogRef) {
      // No chrome button to anchor to (e.g. QuickView replaced the panel):
      // fall back to a plain centered position rather than the viewport corner.
      dialogRef.style.top = "15%";
      dialogRef.style.left = "50%";
      dialogRef.style.transform = "translateX(-50%)";
    }
    dialogRef?.querySelector("input")?.focus();
    const onPointerDown = (event: PointerEvent) => {
      if (dialogRef && event.target instanceof Node && !dialogRef.contains(event.target)) {
        requestClose();
      }
    };
    document.addEventListener("pointerdown", onPointerDown, true);
    onCleanup(() => document.removeEventListener("pointerdown", onPointerDown, true));
  });

  return (
    <dialog
      ref={dialogRef}
      class="locations-menu"
      data-testid="locations-overlay"
      data-pane={props.pane}
      aria-label={`${props.pane === "left" ? "Left" : "Right"} pane locations`}
      onClose={onDialogClose}
      onKeyDown={onKeyDown}
    >
      <div class="locations-menu__filter">
        <input
          type="search"
          placeholder="Filter locations…"
          aria-label="Filter locations"
          value={needle()}
          onInput={(event) => {
            setNeedle(event.currentTarget.value);
            setSelected(0);
          }}
        />
      </div>
      <div class="locations-menu__body">
        <Show when={entries.error} fallback={
          <Show when={entries()} fallback={<p class="locations-menu__empty">Loading…</p>}>
            <Show
              when={list().length > 0}
              fallback={<p class="locations-menu__empty">No locations match.</p>}
            >
              <ul class="locations-menu__list" role="listbox">
                <For each={groupLocationItems(list())}>
                  {(section) => (
                    <>
                      <li class="locations-menu__section" role="presentation">{section.title}</li>
                      <For each={section.items}>
                        {(item) => {
                          const index = () => list().indexOf(item);
                          return (
                            <li
                              class="locations-menu__row"
                              classList={{
                                "locations-menu__row--active": index() === highlight(),
                                "locations-menu__row--inert": item.action === "none",
                              }}
                              role="option"
                              aria-selected={index() === highlight()}
                              aria-label={locationRowAriaLabel(item)}
                              onClick={() => {
                                setSelected(index());
                                void pick(item);
                              }}
                            >
                              <Show
                                when={item.action === "open" ? item : null}
                                fallback={
                                  <span class="locations-menu__row-main">
                                    <span class="locations-menu__row-title">{item.label}</span>
                                  </span>
                                }
                              >
                                {(location) => <MountedLocationDetails location={location()} />}
                              </Show>
                              <Show when={item.availability !== "Available"}>
                                <span class="locations-menu__row-availability">{item.availabilityCopy}</span>
                              </Show>
                              <span class="locations-menu__row-action">{actionCopy(item)}</span>
                            </li>
                          );
                        }}
                      </For>
                    </>
                  )}
                </For>
              </ul>
            </Show>
          </Show>
        }>
          {(err) => (
            <p class="locations-menu__error" role="alert">
              {err() instanceof Error ? err().message : String(err())}
            </p>
          )}
        </Show>
        <Show when={error()}>
          {(text) => <p class="locations-menu__error" role="alert">{text()}</p>}
        </Show>
      </div>
      <Show when={busy()}>
        <p class="locations-menu__busy" role="status">Working…</p>
      </Show>
    </dialog>
  );
}
