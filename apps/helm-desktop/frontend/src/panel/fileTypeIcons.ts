import type { Row } from "../generated/api";
import { fileNameParts } from "./fileNameParts";
import { IconDataCache, iconStringBytes } from "./iconDataCache";

// Independent of directory size; excess rows simply retain their generic icon.
export const ICON_WINDOW_LIMIT = 200;
export const ICON_CACHE_LIMIT = 64;
export const ICON_BATCH_SIZE = 16;
type IconRow = Pick<Row, "name" | "is_dir" | "is_symlink">;

/**
 * A themed image from the system icon theme, as a self-describing `data:` URL.
 *
 * Deliberately a wrapper rather than a bare string: it has to be told apart
 * from bundled artwork without inspecting the string's contents.
 */
export interface ThemedFileTypeArt {
  readonly src: string;
}

/**
 * Artwork for one file type. Two arms, because there are two genuinely
 * different sources:
 *
 * - a `string` is Helm's own bundled SVG **path data**, drawn inside the
 *   generic file outline in `currentColor`, so it recolours with the row;
 * - a {@link ThemedFileTypeArt} is a whole image the system icon theme
 *   supplied, which carries its own colours and cannot recolour.
 *
 * The bundled arm is the path data itself so every existing caller keeps the
 * value it already received.
 */
export type FileTypeArt = string | ThemedFileTypeArt;

/**
 * One type to resolve against the system icon theme: the key rows are keyed
 * by, plus one real listing name of that type. The platform derives the
 * content type from the name as text — it never opens the file.
 */
export interface FileTypeRequest {
  readonly key: string;
  readonly name: string;
  /** Existing listing kind, never probed from the file. Omitted means file. */
  readonly is_dir?: boolean;
}

type Catalog = {
  lookup: (extension: string) => string | null;
  /**
   * Themed artwork for a bounded batch, keyed by request key. Optional: a
   * catalog without it is bundled-only, and every row keeps Helm's artwork.
   */
  resolveThemed?: (requests: readonly FileTypeRequest[]) => Promise<ReadonlyMap<string, string>>;
};

export function fileTypeKey(row: IconRow): string {
  if (row.is_symlink) return "";
  // '/' cannot occur in a filename extension, keeping synthetic kind/name
  // keys distinct without changing the existing bundled extension catalog.
  if (row.is_dir) return "/directory";
  const extension = fileNameParts(row).extension.toLowerCase();
  return extension || `/name/${row.name}`;
}

/** The themed image in `art`, or `undefined` when there is none. */
export function themedArt(art: FileTypeArt | undefined): string | undefined {
  return typeof art === "object" ? art.src : undefined;
}

/** The bundled path data in `art`, or `undefined` when there is none. */
export function bundledArt(art: FileTypeArt | undefined): string | undefined {
  return typeof art === "string" ? art : undefined;
}

/**
 * Which themed image a row should draw, given the one it was handed (`src`)
 * and the one that already failed to decode in this row's cell (`failed`).
 *
 * A themed answer is a `data:` URL built from bytes the icon theme supplied,
 * and Helm does not decode them — it only checks the format. A file with a
 * valid PNG or SVG header and unrenderable content therefore reaches the
 * browser, fails silently, and would leave that one row with an *empty* icon
 * cell: the single state in which "no row is ever without an icon" breaks.
 * Answering `undefined` sends the row back down `EntryIcon`'s fallback chain
 * to the bundled artwork, which is the same place a type with no themed icon
 * at all ends up.
 *
 * Compared by value rather than with a boolean flag because pane rows are
 * recycled: the same component instance is reused for a different row on
 * scroll, and a flag would suppress a perfectly good icon for whatever row
 * landed there next.
 */
export function usableThemedSrc(
  src: string | undefined,
  failed: string | null,
): string | undefined {
  return src !== undefined && src === failed ? undefined : src;
}

