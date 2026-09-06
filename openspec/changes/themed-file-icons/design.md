## Context

`desktop-file-tools` built a deferred icon pipeline: rows render immediately with
a generic glyph, and a lazily loaded catalog enriches the *visible window* on a
bounded schedule, keyed by distinct type, discarding stale deliveries. That
pipeline is the right shape and stays. This change swaps what sits at the end of
it — bundled monochrome artwork becomes the system's themed icon — and adds a
size control.

The constraint that shaped the original design was ADR-0096's refusal of
"per-file native icon lookup", because per-file storage work on a large directory
is exactly the cost Helm exists to avoid. That refusal remains correct. What
makes this change possible is that the expensive part and the useful part are
separable: **the type comes from the name, and the icon comes from the type.**
`g_content_type_guess(name, NULL, 0, NULL)` answers from the filename with no data
and no file access; Windows' `SHGetFileInfo` does the same under
`SHGFI_USEFILEATTRIBUTES`. Ten thousand `.zip` files ask one question.

Verified on the development host rather than assumed: `gio` 0.18 — already a
dependency — exposes `content_type_guess` and `content_type_get_icon` in its
generated bindings, so the Linux route needs no new crate.

One genuinely new problem this change has that its predecessor did not: the
webview cannot read arbitrary filesystem paths, so a resolved icon on disk has to
be *delivered* into the frontend rather than merely named.

## Goals / Non-Goals

**Goals:** colour and recognisable per-type icons in the panes; icon size the
user controls independently of row height; the existing bounded, deferred,
names-only guarantees preserved exactly; a truthful fallback everywhere the theme
cannot answer.

