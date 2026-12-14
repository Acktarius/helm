/**
 * Native OS shell context menu router (Windows Explorer `IContextMenu`).
 *
 * Mirrors `propertiesRoute.ts`: core decides eligibility and returns exact OS
 * paths (`Query::ShellMenuRoute` / `Query::FolderShellMenuRoute`), while the
 * desktop shell hosts the isolated native popup off the UI thread.
 *
 * Guarantees:
 * - Never drops items silently: core answers all paths or none with a reason.
 * - Supersedes earlier in-flight requests cleanly when the user right-clicks
 *   again.
 * - Shows a loading notice only if building takes longer than 150 ms.
 * - Maps canonical standard verbs (`cut`/`copy`/`paste`/`delete`/`rename`) back
 *   to Helm's own commands instead of executing them inside Explorer.
 */
import type { FileSource, FolderTarget, Query, QueryResult } from "../generated/api";
import type {
  DesktopShellMenuOutcome,
  DesktopShellMenuRequest,
  HelmDelegatedVerb,
  HelmMenuEntry,
  ShellMenuCommandError,
} from "./systemShellMenu";

export const SHELL_MENU_LOADING_DELAY_MS = 150;
export const SHELL_MENU_LOADING_MESSAGE = "Loading Explorer menu… Esc to cancel";
/** Sentinel command id for the "More Helm Commands…" item merged into the
 *  native Windows Explorer menu in Explorer-default mode. */
export const HELM_MORE_MENU_ACTION_ID = "__helm_more_menu__";

/** Whether a pane's `ListingKind` is fed Find results (`"find_results"` on the wire). */
export function isFindResultsListingKind(kind: string | null | undefined): boolean {
  return kind === "find_results";
}

export type FindModeCommandPlan =
  | { kind: "run_chosen" }
  | { kind: "run_clipboard"; source: FileSource }
  | { kind: "refuse"; message: string };

/**
 * Decide how a delegated or merged Helm command may execute in Find mode so
 * it can never operate on a different set of files than the Explorer menu was
 * built for:
 * - Clipboard Copy/Cut:
 *   - When the menu targeted a multi-mark Find set (`decidedPaths.length > 1`),
 *     strip `fallback_index` so core's single-hit clipboard refusal runs rather
 *     than silently exporting only the one clicked row.
 *   - When the menu targeted a single hit (clicked unmarked row or single mark),
 *     keep `source` (with `fallback_index`) so clipboard exports that exact hit.
 * - Workspace commands (`file.copy`, `file.move`, `file.pack`, `file.trash`):
 *   - Always execute on core's live chosen Find set (`view.chosen_hits()`).
 *     Require `chosenPaths` (queried with `fallback_index: null`) to equal
 *     `decidedPaths`; otherwise refuse rather than touching other marked/cursor hits.
 */
export function planFindModeCommandAction(
  commandId: string,
  source: FileSource,
  decidedPaths: readonly string[],
  chosenPaths: readonly string[] | null,
): FindModeCommandPlan {
  if (commandId === "file.rename") {
    return { kind: "refuse", message: "Rename is unavailable in Find results." };
  }
  if (commandId === "file.clipboard_paste") {
    return { kind: "refuse", message: "Paste is unavailable in Find results." };
  }
  if (commandId === "file.clipboard_copy" || commandId === "file.clipboard_cut") {
    if (decidedPaths.length > 1) {
      return { kind: "run_clipboard", source: { ...source, fallback_index: null } };
    }
    return { kind: "run_clipboard", source };
  }
  if (chosenPaths == null || !samePathList(chosenPaths, decidedPaths)) {
    return {
      kind: "refuse",
      message:
        "Select or move the cursor to that Find result before running this Helm command.",
    };
  }
  return { kind: "run_chosen" };
}

/** Build the quick Helm action block placed above the native Explorer items
 *  when Windows Explorer is set as the default right-click menu. */
export function mergedHelmItemsForSelection(
  count: number,
  findMode: boolean,
): HelmMenuEntry[] {
  const items: HelmMenuEntry[] = [];
  if (count === 1 && !findMode) {
    items.push(
      { id: "view.open", label: "View\tF3" },
      { id: "file.edit", label: "Edit\tF4" },
    );
  }
  items.push(
    { id: "file.copy", label: "Copy to Other Pane…\tF5" },
    { id: "file.move", label: "Move to Other Pane…\tF6" },
    { id: "file.pack", label: "Pack…\tAlt+F5" },
  );
  if (!findMode) {
    items.push({ id: HELM_MORE_MENU_ACTION_ID, label: "More Helm Commands…" });
  }
  return items;
}