/** One pane owns one cancellable task and one catalog load, never row-level promises. */
export function createFileTypeIcons(options: {
  publish: (art: ReadonlyMap<string, FileTypeArt>) => void;
  load?: () => Promise<Catalog>;
  schedule?: (job: () => void) => () => void;
}) {
  const load = options.load ?? (() => import("./fileTypeIconCatalog"));
  const schedule = options.schedule ?? ((job: () => void) => {
    const timer = setTimeout(job, 0);
    return () => clearTimeout(timer);
  });
  // One entry per type: the bundled path data (`null` when Helm has no mark
  // for the type) and, once the theme has answered, its image (`null` when the
  // theme had none, or could not be asked). `undefined` means "not asked yet".
  const cache = new IconDataCache<{ path: string | null; themed?: string | null }>(
    ICON_CACHE_LIMIT, entry => iconStringBytes(entry.path) + iconStringBytes(entry.themed),
  );
  let catalog: Catalog | undefined;
  let loading = false;
  let failed = false;
  let disposed = false;
  let scope: string | undefined;
  let revision = 0;
  let requests: FileTypeRequest[] = [];
  let offset = 0;
  const art = new IconDataCache<FileTypeArt>(ICON_WINDOW_LIMIT, value =>
    iconStringBytes(typeof value === "string" ? value : value.src));
  let cancel: (() => void) | undefined;
  // A themed delivery in flight. Holds the next batch back so a pane never has
  // more than one bounded question outstanding.
  let delivering = false;

  function remember(key: string, entry: { path: string | null; themed?: string | null }): void {
    if (!cache.set(key, entry)) cache.set(key, { path: entry.path, themed: null });
  }

  /** The best artwork known for `key` right now: themed beats bundled. */
  function place(key: string): void {
    const entry = cache.get(key);
    if (entry === undefined) return;
    if (entry.themed) art.set(key, { src: entry.themed });
    else if (entry.path) art.set(key, entry.path);
  }

  function enqueue(): void {
    if (disposed || failed || loading || delivering || cancel || offset >= requests.length) return;
    const requestedRevision = revision;
    cancel = schedule(() => {
      if (disposed || requestedRevision !== revision) return;
      cancel = undefined;
      if (!catalog) {
        loading = true;
        // The callback always uses the latest window. Navigation while this is
        // pending replaces the requests without attaching more promise
        // continuations.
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
      const end = Math.min(offset + ICON_BATCH_SIZE, requests.length);
      const batch = requests.slice(offset, end);
      offset = end;
      for (const request of batch) {
        if (!cache.has(request.key)) remember(request.key, { path: catalog.lookup(request.key) });
        place(request.key);
      }
      options.publish(art.snapshot());
      // Bundled artwork is on screen now; the theme is asked for the same
      // batch and upgrades those rows when it answers.
      const wanted = batch.filter((request) => cache.get(request.key)?.themed === undefined);
      const resolveThemed = catalog.resolveThemed;
      if (!resolveThemed || wanted.length === 0) {
        enqueue();
        return;
      }
      delivering = true;
      // Whatever the theme answers is remembered, because the answer is true
      // of the type whether or not this pane still shows it. Only *publishing*
      // is revision-gated: a delivery that lands after navigation must not
      // repaint the window that replaced it. Both settlements release the
      // in-flight slot and re-enter `enqueue`, so a navigation that happened
      // mid-delivery resumes here rather than waiting for another window.
      void resolveThemed(wanted).then((themed) => {
        delivering = false;
        if (disposed) return;
        for (const request of wanted) {
          // Earlier large answers may evict a later request's placeholder.
          // Rebuild its small bundled path so that answer is still admitted.
          remember(request.key, {
            path: catalog?.lookup(request.key) ?? null,
            themed: themed.get(request.key) ?? null,
          });
        }
        if (requestedRevision === revision) {
          for (const request of wanted) place(request.key);
          options.publish(art.snapshot());
        }
        enqueue();
      }, () => {
        delivering = false;
        if (disposed) return;
        // A theme Helm could not ask is ordinary operation, not an error the
        // user is told about: every row keeps its bundled artwork, and the
        // absence is reused while its cache entry remains resident.
        for (const request of wanted) {
          const entry = cache.get(request.key);
          if (entry) remember(request.key, { ...entry, themed: null });
        }
        enqueue();
      });
    });
  }

  return {
    setWindow(nextScope: string, rows: readonly IconRow[]): void {
      if (disposed) return;
      const nextRequests: FileTypeRequest[] = [];
      const seen = new Set<string>();
      for (const row of rows.slice(0, ICON_WINDOW_LIMIT)) {
        const key = fileTypeKey(row);
        // The first row of a type supplies the name the platform reads; every
        // later row of the same type asks nothing.
        if (key && !seen.has(key)) {
          seen.add(key);
          nextRequests.push({ key, name: row.name, ...(row.is_dir ? { is_dir: true } : {}) });
        }
      }
      if (scope === nextScope && nextRequests.length === requests.length
        && nextRequests.every((request, index) => request.key === requests[index]?.key)) return;
      cancel?.();
      cancel = undefined;
      revision++;
      scope = nextScope;
      requests = nextRequests;
      offset = 0;
      art.clear();
      // A refreshed generation may still show resident types. Keep their
      // images mounted instead of publishing generic fallback until the next
      // scheduled batch. Only this window's keys enter the bounded art map.
      for (const request of requests) place(request.key);
      options.publish(art.snapshot());
      enqueue();
    },
    dispose(): void {
      disposed = true;
      revision++;
      cancel?.();
      cancel = undefined;
      requests = [];
      art.clear();
      cache.clear();
    },
  };
}
