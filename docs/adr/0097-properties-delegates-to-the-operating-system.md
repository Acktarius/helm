# 0097. Properties delegates to the operating system, with Helm's dialog as the fallback

- **Status**: Accepted
- **Date**: 2026-09-06
- **Area**: Core, platform, desktop, CLI
- **Related**: `openspec/changes/system-file-properties/`, [ADR-0096](0096-desktop-file-tools-keep-enrichment-off-listing.md)

## Context

Helm shipped its own Properties dialog in `desktop-file-tools` (ADR-0096): a bounded, on-demand metadata reader that never touches the listing path. It answers what a file manager can answer from `stat` — type, size, timestamps, permission bits — and nothing else.

That is a smaller answer than the one people press `Alt+Enter` for. Total Commander's Properties on Windows *is* the shell property sheet, with its Security, Details, Previous Versions and per-application tabs. The equivalent exists on every desktop Helm targets: `org.freedesktop.FileManager1.ShowItemProperties` on Linux, `SHObjectProperties` on Windows, Finder's "Get Info" on macOS. Reimplementing any of it would be a permanent, per-platform maintenance debt for a worse result.

Three properties of that handoff shaped the decision. It is *not always possible* — an archive member or an un-downloaded remote entry has no path to hand over, and a seat with no file manager has nothing to ask. It is *not free* — asking whether the route exists is a native call, and the shell answers queries holding its one workspace lock. And it is *not owned* — no platform reports where its window went, whether it is still open, or when the user closed it.

## Decision

**`file.properties` hands the chosen set to the operating system's own Properties window, and falls back to Helm's existing bounded dialog with a stated reason when it cannot.** The route is decided once, in core, from the same selection-or-cursor `export_files` snapshot every other file handoff uses, and exposed additively as `Query::PropertiesRoute` / `QueryResult::PropertiesRoute`.

**Routing is all or nothing.** The system route applies only when *every* captured entry has an OS path and the set fits the platform bound. One archive member, one remote entry, or one name with no exactly representable OS path sends the whole set to Helm's dialog. `PropertiesRoute::paths` is therefore either every path or empty — by construction, no caller is ever handed a partial list it could split across both dialogs, and no entry is ever dropped to make the system route apply to the remainder. A person who selected six files and pressed Properties gets one answer about those six files, not two answers about four and two.

**The bound is 32 items**, far below the clipboard's 16,384-path limit, because several file managers open *one window per item*: the blast radius of a mis-click is measured in windows a person closes by hand, not in bytes.

**The handoff is fire-and-forget.** `SystemProperties::show` returning `Ok` means the platform accepted the request — never that a window is on screen. Helm does not own, track, position, raise or close that window, and reads, stats or mutates nothing while asking. The platform port carries only exact absolute OS paths, validated for NUL and dot segments and converted to URIs by GIO rather than by string concatenation.

**Not owning the window is not the same as withholding activation.** The request also carries an activation token — the freedesktop `StartupId`, an X11 startup-notification id or a Wayland `xdg-activation-v1` token — and passing an empty one is a positive claim that *nobody asked*, which is why desktops deliberately opened the dialog behind Helm and left it unfocused. Helm shipped it empty at first, and the dialog was effectively unusable: people had to minimise Helm to find it. The token is minted in the **desktop shell**, by `apps/helm-desktop/src/activation.rs`, because `helm-platform` has no toolkit, no window and no display connection and deliberately keeps none; the port only carries what its caller supplies, and a token that cannot be minted degrades to none rather than failing the handoff. Its timestamp is the **X server's own clock** (`gdk_x11_get_server_time`), read at the moment of the request. A wall-clock value also "works", because Unix milliseconds outrank every server time — but that is focus stealing: it would win the race minutes later, after the person had moved to another window, and it poisons the file manager's own clock for every later launch. Helm supplies the token and stops there; placement and the final focus decision stay with the desktop.

**Availability is a runtime check, not a compile-time assumption** — `SystemProperties::support()`, answered by asking the live system: the session bus for an `org.freedesktop.FileManager1` owner or activatable name, `GetShellWindow()` for a running Windows shell, a harmless Apple Event for Finder. Every call is bounded off the UI thread (Linux probe guard 5 s — two bus questions at 2 s plus 1 s grace; show guard 9 s).

