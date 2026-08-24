## Context

`ViewerSession` already opens any readable VFS file through bounded sequential
reads and exposes text/hex/image windows to both `Query::View` and
`Query::QuickView`. The desktop's shared `filePreview.ts` controller and
`FilePreview.tsx` renderer virtualize those windows for F3 and Ctrl+Q. The
remaining gap is navigation inside text: the shell has no whole-file search,
no next/previous match, no goto-line UI, and each mount forgets its Wrap choice.

The shared command gateway is serialized. A synchronous no-match scan on a
large local file or a slow remote would therefore block unrelated commands.
Search must also retain the viewer's no-full-file-load rule, work through
`helm-cli`, reject stale quick-view results after cursor movement, and avoid an
unbounded list of match positions.

## Goals / Non-Goals

**Goals:**

- Literal text search with optional case matching for F3 and Ctrl+Q.
- Cancellable background next/previous navigation with honest progress,
  wrap, no-match, and provider-failure states.
- One-based goto-line for either viewer target.
- Bounded, window-local highlighting and one shared desktop search/goto UI.
- Separate persisted Wrap defaults for the full viewer and quick view.
- Complete core/API/CLI/desktop wiring with executable product proof.

**Non-Goals:**

- Hex/raw-byte or image search; multiline needles; regex; whole-word search;
  replacement; editing; encoding override.
- Automatically searching every file quick view reaches during cursor motion.
- TUI search presentation in this change.

## Decisions

### D1 — A cancellable worker per active viewer search

Each `ViewerSession` owns an optional search controller with shared,
synchronized state. Starting search, next, or previous cancels the prior
generation and spawns a worker with the session's provider and path. The
command returns after the worker starts. The worker reads with the viewer's
bounded chunk size and publishes only criteria, direction, progress, settled
state, and one active match.

Forward search stops on the first match after its anchor, then scans from the
start to the anchor once when wrapping is needed. Previous search scans toward
the anchor while keeping only its last eligible candidate; when none exists it
continues through the remaining file to find the wrapped predecessor. Neither
direction stores every match. A cancellation flag is checked before every
read and before every landing.

Alternatives rejected: synchronous scans can block the gateway; frontend-only
scans miss unloaded content and violate P2; indexing every hit is unbounded on
files such as repeated-character logs.

### D2 — Search state rides the existing bounded view answer

`ViewResult` gains optional search state and a navigation target carrying a
monotonic revision plus zero-based line index. `ViewTextWindow` gains bounded
match spans for only the returned lines. Desktop and CLI therefore keep using
`Query::View` / `Query::QuickView`; no second payload can race the window it
describes. The desktop polls only while search reports `searching`, and its
controller notifies subscribers on each landed query.

Immediate argument/mode errors remain typed command errors. Asynchronous VFS
failures settle the search as `failed` with the typed reason while the last
good window remains renderable. Mode switch, viewer close, a replacement
search, and quick-view retarget cancel obsolete generations.

### D3 — Explicit viewer target on new commands

New registered commands are `view.search`, `view.search_next`,
`view.search_previous`, `view.search_clear`, and `view.goto_line`. Their args
carry `target = view | quick-view`; omission defaults to `view` for scripting
compatibility. `view.search` carries a non-empty, single-line needle,
`match_case` (default false), and an optional zero-based anchor line. Goto-line
accepts a one-based line and publishes navigation only after the indexed text
session proves the target exists. Existing `view.goto {offset}` is unchanged.

`view.quick_search_open` is a registered UI entry command bound to
Ctrl+Shift+F. Its core handler verifies that quick view is enabled and holds a
text session; only then does the desktop focus the shared search bar. This is
the same validated entry-point pattern already used by shell overlays, not an
unconditional success stub.

### D4 — Matching follows the existing content-search byte rule

The chunk-overlap matcher used by find-content is extracted into a reusable
bounded primitive that can report absolute match offsets rather than only a
boolean. Default matching folds ASCII case; Match case compares UTF-8 bytes
exactly. Non-ASCII characters therefore match exactly in either mode unless
their bytes are ASCII letters. This keeps find and viewer semantics aligned
without adding a Unicode case-folding dependency.

The worker counts line breaks while scanning and reports absolute byte range,
zero-based line, and byte column. Window-local spans are derived from the
displayed decoded lines and absolute bytes; the frontend converts UTF-8 byte
columns to JavaScript string indexes before slicing, so multibyte prefixes do
not shift highlights.

### D5 — Shared UI with surface-specific shortcut ownership

`filePreview.ts` gains search draft/state, controlled polling, navigation
revision handling, and commands over its existing `view | quick-view` source
adapter. `FilePreview.tsx` owns the shared search/goto bar, match marks, status,
and next/previous controls. A new navigation revision scrolls once to the
target line and requests a bounded window around it.

The modal F3 surface opens search with Ctrl+F. Quick view deliberately leaves
Ctrl+F on the active pane's quick filter and uses Ctrl+Shift+F. Ctrl+G opens
goto-line on both. In the search field, Enter means next, Shift+Enter previous,
and Esc closes the bar and returns focus to the viewer scroller (F3) or active
pane (Ctrl+Q). Quick-view retarget keeps the draft needle and Match case flag,
clears the old result, and waits for a new user action before scanning.

### D6 — Two typed Wrap settings, no session-schema duplication

The v1 settings schema gains optional `viewer.wrap_f3` and
`viewer.wrap_quick_view`, both default false. They cross `Query::Settings`,
the typed update command, `helm-cli settings`, and Config UI. Each preview
mount initializes from its setting. A live Wrap click writes through core,
shows the requested value while saving, and confirms it from a stored-state
re-read; rejection restores the prior state and shows the typed error.

The live control reflects the requested value while the write is in flight,
then settles onto the re-read stored value. A refusal restores the prior value
and shows its typed reason, so temporary feedback is responsive without being
presented as persisted success.

Wrap is a user preference rather than transient workspace state, so it does
not also enter the session-store schema. Missing fields preserve old files and
current behavior.

## Risks / Trade-offs

- [Previous search may scan most of a large file] → it runs off the command
  path, uses bounded buffers, publishes progress, and is cancellable.
- [Polling adds queries during a slow search] → only one controller query is
  in flight, polling stops on every settled state, and stale generations drop.
- [ASCII-only case folding surprises some non-English searches] → state the
  rule in UI/docs and keep exact UTF-8 matching; Unicode folding is a separate
  dependency/design decision.
- [Quick-view cursor bursts can obsolete work] → retarget cancels the worker,
  keeps only the draft, and never auto-starts a replacement scan.
- [Settings writes can fail while a preview is open] → retain the last stored
  value and present the core-produced reason; never claim the toggle persisted.
- [Goto-line can require forward indexing] → reuse bounded text indexing and
  publish success/out-of-range honestly; no full-file buffer is created.

## Migration Plan

All wire and settings changes are additive. Regenerate and snapshot the API in
the same change; absent Wrap fields read as false. Existing `view.goto`, F3,
Ctrl+Q, and Ctrl+F bindings keep their current meanings. Rollback is a normal
revert; settings files containing the optional fields remain human-readable,
and older builds may reject unknown fields according to the existing strict
loader contract.

## Open Questions

_None. The operator approved text-only literal search, Match case, separate
Wrap settings, and Ctrl+Shift+F for quick-view search._
