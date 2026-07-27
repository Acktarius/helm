# Findings — building the first graphical frontend against `helm-api`

`design.md` says a gap found while building this shell "is the change's most
valuable possible outcome and must not be smoothed over". This file is where
those go, as they are found, so task 10.4 formalises a record rather than
reconstructing one from memory.

Each finding states what the API says, what it does, what the frontend had to
do about it, and what would fix it.

---

## FINDING-1 — a directory's `size` is undecidable on the wire

**Status**: open · **Found in**: task group 3 (the file panel) · **Severity**: medium

**What the contract says.** `helm_api::Row::size` documents, for a directory:
`0` until a recursive size has been explicitly computed via
`select.toggle_size`, and the last computed value after that — "there is no
third state distinguishing 'never computed' from 'computed and genuinely
empty'; both read as `0`."

**What actually happens.** `LocalProvider` passes the provider's raw metadata
through, so an uncomputed directory arrives with its **inode** size — 4096 on
ext4, not 0. Verified directly: `stat -c %s crates/helm-core/src/command` →
`4096`, and the panel rendered "4.0 KB" beside every folder.

**Why it matters.** The two states the contract says are indistinguishable
(`0` = never computed, `0` = computed and empty) are not the states that
actually occur. The real ambiguity is worse: a frontend receives a number and
cannot tell whether it is a **computed recursive size** or an **inode size**,
and those differ by orders of magnitude. In a file manager that number is what
a user reads to decide what to copy, so rendering the wrong one is not a
cosmetic error.

**What the frontend did.** Renders "—" for every directory and ignores `size`
entirely (`FilePanel.formatSize`). Deliberately *not* worked around by
guessing — treating 4096 as "probably an inode" would be the frontend
inventing a semantic the API declined to provide, and it would be wrong for
any directory whose computed size happens to be 4096.

**What would fix it.** The wire needs to say which it is. Either:

- carry the computed size in a distinct, optional field (`computed_size:
  Option<u64>`), leaving `size` as the provider's raw value; or
- have the provider normalise an uncomputed directory to `0` so the documented
  contract becomes true, accepting that a genuinely-4096-byte computed size is
  then indistinguishable from uncomputed.

The first is better: it keeps the raw value available and makes "computed"
explicit rather than inferred. Either way, `select.toggle_size` is Phase 2B-ii
or later, so this is not urgent — but it must be settled **before** a
directory size is ever displayed as a number, or the first display will be
wrong.
