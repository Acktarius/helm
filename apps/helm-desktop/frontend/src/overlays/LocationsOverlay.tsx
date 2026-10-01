/**
 * Locations — the compact known-place switcher, opened by the pane's
 * drive-menu button or `panel.drive_menu` (Alt+F1 → left, Alt+F2 → right).
 *
 * This is a menu for one pane, not a workspace-blocking dialog: it is
 * non-modal and anchored under the invoking pane's chrome, Esc and
 * click-outside dismiss, and the single `onClose` path tells confirm from
 * cancel via `confirmed`.
 *
 * It answers "which place I already know, and in which pane?" — This device,
 * Saved and, only when needed, Other connected, deduplicated by endpoint, with
 * one short state per row and a pinned Browse network / Connect to server /
 * Manage saved footer. Exploration is the pane's Network route
 * (`panel/CataloguePanel.tsx`), so opening this menu starts no discovery, no
 * share browse and no capacity read.
 */
import { createEffect, createSignal, For, onCleanup, onMount, Show } from "solid-js";

import type { CatalogueMount } from "../generated/api";
import { PHOSPHOR_VIEWBOX, phosphorPaths } from "../icons/phosphor";
import type { ExecutedPane } from "../keys/resolver";
import { providerGlyph } from "../panel/paneLocations";
import { paneDriveMenuTestId } from "../panel/paneTestIds";
import { coreCommands } from "../coreCommandGateway";
import { closeShellDialog } from "./dialog";
import {
  clampLocationsIndex,
  handleManualNetworkLocationKey,
  manualNetworkLocationActivation,
  routeLocationActivation,
  type LocationActivation,
} from "./locations";
import {
  browseNetworkInPane,
  composeSwitcherGroups,
  loadSwitcherSnapshot,
  openSwitcherRow,
  switcherBoundsCopy,
  switcherRowAriaLabel,
  type SwitcherBounds,
  type SwitcherRow,
  type SwitcherSnapshot,
} from "./locationsSwitcher";
import type { NetworkLocationDraft } from "./addNetworkLocation";

export interface LocationsOverlayProps {
  /** Pane the drive-menu button / chord targeted. Alt+F1 left, Alt+F2 right. */
  pane: ExecutedPane;
  /** Changes whenever core publishes a new `LocationsChanged` generation. */
  locationsRevision: number;
  /** After a successful open/connect — parent closes + refetches workspace. */
  onConfirm: (commandId: "locations.open" | "connections.connect" | "locations.browse_network") => void;
  /** Manual setup opens the existing typed network-location form. */
  onNetworkLocation: (draft: NetworkLocationDraft) => void;
  /** Manage saved opens the existing saved-locations editor. */
  onManageSaved: () => void;
  onFavorites?: () => void;
  /** More than one mount is an explicit question, never a guess. */
  onChooseMount: (row: SwitcherRow, candidates: CatalogueMount[]) => void;
  onCancel: () => void;
}

const EMPTY_BOUNDS: SwitcherBounds = { truncated: false, retainedTotal: 0, matchedTotal: 0 };