**Only a caller holding no UI lock probes.** `Query::PropertiesRoute` carries `#[serde(default)] probe_support: bool`. `helm-cli` sets it, because a scripted headless session holds no lock and "which route would this machine take" is exactly its question. The desktop leaves it `false`: that query is answered under the shell's one workspace mutex, so probing there would park navigation and the panel poll behind a 5-second native call. The desktop learns an absent route from the *handoff*, which runs on a blocking worker off the lock and returns the platform's own reason into the same fallback dialog the decision would have named.

**A fallback is always explained.** Every reason begins with one shared sentence — `System dialog unavailable for these files` — followed by the specific cause, and the desktop prints it inside the dialog it opened instead. Substituting Helm's dialog silently would teach people that Properties means Helm's Properties, which is exactly the expectation this change reverses.

## Alternatives considered

- **Keep only Helm's dialog and grow it.** Reimplements per-platform security, sharing and shell-extension tabs Helm cannot see, forever, worse.
- **Replace Helm's dialog with the system one.** Leaves archive members, remote entries and file-manager-less seats with no Properties at all, and makes the desktop's answer depend on a native call it cannot always make.
- **Split a mixed set — system window for the local files, Helm's for the rest.** Two windows from one keystroke, describing different subsets of one selection, with no honest way to say which is which. Rejected as a correctness question, not a taste one.
- **Probe availability inside the route decision for every caller.** Simpler API, but it puts a bounded native call under the shell's workspace mutex; the observable cost is a frozen pane. Rejected in review; hence `probe_support`.
- **Own the system window** (track it, close it with Helm, place it beside the pane). No platform exposes the handle for `ShowItemProperties` / `SHObjectProperties` / Finder's Get Info. Any such promise would be a guess.
- **Decide the route in the desktop shell.** Would give Helm two definitions of "the chosen set", diverging from clipboard and drag, and would leave `helm-cli` unable to prove the decision headlessly.

## Consequences

### Positive

Properties matches what people expect from their desktop, including the tabs Helm will never implement. The decision is core-owned, so `helm-cli` proves it headlessly with no desktop session (`query properties-route <pane>`), and the product loop asserts the route and its reason rather than an exit code. No new third-party crate: the Windows crates were already in `Cargo.lock` from the drag work.

### Negative

The reachable answer now varies by machine — the same selection routes differently on a seat with no file manager. Availability costs a bounded native call somewhere, and the design pushes it onto the handoff for the desktop, so the desktop discovers an absent route only after trying. Windows and macOS have **no runtime verification**: both adapters compile and are unit-tested, and only the Linux route has been run against a real desktop (Nemo, via `org.freedesktop.FileManager1`, with a filename containing a space, `&` and a non-ASCII character).

### Neutral

Minting happens on the UI thread (GDK may not be touched from anywhere else) and is collected on the same blocking worker that makes the native call, bounded at 2 s, so neither wait lands on the UI thread. On Wayland the token comes from the same GDK launch context, which asks the compositor for an `xdg-activation-v1` token; a compositor without that protocol yields none and Helm hands over nothing rather than a made-up id. Windows and macOS take no token at all — `SHObjectProperties` shows the sheet on the calling desktop and Finder's script `activate`s Finder itself — so the parameter is accepted and unused there.

macOS drives Finder through `osascript`, so the first `support()` call may raise the system Automation prompt; an unanswered prompt reports unavailable and Helm falls back. Helm's own dialog remains the shipped ADR-0096 one, unchanged apart from showing the reason. The change inherits finding **F89**: after a `Ctrl+F` filter the cursor can resolve to an entry the filtered view hides, so Properties can describe a file that is not on screen — shared with `F3`, rename and delete, and deliberately not fixed inside one command.

## References

- [Change proposal](../../openspec/changes/archive/2026-09-06-system-file-properties/proposal.md)
- [freedesktop `org.freedesktop.FileManager1`](https://www.freedesktop.org/wiki/Specifications/file-manager-interface/)
- [`SHObjectProperties`](https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shobjectproperties)
- [Apple Events and the Automation privacy prompt](https://developer.apple.com/documentation/security/updating_mac_software_to_use_the_automation_permission)
