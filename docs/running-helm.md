# Running Helm

> **Status as of Phase 2A (2026-07-26).** There is **no GUI yet** — `apps/helm-desktop` is
> still an empty shell, and so is `apps/helm-tui`. Everything Helm can do today is driven from
> **`helm-cli`**, which is a complete client, not a debugging stub: it opens a real two-pane
> workspace, navigates, selects, sorts, filters, resolves Total Commander keys, and watches the
> filesystem live.
>
> That is by design, not by accident — see [Why there is no GUI yet](#why-there-is-no-gui-yet).

---

## 1. Build

```bash
cargo build --release -p helm-cli
```

The binary lands at `./target/release/helm-cli`. A debug build works too (`cargo build -p
helm-cli`) but is much slower on large directories — use release for anything real.

Some commands need the `dev-fixtures` feature (the in-memory fake filesystem and the benchmark
stress-tree generator):

```bash
cargo build --release -p helm-cli --features dev-fixtures
```

---

## 2. One-shot commands

These open a directory, do one thing, print, and exit.

| Command | What it does |
| --- | --- |
| `helm-cli ls [PATH]` | List a bounded window of rows. Defaults to `.` |
| `helm-cli sort [PATH] --key <name\|ext\|size\|mtime> [--desc]` | Re-sort and print |
| `helm-cli filter <PATH> <PATTERN>` | Filter and print |
| `helm-cli watch [PATH] [--take N]` | Print live `ListingUpdated` events as the directory changes |
| `helm-cli drives` | Enumerate mount roots |
| `helm-cli keymap resolve '<CHORD>'` | Print the command a key chord is bound to |
| `helm-cli commands list [--query <q>]` | List every command with its bindings |
| `helm-cli bench [--check]` | Run the performance budget suite |

Windowing options on `ls`/`sort`/`filter`: `--offset` (default `0`) and `--len` (default `50`).
**Nothing ever returns a whole directory** — that is an architectural rule (ADR-0002), not a
convenience default.

### Writing

| Command | What it does |
| --- | --- |
| `helm-cli write <PATH> [--fail-after-bytes N]` | Write stdin to `PATH`, replacing it atomically |
| `helm-cli read <PATH>` | Print `PATH`'s bytes to stdout |
| `helm-cli mkdir <PATH>` | Create **one** directory; the parent must exist |
| `helm-cli delete <PATH> [--recursive]` | Delete a file, symlink, or directory |
| `helm-cli rename <FROM> <TO> [--overwrite]` | Move an entry within one provider |

```bash
printf 'hello helm' | helm-cli write /tmp/demo/a.txt
helm-cli read /tmp/demo/a.txt            # hello helm
helm-cli rename /tmp/demo/a.txt /tmp/demo/b.txt
helm-cli delete /tmp/demo --recursive
```

**Three of these five now go through the operation queue.** `mkdir`, `delete` and `rename` are
submitted as jobs — same conflict policy, same journal, same recovery as anything else — and their
surface did not change, which was the test of whether the temporary layering exception they used
to sit behind had been scoped correctly.

`write` and `read` still reach the provider directly, and that is deliberate rather than
unfinished. The queue's vocabulary is copy, move, delete, rename and mkdir; "take bytes from stdin
and put them in a file" is none of those. These two exist to exercise the *provider's* streaming
write contract from a shell — which is what `--fail-after-bytes` is for — and adding a
byte-writing job kind to satisfy a comment would put a test affordance into the operation
vocabulary permanently.

Semantics worth knowing before you rely on them:

- **`write` is create-or-replace, published atomically.** The destination is never visible
  half-written: content is staged beside it and renamed into place. A write that is abandoned,
  or whose `finish` is refused, leaves the destination exactly as it was — a failed overwrite
  cannot truncate your file.
- **A failed chunk is terminal.** Once a write errors partway it can no longer publish, even if
  the caller asks it to. Publishing a prefix over a good file is the data loss the whole write
  path exists to prevent.
- **`mkdir` is not `mkdir -p`.** A missing parent is an error, so "I expected that directory to
  be there" stays distinguishable from "make it so".
- **`delete` without `--recursive` refuses a populated directory** rather than emptying it, and
  says so.
- **`rename` refuses an existing destination** unless `--overwrite`, and never replaces a
  directory even then. POSIX `rename(2)` would silently clobber; Helm does not, because a
  refusal can be escalated once the user decides and a silent replacement cannot be undone.
- **Failures exit non-zero and name the path, the reason, and the remedy** where there is one
  (`--recursive`, `--overwrite`).

`--fail-after-bytes N` abandons a write after exactly `N` bytes have landed. It exists so the
atomic-publish guarantee is checkable from a shell — nothing a script can do makes a real disk
fail mid-write — and is gated behind the `dev-fixtures` feature so it cannot reach a shipped
binary. It simulates a process that gave up partway, **not** an I/O error from the medium;
`FakeVfs`'s fault scheduler covers that case in-process, where it can be deterministic.

### Examples

```bash
# List the current directory, directories first, natural order
./target/release/helm-cli ls

# Biggest files first, top 20
./target/release/helm-cli sort ~/Downloads --key size --desc --len 20

# Case-insensitive substring, or a glob if the pattern has * or ?
./target/release/helm-cli filter ~/Documents '*.pdf'

# Watch a directory; try touching a file in it from another terminal.
# Enumeration itself emits events, so the first one or two are the initial
# listing landing — a filesystem change shows up as a later generation with
# a changed `total`.
./target/release/helm-cli watch /tmp --take 3
#   ListingUpdated generation=1 total=4
#   ListingUpdated generation=2 total=4     <- enumeration settling
#   ListingUpdated generation=3 total=5     <- a file appeared

# What does Total Commander's "parent directory" key do here?
./target/release/helm-cli keymap resolve 'Ctrl+PgUp'
#   nav.parent

# Fuzzy-search the command registry the way a palette will
./target/release/helm-cli commands list --query 'swppn'
#   panel.swap Ctrl+U
```

---

## 3. The workspace session — the actual file manager

`helm-cli workspace --root <DIR>` opens **one real two-pane workspace** (both panes start at
`--root`) and reads newline-delimited directives from **stdin**. This exists because a workspace
is *stateful* — panes, tabs, cursor, selection and history persist across directives — which a
one-shot command cannot express.

### Directive grammar

| Directive | Meaning |
| --- | --- |
| `exec <command-id>` | Run a registry command with no arguments |
| `exec <command-id> <json>` | Run a command with a JSON argument object |
| `query window <pane>` | Print the pane's active tab window, one entry name per line |
| `query selection <pane>` | Print `selection: <name> <name> …` sorted, or `selection: (none)` |
| `query cursor <pane>` | Print `cursor: <name>`, or `cursor: (none)` |

`<pane>` is `left` or `right`.

### Try it

```bash
mkdir -p /tmp/helm-demo/sub && cd /tmp/helm-demo
printf 'aaa' > alpha.txt; printf 'b' > beta.txt; printf 'cc' > gamma.log; printf 'x' > sub/inner.txt
cd -

printf 'exec cursor.first\nexec nav.enter\nquery window left\n' \
  | ./target/release/helm-cli workspace --root /tmp/helm-demo
#   inner.txt
```

A longer session showing the property the whole design turns on — **selection survives a
re-sort**, because selection is keyed on stable entry ids rather than screen position:

```bash
printf 'exec select.pattern {"pattern":"*.txt"}\nquery selection left\nexec view.sort {"key":"Size","direction":"Desc"}\nquery window left\nquery selection left\n' \
  | ./target/release/helm-cli workspace --root /tmp/helm-demo
#   selection: alpha.txt beta.txt
#   sub
#   alpha.txt
#   gamma.log
#   beta.txt
#   selection: alpha.txt beta.txt      <- same files, view reordered
```

Errors are actionable and exit non-zero — an unknown command names the id, and a command that
exists but has no implementation **fails closed** rather than pretending to succeed:

```bash
printf 'exec no.such.command\n' | ./target/release/helm-cli workspace --root /tmp/helm-demo; echo "exit=$?"
printf 'exec palette.open\n'    | ./target/release/helm-cli workspace --root /tmp/helm-demo; echo "exit=$?"
```

---

## 4. Every command available today

33 commands. `helm-cli commands list` prints this live; the bindings come from the shipped
Total Commander keymap and are snapshot-guarded in CI (ADR-0009).

| Command | Binding(s) | Notes |
| --- | --- | --- |
| `panel.switch` | `Tab` | Switch active pane |
| `panel.swap` | `Ctrl+U` | Swap the two panes |
| `panel.drive_menu` | `Alt+F1` `Alt+F2` | **Not wired** — needs a frontend menu |
| `nav.enter` | `Enter` `Ctrl+PgDn` | Enter the directory under the cursor |
| `nav.parent` | `Backspace` `Ctrl+PgUp` | Parent directory |
| `nav.root` | `Ctrl+\` | Mount root |
| `nav.refresh` | `Ctrl+R` | Re-read the directory |
| `nav.open_in_other_pane` | `Ctrl+Left` `Ctrl+Right` | Takes `{"pane":"left"\|"right"}` |
| `nav.quick_filter` | `Ctrl+F` | Takes `{"pattern":"…"}` |
| `nav.history_back` / `_forward` | `Alt+Left` / `Alt+Right` | Per-tab history |
| `nav.history_list` | `Alt+Down` | **Not wired** — needs a frontend menu |
| `view.sort` | `Ctrl+F3`–`Ctrl+F6` | `{"key":"Name\|Ext\|Size\|Mtime","direction":"Asc\|Desc"}` |
| `cursor.up` / `.down` | `Up` / `Down` | One row, in view order |
| `cursor.first` / `.last` | `Home` / `End` | |
| `cursor.page_up` / `.page_down` | `PgUp` / `PgDn` | Takes `{"rows":N}` |
| `cursor.to` | — | `{"index":N}`; rejects out-of-range rather than clamping |
| `tab.new` / `tab.close` | `Ctrl+T` / `Ctrl+W` | Closing the last tab in a column is refused |
| `tab.next` / `tab.prev` | `Ctrl+Tab` / `Ctrl+Shift+Tab` | Wraps |
| `select.toggle` | `Insert` | Toggle, then advance |
| `select.toggle_size` | `Space` | Toggle; on a directory also computes its size |
| `select.pattern` / `_deselect` | `Num +` / `Num -` | `{"pattern":"*.txt"}` |
| `select.invert` | `Num *` | |
| `select.all` | `Ctrl+A` | |
| `hotlist.add` / `hotlist.go` | — / `Ctrl+D` | In-memory only; not persisted yet |
| `palette.open` | `Ctrl+P` | **Not wired** — needs a frontend overlay |

**Three commands deliberately fail closed** (`panel.drive_menu`, `nav.history_list`,
`palette.open`). Each surfaces a menu or overlay that only a frontend can draw, so there is no
core-side action to perform. They are registered so a frontend can *discover* them; inventing
handlers that returned success would be worse than leaving them honest.

File operations — copy, move, delete, rename, mkdir — are **Phase 3** and deliberately not
registered.

---

## 5. Performance

```bash
cargo run --release -p helm-cli --features dev-fixtures -- bench --check
```

Generates a 100 000-entry tree and measures enumerate, re-sort, and filter-keystroke against the
budgets in [ARCHITECTURE.md](ARCHITECTURE.md) §3. `--check` exits non-zero if a budget is
breached, scaled by `HELM_BENCH_MULTIPLIER` (CI uses `3`, because shared runners are noisy).

⚠️ **Measure on a quiet machine.** Background load easily doubles these numbers — see
[benchmarks.md](benchmarks.md) for the methodology, and note that the strict budgets currently
want re-verifying on an idle host.

---

## 6. The desktop shell

There is a window now. It is a **navigator, not yet a file manager**.

```bash
# once, and whenever the frontend changes
cd apps/helm-desktop/frontend && npm ci && npm run build

# then, from the repo root
cargo run --release -p helm-desktop -- /some/directory   # defaults to the working directory
```

### What works

- Two panes, each with its own tab strip, over real directories
- A virtualized file list: a 100k-entry directory costs the frontend the same as a 10-entry one
- Directories first, in their own colour; cursor and selection rendered from core
- The §7.1 navigation and selection keys — every chord is resolved by `helm-core`, not by the
  frontend
- Live refresh: change a directory underneath and the panel updates without being asked

### What does not

- **The window still writes nothing**, and the reason has changed. The operation engine exists
  (Phase 3A-ii), the `file.*` commands are registered, and `F5`, `F6`, `Shift+F6` and `F7` resolve
  in core — but the shell refuses to dispatch them, structurally, at its bridge. What is missing
  is the **queue UI**: there is no progress strip, and no way to show a job that has stopped to
  ask about a conflict. A window that starts modifying your disk while displaying none of it is
  worse than one that declines to start, and a parked job looks exactly like a finished one when
  nothing draws either. That is Phase 3B; drive the queue with `helm-cli` until then.
- **`F8` and `Delete` are unbound, and will stay that way for longer.** To a Total Commander user
  they mean *delete to the recycle bin* — recoverable, reflexive, pressed without looking — and
  Helm has no recycle bin yet. Binding them to an unrecoverable delete would satisfy the letter of
  §7.1 and invert its meaning. `Shift+Delete` is bound, deletes permanently, and says so in its
  own name.
- Command palette, directory hotlist, per-pane history UI and finished light/dark themes are
  deferred to a 2B-ii. The design-token layer is in place so those are additions rather than a
  retrofit.

### Building without Node

`cargo build` works without a JavaScript toolchain: a build script writes a placeholder page when
`frontend/dist` is missing, so someone working on `helm-vfs` never has to install npm. The
placeholder is an **error page** naming what to run — if the window shows it, the frontend was not
built.

### Measuring it

```bash
HELM_UI_AUTORUN=1 cargo run --release -p helm-desktop -- /some/large/directory
```

Opens the window, times 60 windowed queries with the main thread idle, scrolls 600 frames at a
fixed rate, prints one machine-readable `HELM_UI_RESULT` line, and exits non-zero if anything
structural failed. Frame times are **only** enforced where `HELM_UI_TRUST_TIMING=1` says the host
has trustworthy graphics — see [MVP-PLAN.md](MVP-PLAN.md) risk R9, which remains open.

Measured so far (release build, VMware guest, software renderer): windowed query roundtrip **p50
1 ms / p95 1–2 ms** against R2's 5 ms budget. Frame times from this host are not evidence.

### Why 2B was split from 2A

Phase 2A built the entire UI *state* layer in `helm-core` — panes, tabs, cursor, selection,
navigation, history, commands, keymaps — before any pixels existed. Founding principle **P2**: if
a behaviour can be described without pixels it belongs in core, and `helm-cli` must be able to
drive it.

That paid off twice. In 2A, `helm-cli` exposed five API gaps no unit test could see. In 2B-i the
shell found more — recorded in the change's `findings.md` — including that a directory's `size` is
undecidable on the wire, and that core's event stream cannot be subscribed to without owning the
`Workspace` exclusively. Finding those against a renderer cost days; finding them after a shipped
contract would have cost a rework.

The TUI (`apps/helm-tui`) is scheduled for Phase 3½, once the operation queue exists for it to
exercise.

---

## 7. Troubleshooting

**`--provider fake` says the feature is missing** — rebuild with `--features dev-fixtures`.

**`bench` fails instantly** — same cause; the stress-tree generator is behind `dev-fixtures`.

**`watch` seems to miss my change** — enumeration emits events too, so a small `--take` can
exit before your change arrives. Give it `--take 3` or more; the filesystem change is the event
whose `total` differs. Without `--take` it runs until killed.

**`filter` demands a path** — unlike `ls`/`sort`/`watch` it has no default, because clap cannot
place an optional positional before a required one. Pass `.` explicitly.

**The Helm window opens but is completely blank (Linux)** — WebKitGTK can come up with the
process alive, no error, and the window never mapped. The shell sets
`WEBKIT_DISABLE_DMABUF_RENDERER=1` at startup to avoid this and prints a line saying so. If you
have set that variable yourself, the shell leaves your value alone — try `=1`. This is a toolkit
fragility, not a Helm bug, and it is the reason risk R9 is still open.

**The window says "The Helm frontend was not built"** — that page is written by `build.rs` so
that `cargo build` works without Node. Run `npm ci && npm run build` in
`apps/helm-desktop/frontend` and rebuild.

**A `workspace` directive exits non-zero** — that is usually correct. Unknown ids, unwired
commands, malformed JSON arguments and out-of-range cursor indices all fail loudly by design.
The stderr message names what failed, on which target, and what to do about it.
