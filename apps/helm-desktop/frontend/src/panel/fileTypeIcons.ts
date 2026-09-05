import type { Row } from "../generated/api";
import { fileNameParts } from "./fileNameParts";

// Independent of directory size; excess rows simply retain their generic icon.
export const ICON_WINDOW_LIMIT = 200;
export const ICON_CACHE_LIMIT = 64;
export const ICON_BATCH_SIZE = 16;
type IconRow = Pick<Row, "name" | "is_dir" | "is_symlink">;
type Catalog = { lookup: (extension: string) => string | null };

export function fileTypeKey(row: IconRow): string {
  return row.is_dir || row.is_symlink ? "" : fileNameParts(row).extension.toLowerCase();
}

/** One pane owns one cancellable task and one catalog load, never row-level promises. */
export function createFileTypeIcons(options: {
  publish: (paths: ReadonlyMap<string, string>) => void;
  load?: () => Promise<Catalog>;
  schedule?: (job: () => void) => () => void;
}) {
  const load = options.load ?? (() => import("./fileTypeIconCatalog"));
  const schedule = options.schedule ?? ((job: () => void) => {
    const timer = setTimeout(job, 0);
    return () => clearTimeout(timer);
  });
  const cache = new Map<string, string | null>();
  let catalog: Catalog | undefined;
  let loading = false;
  let failed = false;
  let disposed = false;
  let scope: string | undefined;
  let revision = 0;
  let keys: string[] = [];
  let offset = 0;
  let paths = new Map<string, string>();
  let cancel: (() => void) | undefined;

  function enqueue(): void {
    if (disposed || failed || loading || cancel || offset >= keys.length) return;
    const requestedRevision = revision;
    cancel = schedule(() => {
      if (disposed || requestedRevision !== revision) return;
      cancel = undefined;
      if (!catalog) {
        loading = true;
        // The callback always uses the latest window. Navigation while this is
        // pending replaces keys without attaching more promise continuations.
        void load().then((loaded) => {
          loading = false;
          if (disposed) return;
          catalog = loaded;
          enqueue();
        }, () => {
          loading = false;
          failed = true;
        });
        return;
      }
      const end = Math.min(offset + ICON_BATCH_SIZE, keys.length);
      for (; offset < end; offset++) {
        const key = keys[offset]!;
        let path = cache.get(key);
        if (path === undefined) {
          path = catalog.lookup(key);
          if (cache.size >= ICON_CACHE_LIMIT) {
            const oldest = cache.keys().next().value;
            if (oldest !== undefined) cache.delete(oldest);
          }
          cache.set(key, path);
        }
        if (path) paths.set(key, path);
      }
      options.publish(new Map(paths));
      enqueue();
    });
  }

  return {
    setWindow(nextScope: string, rows: readonly IconRow[]): void {
      if (disposed) return;
      const nextKeys = [...new Set(rows.slice(0, ICON_WINDOW_LIMIT).map(fileTypeKey).filter(Boolean))];
      if (scope === nextScope && nextKeys.length === keys.length && nextKeys.every((key, index) => key === keys[index])) return;
      cancel?.();
      cancel = undefined;
      revision++;
      scope = nextScope;
      keys = nextKeys;
      offset = 0;
      paths = new Map();
      options.publish(paths);
      enqueue();
    },
    dispose(): void {
      disposed = true;
      revision++;
      cancel?.();
      cancel = undefined;
      keys = [];
      paths.clear();
      cache.clear();
    },
  };
}