**Non-Goals:** thumbnails or any content-derived preview; per-file association
lookup (the *user's* chosen application for *this* file); executable-embedded
icons; per-file overlays such as emblems or link badges; colour-coded filename
text (deliberately a separate concern); changing row height, which `ui.density`
already owns.

## Decisions

1. **Type from the name, icon from the type.** Resolution is keyed by the derived
   content type, never by the path, so the cache is shared across every file of
   that type and the work is bounded by the visible window's *variety*, not its
   size. This is the decision that keeps ADR-0096's guarantee intact while
   changing its conclusion. *Alternative rejected:* `g_file_query_info` on each
   entry — accurate for files whose contents disagree with their extension, and
   exactly the per-file storage work the ADR refused.

2. **Deliver icon bytes to the webview, cached by type.** The platform service
   returns the resolved icon as bytes plus a type key; the shell hands them to the
   frontend keyed by that type, coalescing concurrent requests and reusing resident
   results across panes. Evicted types may cross the bridge again. Prefer the theme's scalable form where one exists, so a
   larger `ui.icon_size` does not produce a blurry upscale. *Alternative
   rejected:* a custom protocol handler serving files from the theme directory —
   more moving parts and a wider filesystem surface exposed to the webview for no
   gain at this cache size.

3. **Bundled artwork remains the fallback, and the fallback is not a failure
   state.** A type the theme cannot answer, an environment with no theme, or a
   platform whose adapter reports unavailable all fall back to the existing
   Phosphor glyph. Rows still show the immediate generic icon first in every case,
   so the enrichment never gates a render. Fallback is normal operation and must
   not be surfaced as an error.

4. **`ui.icon_size` is independent of `ui.density`.** Density owns row height;
   icon size owns the glyph. Sizes must stay within the row so `ui.density`'s
   fixed-height grid, the virtualized scroller and the existing header/cell
   alignment are untouched — the setting is bounded and clamped, not free-form.
   *Alternative rejected:* deriving icon size from density alone, which was the
   status quo and is precisely what cannot express "compact rows, big icons".

5. **Bounded cache with an explicit eviction bound, per type.** The existing icon
   cache bound stays; themed icons are larger than path data, so the bound is
   expressed in a way that accounts for actual bytes retained rather than entry
   count alone. A directory with unusual variety must not grow memory without
   limit.

6. **Amend ADR-0096 with a new ADR rather than editing its decision.** The
   original decision was correct on the evidence it had; this change narrows one
   clause and records why. Per-file lookup and thumbnails stay rejected — that
   part of the ADR is not weakened, and the new ADR must say so explicitly so a
   future reader does not read the amendment as permission for thumbnails.

## Risks / Trade-offs

- **Appearance now depends on the user's icon theme.** → Correct on Linux,
  different in character on Windows and macOS. Documented as intended behaviour;
  the bundled set guarantees a floor everywhere.
- **Icon lookup could become a new cost on a fast path.** → Keyed per type, off
  the listing path, on the existing bounded visible-window scheduler, with
  deterministic work-count tests proving independence from directory size — the
  same guard the current pipeline already carries.
- **Larger icons could disturb the fixed-height row grid.** → Size is clamped
  within the row box; row-height changes remain `ui.density`'s business, and the
  existing alignment and row-motion checks must stay green.
- **Themed icons may not meet contrast expectations in all four Helm themes.** →
  They are the system's colours, not Helm's, so Helm cannot restyle them without
  defeating the purpose. The contrast gate covers Helm's own chrome; icon
  imagery is out of its scope and that boundary should be stated, not silently
  crossed.
- **Only Linux can be runtime-verified here**, as with every native adapter so
  far. → Unit tests and compilation for Windows and macOS; the record must not
  imply parity.

## Migration Plan

Additive setting field with a shipped default; existing settings files remain
valid and unmodified files keep today's behaviour except that icons become
themed. The schema snapshot changes deliberately. Rollback is reporting the icon
service as unavailable, which returns every row to the bundled artwork — today's
appearance exactly — so rollback is total and safe.

## Open Questions

- What should the shipped default `ui.icon_size` be? The current effective size
  is arguably too small, but raising the default changes appearance for everyone
  on upgrade. Decide with the size control in front of us rather than on paper.
- Should directories get the theme's folder icon, including any per-folder
  variants a desktop provides (Downloads, Pictures)? Standard folder icon in this
  change; per-folder variants would need a path-keyed lookup, which is the
  per-file cost this design refuses.

## Implementation decisions

Linux uses GIO for name-only type inference and a worker-side Freedesktop icon
index, rather than GTK IconTheme: GTK 0.18 requires the main thread and cannot
safely serve the background resolver. The index reads only theme resources.
The default icon size is Medium (14px), preserving the former default-density
size; Small is 12px and Large is 20px, clamped inside the row box.
Directories use the standard native folder icon through the loaded listing kind,
coalesced under one reserved directory key. Symlinks retain the bundled link glyph
without resolving targets or adding overlays. Extensionless names and dotfiles use
separate filename keys (README and Makefile can identify different types); neither
key path consults the file. The earlier closeout note documenting bundled-only
directories described a wiring gap, now corrected, not a deliberate exclusion.

## Cache contract correction — 2026-09-06

The original literal "at most once per session" rule conflicted with bounded
memory, eviction, and continued enrichment when browsing unlimited new types.
Keep continued browsing correct: share one in-flight request per type and reuse
resident data, then allow a new request after eviction. Do not retain unbounded
seen-type history or permanently stop themed enrichment when a cap fills. This
explicitly corrects the former contract; it does not claim eviction met that rule.


Frontend storage policy: 2 MiB each for the shared settled-result LRU, each pane's
64-entry cache, and each pane's 200-entry visible-art map. Every store charges two
bytes per UTF-16 code unit for keys and image/path strings, plus 64 bytes per
entry, conservatively charging strings again when referenced by separate stores.
With two mounted panes this is at most 10 MiB of retained-string policy charges,
not a claim about total browser heap or decoded image textures. Shared null
answers remain subject to a separate 512-entry cap. Each returned batch also has
a 2 MiB budget; a single oversized image keeps fallback artwork.

Pending deliveries are separate from evictable image storage, limited to 32 types
(the two panes' 16-type batches) and 1024 code units per key. Additional callers
wait for a pending batch to settle rather than treating temporary pressure as a
missing icon. Normal visible-window scheduling and stale-response checks remain
unchanged; byte accounting is tested through call counts and published maps,
without a production debug endpoint.