export function LocationsOverlay(props: LocationsOverlayProps) {
  const [snapshot, setSnapshot] = createSignal<SwitcherSnapshot | null>(null);
  const [needle, setNeedle] = createSignal("");
  const [selected, setSelected] = createSignal(0);
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  const [loadError, setLoadError] = createSignal<string | null>(null);
  let dialogRef: HTMLDialogElement | undefined;
  /** Set before `.close()` so the single `onClose` path can tell confirm from cancel. */
  let confirmed: LocationActivation = null;
  let favoritesRequested = false;
  let alive = true;
  let read = 0;

  function sections() {
    const current = snapshot();
    if (current == null) return [];
    return composeSwitcherGroups({
      locations: current.locations,
      catalogue: current.catalogue,
      filter: needle(),
    });
  }

  function rows(): SwitcherRow[] {
    return sections().flatMap((section) => section.rows);
  }

  function bounds(): SwitcherBounds {
    const current = snapshot();
    if (current == null) return EMPTY_BOUNDS;
    return { ...current.bounds, matchedTotal: rows().length };
  }

  function highlight(): number {
    return clampLocationsIndex(selected(), rows().length);
  }

  function requestClose() {
    closeShellDialog(dialogRef);
  }

  /** Queries only — the switcher costs nothing to open. */
  async function reload(): Promise<void> {
    const current = ++read;
    try {
      const loaded = await loadSwitcherSnapshot({ commandGateway: coreCommands });
      if (alive && current === read) {
        setSnapshot(loaded);
        setLoadError(null);
      }
    } catch (err) {
      if (alive && current === read) setLoadError(err instanceof Error ? err.message : String(err));
    }
  }

  async function pick(row: SwitcherRow) {
    if (busy() || row.action.kind === "none") return;
    setBusy(true);
    setError(null);
    try {
      const outcome = await openSwitcherRow(row, props.pane, coreCommands);
      if (!alive) return;
      if (outcome.kind === "choose-mount") {
        confirmed = null;
        props.onChooseMount(row, outcome.candidates);
        requestClose();
        return;
      }
      if (outcome.kind === "none") {
        setBusy(false);
        return;
      }
      if (!dialogRef?.open) return;
      confirmed = {
        kind: "command",
        commandId: outcome.kind === "opened" ? "locations.open" : "connections.connect",
      };
      requestClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
      setBusy(false);
    }
  }

  function browseNetwork() {
    if (busy()) return;
    setBusy(true);
    setError(null);
    void browseNetworkInPane(props.pane, coreCommands)
      .then(() => {
        if (!alive || !dialogRef?.open) return;
        confirmed = { kind: "command", commandId: "locations.browse_network" };
        requestClose();
      })
      .catch((err: unknown) => {
        setError(err instanceof Error ? err.message : String(err));
        setBusy(false);
      });
  }

  function addNetworkLocation() {
    if (busy()) return;
    confirmed = manualNetworkLocationActivation();
    requestClose();
  }

  function manageSaved() {
    if (busy()) return;
    confirmed = null;
    props.onManageSaved();
    requestClose();
  }

  function onDialogClose() {
    if (favoritesRequested) { props.onFavorites?.(); return; }
    const outcome = confirmed;
    confirmed = null;
    routeLocationActivation(outcome, {
      onCancel: props.onCancel,
      onCommand: (commandId) =>
        props.onConfirm(commandId as "locations.open" | "connections.connect" | "locations.browse_network"),
      onNetworkLocation: props.onNetworkLocation,
    });
  }

  function onKeyDown(event: KeyboardEvent) {
    event.stopPropagation();
    if (event.defaultPrevented) return;
    if (event.key === "Escape") { event.preventDefault(); requestClose(); return; }
    const targets = Array.from(dialogRef?.querySelectorAll<HTMLElement>("[data-location-focus]:not(:disabled):not([aria-disabled=true])") ?? [])
      .filter((element) => element.getClientRects().length > 0);
    const index = targets.indexOf(document.activeElement as HTMLElement);
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      targets[clampLocationsIndex(index + (event.key === "ArrowDown" ? 1 : -1), targets.length)]?.focus();
    } else if ((event.key === "Enter" || (event.key === " " && index >= 0)) && !(event.target instanceof HTMLButtonElement)) {
      event.preventDefault();
      if (index >= 0) targets[index]?.click();
      else targets.find((target) => target.classList.contains("locations-menu__row"))?.click();
    }
  }

  createEffect(() => {
    void props.locationsRevision;
    void reload();
  });

  onMount(() => {
    // Non-modal: anchored to the invoking pane's chrome, not screen-centered.
    dialogRef?.show();
    const anchor = document.querySelector(`[data-testid="${paneDriveMenuTestId(props.pane)}"]`);
    const rect = anchor?.getBoundingClientRect();
    if (dialogRef && rect) {
      dialogRef.style.top = `${Math.round(rect.bottom) + 4}px`;
      dialogRef.style.left = `${Math.max(8, Math.min(Math.round(rect.left), window.innerWidth - dialogRef.offsetWidth - 8))}px`;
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
    onCleanup(() => {
      alive = false;
      read += 1;
      document.removeEventListener("pointerdown", onPointerDown, true);
    });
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
          placeholder="Go to a location…"
          aria-label="Filter locations"
          value={needle()}
          onInput={(event) => {
            setNeedle(event.currentTarget.value);
            setSelected(0);
          }}
        />
      </div>
      <div class="locations-menu__body">
        <Show when={error()}>
          {(text) => <p class="locations-menu__error" role="alert">{text()}</p>}
        </Show>
        <Show when={loadError()}>
          {(text) => <p class="locations-menu__error" role="alert">{text()}</p>}
        </Show>
        <Show when={snapshot()} fallback={
          <Show when={loadError() == null}>
            <p class="locations-menu__empty">Loading locations…</p>
          </Show>
        }>
          <ul class="locations-menu__list" aria-label="Known locations">
            <For each={sections()}>
              {(section) => (
                <>
                  <li class="locations-menu__section" role="presentation">{section.title}</li>
                  <For each={section.rows}>
                    {(row) => {
                      const index = () => rows().indexOf(row);
                      return (
                        <li
                          class="locations-menu__row"
                          classList={{
                            "locations-menu__row--active": index() === highlight(),
                            "locations-menu__row--inert": row.action.kind === "none",
                          }}
                          role="button"
                          tabIndex={row.action.kind === "none" ? -1 : 0}
                          aria-disabled={row.action.kind === "none"}
                          data-location-focus
                          data-row-key={row.key}
                          onFocus={() => setSelected(index())}
                          aria-label={switcherRowAriaLabel(row)}
                          onClick={() => {
                            setSelected(index());
                            void pick(row);
                          }}
                        >
                          <svg
                            class="locations-menu__provider-icon"
                            data-testid="location-provider-glyph"
                            viewBox={PHOSPHOR_VIEWBOX}
                            fill="currentColor"
                            aria-hidden="true"
                          >
                            <For each={providerGlyph(row.glyph).paths}>
                              {(path) => <path d={path} />}
                            </For>
                          </svg>
                          <span class="locations-menu__row-main">
                            <span class="locations-menu__row-title">{row.label}</span>
                            <span class="locations-menu__row-id">{row.detail}</span>
                            {/* Cached capacity only, and only when the platform
                                actually measured it — never an invented 0 B. */}
                            <Show when={row.capacityCopy}>
                              {(copy) => <span class="locations-menu__capacity">{copy()}</span>}
                            </Show>
                            <Show when={row.usedRatio != null}>
                              <span
                                class="locations-menu__space-track"
                                data-testid="location-space-track"
                                aria-hidden="true"
                              >
                                <span
                                  class="locations-menu__space-fill"
                                  data-testid="location-space-fill"
                                  style={{ width: `${(row.usedRatio ?? 0) * 100}%` }}
                                />
                              </span>
                            </Show>
                          </span>
                          <span class="locations-menu__row-availability">{row.state}</span>
                          <span class="locations-menu__row-action">{row.actionCopy}</span>
                        </li>
                      );
                    }}
                  </For>
                </>
              )}
            </For>
            <li
              class="locations-menu__row locations-menu__row--action"
              role="button"
              tabIndex={0}
              data-location-focus
              data-testid="switcher-browse-network"
              aria-label="Browse network"
              onKeyDown={(event) => handleManualNetworkLocationKey(event, browseNetwork)}
              onClick={browseNetwork}
            >
              <svg class="locations-menu__provider-icon" viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true">
                <path d={phosphorPaths.provNetwork} />
              </svg>
              <span class="locations-menu__row-main">
                <span class="locations-menu__row-title">Browse network</span>
              </span>
              <svg class="locations-menu__chevron" viewBox={PHOSPHOR_VIEWBOX} fill="currentColor" aria-hidden="true">
                <path d={phosphorPaths.caretRight} />
              </svg>
            </li>
          </ul>
          <Show when={rows().length === 0}>
            <p class="locations-menu__status" role="status">No known location matches.</p>
          </Show>
          <Show when={switcherBoundsCopy(bounds(), needle())}>
            {(copy) => <p class="locations-menu__status" role="status">{copy()}</p>}
          </Show>
        </Show>
      </div>
      <div class="locations-menu__footer">
        <Show when={props.onFavorites}><button type="button" class="locations-menu__link"
          data-testid="locations-favorites" data-location-focus disabled={busy()}
          onClick={() => { favoritesRequested = true; requestClose(); }}>Favorites…</button></Show>
        <button
          type="button"
          class="locations-menu__link"
          disabled={busy()}
          data-testid="add-network-location-action"
          data-location-focus
          onKeyDown={(event) => handleManualNetworkLocationKey(event, addNetworkLocation)}
          onClick={addNetworkLocation}
        >
          Connect to server…
        </button>
        <button
          type="button"
          class="locations-menu__link"
          disabled={busy()}
          data-testid="switcher-manage-saved"
          data-location-focus
          onKeyDown={(event) => handleManualNetworkLocationKey(event, manageSaved)}
          onClick={manageSaved}
        >
          Manage saved…
        </button>
      </div>
      {/* The reference closes the menu with its keyboard legend. It names the
          keys this dialog actually handles; it is decoration for the reader,
          so it is hidden from assistive tech, which already hears the roles. */}
      <p class="locations-menu__hints" aria-hidden="true">
        <span><span class="locations-menu__key">↑↓</span> Choose</span>
        <span><span class="locations-menu__key">Enter</span> Open</span>
        <span><span class="locations-menu__key">Esc</span> Close</span>
      </p>
      <Show when={busy()}>
        <p class="locations-menu__busy" role="status">Working…</p>
      </Show>
    </dialog>
  );
}