/** Build the quick Helm action block placed above the native folder-background
 *  Explorer menu when Windows Explorer is set as the default right-click menu. */
export function mergedHelmItemsForFolder(): HelmMenuEntry[] {
  return [
    { id: "file.mkdir", label: "New Folder…\tF7" },
    { id: "file.create", label: "New File…\tShift+F4" },
    { id: "terminal.open", label: "Open Terminal Here\tF9" },
    { id: HELM_MORE_MENU_ACTION_ID, label: "More Helm Commands…" },
  ];
}

export interface ShellMenuOpenRequest {
  clientX: number;
  clientY: number;
  excludeRect?: [number, number, number, number];
  extendedVerbs: boolean;
  keyboard: boolean;
  /** Optional Helm items merged above the Explorer items (Explorer-default mode). */
  helmItems?: HelmMenuEntry[] | ((paths: readonly string[]) => HelmMenuEntry[]);
}

export interface ShellMenuCallHandlers {
  onUnavailable?: (reason: string) => void | Promise<void>;
  onCancelled?: () => void;
  onInvoked?: (verb?: string) => void | Promise<void>;
  onDelegateToHelm?: (
    commandId: string,
    verb: HelmDelegatedVerb,
    paths: readonly string[],
  ) => void | Promise<void>;
  onHelmAction?: (
    commandId: string,
    paths: readonly string[],
  ) => void | Promise<void>;
}

export interface ShellMenuRouterDeps {
  query: (request: Query) => Promise<QueryResult>;
  showPopup: (request: DesktopShellMenuRequest) => Promise<DesktopShellMenuOutcome>;
  isDarkTheme: () => boolean;
  onActiveChange?: (active: boolean) => void;
  onLoadingChange: (loading: boolean) => void;
  onUnavailable: (reason: string) => void | Promise<void>;
  onError: (message: string) => void;
  onCancelled?: () => void;
  onInvoked?: (verb?: string) => void | Promise<void>;
  onDelegateToHelm?: (
    commandId: string,
    verb: HelmDelegatedVerb,
    paths: readonly string[],
  ) => void | Promise<void>;
  onHelmAction?: (
    commandId: string,
    paths: readonly string[],
  ) => void | Promise<void>;
  setTimeout?: typeof setTimeout;
  clearTimeout?: typeof clearTimeout;
}

export type ShellMenuRouteResult =
  | { kind: "cancelled" }
  | { kind: "invoked"; verb?: string }
  | { kind: "delegated"; commandId: string; verb: HelmDelegatedVerb }
  | { kind: "helm_action"; commandId: string }
  | { kind: "unavailable"; reason: string }
  | { kind: "error"; message: string }
  | { kind: "superseded" };

/** Exact path-list equality used when re-verifying delegated verbs against the
 *  exact set the Windows Explorer menu was built for. */
export function samePathList(a: readonly string[], b: readonly string[]): boolean {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i += 1) {
    if (a[i] !== b[i]) return false;
  }
  return true;
}

export function helmCommandForDelegatedVerb(verb: HelmDelegatedVerb): string {
  switch (verb) {
    case "cut":
      return "file.clipboard_cut";
    case "copy":
      return "file.clipboard_copy";
    case "paste":
      return "file.clipboard_paste";
    case "delete":
      return "file.trash";
    case "rename":
      return "file.rename";
  }
}

function isCommandError(err: unknown): err is ShellMenuCommandError {
  return (
    typeof err === "object" &&
    err !== null &&
    "kind" in err &&
    "message" in err &&
    typeof (err as { message: unknown }).message === "string"
  );
}

