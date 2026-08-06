## Context

`Workspace::open_from_session_with_clock_and_drives` builds each restored tab in one closure
(`crates/helm-core/src/workspace/session_persist.rs`, `open_restored_tab`). Measured, it does this:

```rust
let preferred = parse_tab_path(&tab_session.path).unwrap_or_else(|| safe_root.clone());
let (path, session) = match open_session(&mounts, &preferred, &clock) {
    Ok(session) => (preferred, session),
    Err(_) => {
        let session = open_session(&mounts, &safe_root, &clock)?;   // fallback
        (safe_root.clone(), session)
    }
};
...
tab.set_pending_rebind(
    tab_session.cursor_name.clone(),
    tab_session.selected_names.clone(),
);   // ← applied unconditionally, including on the fallback branch
```

`set_pending_rebind` has exactly one caller — this one — so the change is contained. The names are
consumed later by `Tab::try_rebind_pending`, which resolves them against whatever listing the tab
actually opened.

**There are two distinct ways for a tab to be showing a directory other than the saved one**, and
only one of them is a failed open:

1. **The open failed** — the `Err(_)` arm above. Unmounted volume, deleted directory, dead remote.
2. **The path never parsed** — `parse_tab_path` returns `None` for an empty or malformed string, and
   `unwrap_or_else` substitutes `safe_root` *before* any open is attempted. The open then succeeds,
   and `path == preferred`, so a check phrased as "did we open the path we preferred?" reports a
   match and applies the names anyway.

Case 2 is the one a hasty fix misses. Any guard must be derived from "did the saved path parse **and**
open?", not from comparing the resulting path against `preferred`.

## Goals / Non-Goals

**Goals:**

- A tab that is not showing its saved directory does not adopt that directory's cursor or selection.
- Both fallback routes are covered, including the unparseable-path one.
- A test that would fail if the guard were phrased as `path == preferred`.

**Non-Goals:**

- Changing the fallback itself. Opening the safe root is specified and right.
- Trying to *relocate* the saved cursor — searching for the name elsewhere, or remembering it in case
  the volume comes back. A restored tab pointing somewhere the user did not save is the hazard; the
  fix is to have no cursor, which is what a fresh tab has.
- History, sort, and hidden-entry visibility. History is a list of paths and is unaffected by which
  directory opened; sort and visibility are view preferences, not entry identity, and applying them
  to a fallback listing is harmless and arguably desirable.
- The epoch machinery. This is a different mechanism: the ids resolved after a fallback are perfectly
  current — the directory is wrong, not the enumeration.

## Decisions

### 1. Guard at the call site, not inside the rebind

`set_pending_rebind` is a `Tab` method that records names for later resolution; it has no idea which
path the tab was *supposed* to open, and giving it one would mean threading the saved path into
`Tab` purely so it can decline to use it. The knowledge lives in the restore closure, which is where
both fallback branches are visible. Simply not recording a pending rebind on a fallback is the
smaller change and leaves `Tab` unaware of a concept it does not need.

**The alternative considered** — carry the saved path alongside the names and compare at rebind time
— is more self-documenting but adds a field to `Tab` and a comparison that can only ever be false in
one place. Prefer the call-site guard unless implementation shows the closure cannot cleanly express
"the saved path opened".

### 2. Discard, do not defer

When the guard fires, the names are dropped, not held in case the tab later navigates to the saved
path. Holding them would mean a cursor jumping to a remembered position on some future navigation,
which is a surprise with no user asking for it.

### 3. The distinction the test must encode

A test that saves `/gone/notes.txt`, falls back to a safe root that does *not* contain `notes.txt`,
and asserts no cursor, proves almost nothing — the rebind would have found no match anyway. **The
fixture must place a colliding name in the safe root**, so the difference between fixed and unfixed
is a cursor on a real file versus no cursor at all. Cover the unparseable-path route too, since that
is the one a `path == preferred` guard would let through.

## Risks / Trade-offs

- **[A user loses their cursor when a volume is temporarily unavailable]** → They were going to lose
  it regardless: the tab is showing a different directory, so the saved cursor has nowhere correct to
  land. The choice is between no cursor and a cursor on an unrelated file.
- **[The guard is phrased against `preferred` and silently misses case 2]** → Covered by requiring a
  test for the unparseable route specifically. This is the most likely way to ship a fix that looks
  right and is half-wrong.
- **[Scope drift into "restore the cursor when the path comes back"]** → Out of scope; that is a
  feature.

## Migration Plan

None. No format change — existing session files are read exactly as before; the only difference is
that names saved for an unreachable directory are now ignored instead of misapplied.

## Open Questions

None. This is a small, well-understood guard; if implementation turns up a reason the closure cannot
express the condition cleanly, that is the moment to reconsider decision 1 and say so.
