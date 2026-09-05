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
import { batch, createEffect, createMemo, createSignal, For, onCleanup, onMount, Show } from "solid-js";

import type { DiscoveredLocations, NetworkShares } from "../generated/api";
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
  activateLocationItem,
  clampLocationsIndex,
  createDiscoverySnapshotRefresh,
  createLocationMenuSnapshotRefresh,
  unprojectedLocationItems,
  filterLocationItems,
  groupLocationItems,
  handleManualNetworkLocationKey,
  isDiscoveredLocationItem,
  isInertDiscoveredLocationItem,
  loadLocationMenu,
  loadLocationMenuFlow,
  locationMenuItemAriaLabel,
  manualNetworkLocationActivation,
  routeLocationActivation,
  toDiscoveredLocationItems,
  type LocationActivation,
  type LocationMenuItem,
} from "./locations";
import { NetworkPlaces } from "./NetworkPlaces";
import type { NetworkLocationDraft } from "./addNetworkLocation";

export interface LocationsOverlayProps {
  /** Pane the drive-menu button / chord targeted. */
  pane: ExecutedPane;
  /** Changes whenever the worker publishes a new cached discovery generation. */
  locationsRevision: number;
  /** The explicit Locations query succeeded, so pane chrome may reread cached capacity. */
  onLoaded: () => void;
  /** After a successful open/connect — parent closes + refetches workspace. */
  onConfirm: (commandId: "locations.open" | "connections.connect" | "locations.open_smb_assist") => void;
  /** Manual and discovered setup open the same typed network-location form. */
  onNetworkLocation: (draft: NetworkLocationDraft) => void;
  onMutation: (commandId: "locations.disconnect") => void;
  onCancel: () => void;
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
  const [networkBusy, setNetworkBusy] = createSignal(false);
  const [serverView, setServerView] = createSignal(false);
  const [network, setNetwork] = createSignal<NetworkShares | null>(null);
  const [entries, setEntries] = createSignal<LocationStripItem[] | null>(null);
  const [discovery, setDiscovery] = createSignal<DiscoveredLocations>({ candidates: [], errors: [] });
  const discoveredItems = createMemo(() => toDiscoveredLocationItems(
    discovery().candidates.filter((candidate) => candidate.kind !== "smb"),
  ));
  const [discoveryState, setDiscoveryState] = createSignal<"idle" | "loading" | "complete" | "error">("idle");
  const [loadError, setLoadError] = createSignal<string | null>(null);
  const [discoveryError, setDiscoveryError] = createSignal<string | null>(null);
  const [needle, setNeedle] = createSignal("");
  const [selected, setSelected] = createSignal(0);
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  let dialogRef: HTMLDialogElement | undefined;
  /** Set before `.close()` so the single `onClose` path can tell confirm from cancel. */
  let confirmed: LocationActivation = null;
  let baseReady = false;
  let baseSnapshotRequested = false;
  let observedRevision = props.locationsRevision;
  const discoveryRefresh = createDiscoverySnapshotRefresh(
    (snapshot) => {
      setDiscovery(snapshot);
      setDiscoveryError(null);
      setDiscoveryState("complete");
    },
    (err) => {
      setDiscoveryError(err instanceof Error ? err.message : String(err));
      setDiscoveryState("error");
    },
  );

  const baseRefresh = createLocationMenuSnapshotRefresh(
    (snapshot) => {
      batch(() => { setEntries(snapshot.entries); setNetwork(snapshot.network); setLoadError(null); });
      baseReady = true;
    },
    (error) => setLoadError(error instanceof Error ? error.message : String(error)),
  );

  function list(): LocationMenuItem[] {
    return filterLocationItems([
      ...unprojectedLocationItems(entries() ?? [], network()),
      ...discoveredItems(),
    ], needle());
  }

  function baseSections() {
    return groupLocationItems(list()).filter((section) => section.title !== "Discovered");
  }

  function discoveredList() {
    return list().filter(isDiscoveredLocationItem);
  }

  function highlight(): number {
    return clampLocationsIndex(selected(), list().length);
  }

  function requestClose() {
    closeShellDialog(dialogRef);
  }

  async function pick(item: LocationMenuItem) {
    if (busy() || networkBusy()) return;
    if (isDiscoveredLocationItem(item) && isInertDiscoveredLocationItem(item)) return;
    if (!isDiscoveredLocationItem(item) && item.action === "none") return;
    setBusy(true);
    setError(null);
    try {
      const outcome = await activateLocationItem(item, props.pane);
      if (outcome == null) {
        setBusy(false);
        return;
      }
      if (!dialogRef?.open) return;
      confirmed = outcome;
      requestClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
      setBusy(false);
    }
  }


  function addNetworkLocation() {
    if (busy() || networkBusy()) return;
    confirmed = manualNetworkLocationActivation();
    requestClose();
  }