export function createShellMenuRouter(deps: ShellMenuRouterDeps) {
  const schedule = deps.setTimeout ?? setTimeout;
  const unschedule = deps.clearTimeout ?? clearTimeout;
  let generation = 0;
  let loadingVisible = false;

  async function run(
    routeQuery: Query,
    open: ShellMenuOpenRequest,
    handlers?: ShellMenuCallHandlers,
  ): Promise<ShellMenuRouteResult> {
    const gen = ++generation;
    const onUnavailable = handlers?.onUnavailable ?? deps.onUnavailable;
    const onCancelled = handlers?.onCancelled ?? deps.onCancelled;
    const onInvoked = handlers?.onInvoked ?? deps.onInvoked;
    const onDelegateToHelm = handlers?.onDelegateToHelm ?? deps.onDelegateToHelm;
    const onHelmAction = handlers?.onHelmAction ?? deps.onHelmAction;

    deps.onActiveChange?.(true);
    let timer: ReturnType<typeof setTimeout> | undefined;

    try {
      let routeResult: QueryResult;
      try {
        routeResult = await deps.query(routeQuery);
      } catch (err) {
        if (gen !== generation) return { kind: "superseded" };
        const message = err instanceof Error ? err.message : String(err);
        deps.onError(message);
        return { kind: "error", message };
      }
      if (gen !== generation) return { kind: "superseded" };
      if (!("ShellMenuRoute" in routeResult)) {
        const message = "Unexpected response while checking Windows Explorer menu eligibility.";
        deps.onError(message);
        return { kind: "error", message };
      }
      const decided = routeResult.ShellMenuRoute;
      if (decided.route !== "System" || decided.paths.length === 0) {
        const reason = decided.reason ?? "Windows Explorer menu is unavailable for these items.";
        await onUnavailable(reason);
        return { kind: "unavailable", reason };
      }

      const helmItems =
        typeof open.helmItems === "function"
          ? open.helmItems(decided.paths)
          : (open.helmItems ?? []);

      timer = schedule(() => {
        if (gen !== generation) return;
        loadingVisible = true;
        deps.onLoadingChange(true);
      }, SHELL_MENU_LOADING_DELAY_MS);

      const outcome = await deps.showPopup({
        target_kind: decided.target_kind === "FolderBackground" ? "folder_background" : "items",
        paths: decided.paths,
        client_x: open.clientX,
        client_y: open.clientY,
        ...(open.excludeRect == null ? {} : { exclude_rect: open.excludeRect }),
        extended_verbs: open.extendedVerbs,
        dark_mode: deps.isDarkTheme(),
        keyboard: open.keyboard,
        ...(helmItems.length === 0 ? {} : { helm_items: helmItems }),
      });
      if (gen !== generation) return { kind: "superseded" };
      if (outcome.kind === "cancelled") {
        onCancelled?.();
        return { kind: "cancelled" };
      }
      if (outcome.kind === "delegate_to_helm") {
        const commandId = helmCommandForDelegatedVerb(outcome.verb);
        await onDelegateToHelm?.(commandId, outcome.verb, decided.paths);
        return { kind: "delegated", commandId, verb: outcome.verb };
      }
      if (outcome.kind === "helm_action") {
        await onHelmAction?.(outcome.id, decided.paths);
        return { kind: "helm_action", commandId: outcome.id };
      }
      await onInvoked?.(outcome.verb);
      return { kind: "invoked", verb: outcome.verb };
    } catch (err) {
      if (gen !== generation) return { kind: "superseded" };
      if (isCommandError(err) && err.kind === "cancelled") {
        onCancelled?.();
        return { kind: "cancelled" };
      }
      const message = isCommandError(err)
        ? err.message
        : err instanceof Error
          ? err.message
          : String(err);
      deps.onError(message);
      return { kind: "error", message };
    } finally {
      if (timer !== undefined) unschedule(timer);
      if (gen === generation) {
        if (loadingVisible) {
          loadingVisible = false;
          deps.onLoadingChange(false);
        }
        deps.onActiveChange?.(false);
      }
    }
  }

  return {
    routeItems(
      source: FileSource,
      open: ShellMenuOpenRequest,
      handlers?: ShellMenuCallHandlers,
    ): Promise<ShellMenuRouteResult> {
      return run({ ShellMenuRoute: { source, probe_support: false } }, open, handlers);
    },
    routeFolder(
      folder: FolderTarget,
      open: ShellMenuOpenRequest,
      handlers?: ShellMenuCallHandlers,
    ): Promise<ShellMenuRouteResult> {
      return run({ FolderShellMenuRoute: { folder, probe_support: false } }, open, handlers);
    },
  };
}
