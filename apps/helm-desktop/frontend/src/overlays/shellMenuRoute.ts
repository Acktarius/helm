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
  ShellMenuCommandError,
} from "./systemShellMenu";

export const SHELL_MENU_LOADING_DELAY_MS = 150;
export const SHELL_MENU_LOADING_MESSAGE = "Loading Explorer menu… Esc to cancel";

export interface ShellMenuOpenRequest {
  clientX: number;
  clientY: number;
  excludeRect?: [number, number, number, number];
  extendedVerbs: boolean;
  keyboard: boolean;
}

export interface ShellMenuCallHandlers {
  onCancelled?: () => void;
  onInvoked?: (verb?: string) => void | Promise<void>;
  onDelegateToHelm?: (
    commandId: string,
    verb: HelmDelegatedVerb,
    paths: readonly string[],
  ) => void | Promise<void>;
}

export interface ShellMenuRouterDeps {
  query: (request: Query) => Promise<QueryResult>;
  showPopup: (request: DesktopShellMenuRequest) => Promise<DesktopShellMenuOutcome>;
  isDarkTheme: () => boolean;
  onActiveChange?: (active: boolean) => void;
  onLoadingChange: (loading: boolean) => void;
  onUnavailable: (reason: string) => void;
  onError: (message: string) => void;
  onCancelled?: () => void;
  onInvoked?: (verb?: string) => void | Promise<void>;
  onDelegateToHelm?: (
    commandId: string,
    verb: HelmDelegatedVerb,
    paths: readonly string[],
  ) => void | Promise<void>;
  setTimeout?: typeof setTimeout;
  clearTimeout?: typeof clearTimeout;
}

export type ShellMenuRouteResult =
  | { kind: "cancelled" }
  | { kind: "invoked"; verb?: string }
  | { kind: "delegated"; commandId: string; verb: HelmDelegatedVerb }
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
    const onCancelled = handlers?.onCancelled ?? deps.onCancelled;
    const onInvoked = handlers?.onInvoked ?? deps.onInvoked;
    const onDelegateToHelm = handlers?.onDelegateToHelm ?? deps.onDelegateToHelm;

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
        deps.onUnavailable(reason);
        return { kind: "unavailable", reason };
      }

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