  function onDialogClose() {
    const outcome = confirmed;
    confirmed = null;
    routeLocationActivation(outcome, {
      onCancel: props.onCancel,
      onCommand: props.onConfirm,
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
    const revision = props.locationsRevision;
    if (revision === observedRevision) return;
    observedRevision = revision;
    if (baseReady) { void discoveryRefresh.refresh(); void baseRefresh.refresh(); }
  });

  onMount(() => {
    let alive = true;
    setDiscoveryState("loading");
    void loadLocationMenuFlow({
      onBase: (loaded) => {
        if (!alive) return;
        if (!baseReady && !baseSnapshotRequested) setEntries(loaded);
        baseReady = true;
        props.onLoaded();
      },
    }, discoveryRefresh, loadLocationMenu).catch((err: unknown) => {
      if (!alive) return;
      const message = err instanceof Error ? err.message : String(err);
      setLoadError(message);
    });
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
      baseReady = false;
      discoveryRefresh.dispose();
      baseRefresh.dispose();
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
      <Show when={!serverView()}>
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
      </Show>
      <div class="locations-menu__body">
        <Show when={!serverView()}>
        <Show when={error()}>
          {(text) => <p class="locations-menu__error" role="alert">{text()}</p>}
        </Show>
        <Show when={loadError()}>
          {(text) => <p class="locations-menu__error" role="alert">{text()}</p>}
        </Show>
        <Show when={entries()} fallback={
          <Show when={loadError() == null}>
            <p class="locations-menu__empty">Loading locations…</p>
          </Show>
        }>
          <ul class="locations-menu__list" aria-label="Mounted and saved locations">
            <For each={baseSections()}>
              {(section) => (
                <>
                  <li class="locations-menu__section" role="presentation">{section.title}</li>
                  <For each={section.items}>
                    {(menuItem) => {
                      const item = menuItem as LocationStripItem;
                      const index = () => list().indexOf(item);
                      return (
                        <li
                          class="locations-menu__row"
                          classList={{
                            "locations-menu__row--active": index() === highlight(),
                            "locations-menu__row--inert": item.action === "none",
                          }}
                          role="button"
                          tabIndex={item.action === "none" ? -1 : 0}
                          aria-disabled={item.action === "none"}
                          data-location-focus
                          onFocus={() => setSelected(index())}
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
                            {(location) => <MountedLocationDetails location={location() as MountedLocationItem} />}
                          </Show>
                          <Show when={"availability" in item && item.availability !== "Available"}>
                            <span class="locations-menu__row-availability">
                              {"availabilityCopy" in item ? item.availabilityCopy : ""}
                            </span>
                          </Show>
                          <span class="locations-menu__row-action">{item.actionCopy}</span>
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
        <NetworkPlaces pane={props.pane} locationsRevision={props.locationsRevision} filter={needle()} mounted={entries() ?? []}
          disabled={busy()} onBusyChange={setNetworkBusy}
          onDrillChange={setServerView} onSnapshot={(snapshot) => { baseSnapshotRequested = true; void baseRefresh.refresh(snapshot); }}
          onSetup={(draft) => { confirmed = { kind: "network-location", draft }; requestClose(); }}
          onOpen={(commandId) => { confirmed = { kind: "command", commandId }; requestClose(); }}
          onChanged={() => { void baseRefresh.refresh(); props.onLoaded(); props.onMutation("locations.disconnect"); }} />
        <Show when={!serverView()}>
          <section class="locations-menu__discovered" aria-label="Discovered locations">
            <h3 class="locations-menu__section">Discovered</h3>
            <Show when={discoveryState() === "loading"}>
              <p class="locations-menu__status" role="status">Loading cached network services…</p>
            </Show>
            <Show when={discoveryError()}>
              {(text) => <p class="locations-menu__error" role="alert">Discovery failed: {text()}</p>}
            </Show>
            <For each={discovery().errors}>
              {(partial) => (
                <p class="locations-menu__error" role="alert">
                  Could not browse {partial.service_type}: {partial.reason}
                </p>
              )}
            </For>
            <Show when={discoveredList().length > 0} fallback={
              <Show when={discoveryState() === "complete" && discovery().errors.length === 0}>
                <p class="locations-menu__status" role="status">
                  {discovery().candidates.length > 0
                    ? "No discovered services match."
                    : "No discovered services found."}
                </p>
              </Show>
            }>
              <ul class="locations-menu__list" aria-label="Discovered services">
                <For each={discoveredList()}>
                  {(item) => {
                    const index = () => list().indexOf(item);
                    return (
                      <li
                        class="locations-menu__row"
                        classList={{
                          "locations-menu__row--active": index() === highlight(),
                          "locations-menu__row--inert": isInertDiscoveredLocationItem(item),
                        }}
                        role="button"
                        tabIndex={isInertDiscoveredLocationItem(item) ? -1 : 0}
                        data-location-focus
                        onFocus={() => setSelected(index())}
                        aria-disabled={isInertDiscoveredLocationItem(item)}
                        aria-label={locationMenuItemAriaLabel(item)}
                        onClick={() => {
                          setSelected(index());
                          void pick(item);
                        }}
                      >
                        <span class="locations-menu__row-main">
                          <span class="locations-menu__row-title">{item.label}</span>
                          <span class="locations-menu__row-id">{item.host}:{item.port}</span>
                        </span>
                        <span class="locations-menu__row-action">{item.actionCopy}</span>
                      </li>
                    );
                  }}
                </For>
              </ul>
            </Show>
          </section>
        </Show>
      </div>
      <div class="locations-menu__footer" hidden={serverView()}>
        <button
          type="button"
          class="shell-overlay__btn"
          disabled={busy() || networkBusy()}
          data-testid="add-network-location-action"
          data-location-focus
          onKeyDown={(event) =>
            handleManualNetworkLocationKey(event, addNetworkLocation)
          }
          onClick={addNetworkLocation}
        >
          Connect to server
        </button>
      </div>
      <Show when={busy()}>
        <p class="locations-menu__busy" role="status">Working…</p>
      </Show>
    </dialog>
  );
}
