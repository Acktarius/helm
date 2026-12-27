## Context

The motivation is in proposal.md (Why). The dependencies are archived and synced: `2026-10-07-workspace-favorites-navigation`, `2026-10-11-workspace-tui-redesign` and `2026-10-16-copy-move-dialog`. The reconciliation below records their shipped contracts and the extensions still needed here.

- **8b `workspace-favorites-navigation`** provides:
  - stable favorite IDs and one-level groups;
  - paged `Query::Hotlist`;
  - the combined folder query, with direct-before-fuzzy ranking, a 1,024-byte query limit and 50/200 windows;
  - **pick-only resolution** (task 5.6), which returns a typed destination without touching panes, history, recents or connections;
  - durable remote favorites (saved-connection ID plus a relative folder);
  - the Favorites & folders picker, with its Open menu and scoped binding metadata.
- **`copy-move-dialog`** provides:
  - the `transfer-request` capability: F5/F6 open a pre-flight dialog whose destination is one editable full path. The path's shape decides between rename and into-directory, and the dialog states which interpretation applies before confirmation;
  - a side-effect-free destination validation query;
  - the rule that direct-manipulation routes (drag and drop) keep submitting without the dialog.

What exists in code today:

- **Source capture.** `Query::ExportFiles` freezes a pane's chosen set (the selection, otherwise the fallback row or cursor) into explicit `FileExport` entries. It refuses stale `source_id`/generation, does no metadata I/O, and is bounded by `MAX_FILE_HANDOFF_ENTRIES` = 16,384 and `MAX_FILE_HANDOFF_BYTES` = 8 MiB.
- **Drag and drop has two lanes in `main.tsx`:**
  - `PointerDrag` starts a native OS drag for Local, System and Network rows through `NativeDragController`, and otherwise runs an internal gesture through `createDragDropOrchestrator`, which calls `coreCommands.transfer`.
  - Native events (`over`/`drop`/`leave`/`end`/`error` with window coordinates, `withinHelm`, `shift`/`ctrl` and `paths` on drop) come from `drag_drop/{linux,portable}.rs`.
  - `nativeDropTarget` hit-tests `.pane[data-side]` with `elementFromPoint`, and a native drop calls `ImportFiles`. External drops are always Copy (`move = withinHelm && shift && !ctrl`).
  - GTK completes the drop with `drag_finish(accepted, del = false, …)`. A drop over the toolbar resolves to no target today.
- **Toolbar.** The toolbar Favorites control (`toolbar-hotlist-go`, star, `hotlist.go`) opens today's list picker.
- **Test harness.** The Linux harness drives real GTK drags with XTest (`e2e/helpers/nativeInput.ts`, `nativePointer.py`) and a foreign GTK source (`e2e_drag_source`). A gesture is `begin` → `over` → `drop`/`end` at one target point. Windows OLE and macOS drag code has no automated harness.
- **TUI.** Order 9 shipped the terminal favorites picker. `copy-move-dialog` also shipped an editable terminal transfer request in `apps/helm-tui/src/transfer_request.rs`; F5/F6 prepare it before any job exists. Favorite suggestions in task 8.2 therefore apply.

### Dependency reconciliation (2026-10-27, task 1.1)

All three named archive directories exist and their task files contain no unchecked tasks. The synced main specs were opened directly: `openspec/specs/folder-navigation/spec.md` contains full-collection bounded search and pick-only resolution; `openspec/specs/transfer-request/spec.md` contains editable confirmation, interpretation, refusal and direct-drop requirements; `openspec/specs/helm-tui/spec.md` contains the shared terminal favorites picker and recovery requirements. Archive status establishes the dependency baseline; the source gaps below remain work for this change.

**Folder search and pick-only resolution.** `crates/helm-api/src/favorites.rs` defines `FolderSearchArgs { text, source, offset, len, expected_revision }` with defaults empty text, `All`, 0, 50 and `None`. Sources are `all`, `favorites`, `recent` and `open_tabs`. `Query::FolderSearch` dispatches to `Workspace::folder_search` in `workspace/folders.rs`: maximum 200 rows, 1,024 UTF-8 query bytes, whole-collection ranking before paging, and fuzzy fallback only when no direct match exists. `FolderSearchWindow` carries `revision`, `store_revision`, `offset`, `total`, `more`, echoed text/source, rows, quick keys, diagnostics and bindings. An expected-revision mismatch is `FavoriteConflict`; query/window limits are `FavoriteLimit { field, max }`. There is no destination mode, path-input marker or explicit query-generation field yet. Search also calls `record_successful_folder_visits`; the new destination observation must avoid that mutation to meet its unchanged-recents requirement.

Pick-only is the registered `Command::Execute { id: "folders.resolve", args: FolderResolveArgs }`, not a dedicated query variant. `dispatch.rs` calls `Workspace::resolve_folder_destination` in `workspace/folder_navigation.rs` and returns `QueryResult::FolderDestination(ResolvedFolderDestination { target, path, source })`. Arguments choose exactly one `favorite_id`, typed `target`, or explicit `path`, plus source and optional captured `FolderOpenContext`. A folder result is passed as its typed target/favorite ID; the resolver does not accept a search-result ID/revision token. Relative paths validate `context.source` through `captured_folder_index`; ordinary search words are not explicit paths. `is_explicit_folder_path` is the existing parser classification seam. The result contains durable `FavoriteTarget::SavedConnection { connection_id, relative_path }` even when disconnected; it does not contain editable mounted text or destination availability. Resolution performs no provider I/O, connection admission or recent observation.

Existing typed errors come through `CoreError`/`ApiErrorKind` (`crates/helm-core/src/error.rs`): `FavoriteNotFound`, `FavoriteValidation { field }`, `FavoriteLimit { field, max }`, `FolderTargetStale`, and `ConnectionsIdNotFound` for a missing saved connection. Store failures retain `HotlistSyntax`, `HotlistUnsupportedVersion` and `HotlistIo`; generic argument decoding retains `InvalidArguments`, and dispatch without a workspace returns `NoWorkspace`. Unresolved legacy targets currently fail validation rather than returning repair availability. Search rows expose only `FolderAvailability::{Ready, ConnectionRequired, Repair { reason }}`. The new destination availability must distinguish not-connected identity/label, repair, nonrepresentable text and unsupported targets without relabeling successful durable pick-only resolution as connection failure.

`workspace/folder_remotes.rs` already provides `cached_saved_folder_connection`, `cached_folder_availability` and `mounted_saved_folder`. The latter maps cached saved endpoint identity to registered SFTP runtime locations or cached SMB drives and refuses ambiguous matching mounts. It is not an existing mount table keyed directly by saved ID; reuse this cache-only mapping and preserve its ambiguity refusal. Display URLs from `folder_target_display` are not editable transfer destinations: transfer validation parses logical mounted paths, so the new resolver must return exact mounted path text with a trailing platform separator.

**Scoped bindings.** `FolderSearchWindow.bindings` is `FolderPickerBindings { open, new_tab, other, quick_key_modifier }`, defaulting to Enter, Ctrl+Enter, Alt+Enter and Alt. `Workspace::folder_search` currently returns `FolderPickerBindings::default()`. It has no Copy/Move fields or configurable scoped-binding resolution. The desktop consumes this metadata in its picker presentation; terminal `favorites.rs::ACTION_HINT` and `app.rs::handle_favorites_key` currently hardcode terminal-safe Ctrl+N/Ctrl+O/Ctrl+E/Ctrl+1/Ctrl+I and F2. Thus live rebindings, transfer-action metadata, conflict auditing and terminal metadata consumption must be implemented here; they are not supplied by the shipped predecessor.

**Transfer capture, validation and submission.** `crates/helm-api/src/lib.rs` exposes `Query::PrepareTransfer { operation }`, `Query::ValidateTransfer { capture, destination }`, `Query::ReleaseTransfer { capture }` and `Command::ConfirmTransfer { capture, destination, interpretation }`. Preparation returns `TransferDraft { capture, operation, count, total_bytes, destination }`. The opaque workspace-owned capture already retains raw source VPaths, listed kind/size and chosen scope (`workspace/transfer.rs::Capture`); no source vector crosses confirmation today. `prepare_transfer` captures the active pane and defaults the destination from the other pane. It cannot prepare an inactive invoking pane or external dropped entries.

Validation returns `TransferValidation { capture, destination, interpretation, resolved_destination, refusal }`. Refusals are `InterpretationChanged`, `StaleCapture`, `Busy`, `InvalidPath`, `Unavailable`, `MissingDirectory`, `NotDirectory`, `UnsupportedDirectoryAlias`, `ReadOnly`, `UnsupportedSource`, `SameSource`, `Descendant` and `IdentityUnavailable`. Validation may perform read-only provider/native work; it is separate from the cache-only folder observations. Lock-owning callers use `prepare_transfer_validation` -> `PreparedTransferValidation::perform` off-lock -> `finish_transfer_validation`/`finish_transfer_confirmation`, with one outstanding provider probe per workspace. Confirmation probes afresh, checks the displayed Directory/ExactPath interpretation and returns `TransferConfirmation { validation, job }`; refusal has no job and retains the editable request. It submits existing Copy/Move/CopyTo/MoveTo jobs with both `ConflictPolicy::Ask` and `ErrorPolicy::Ask`, records operation reconciliation and consumes the accepted capture. Those policies and undo path must remain shared.

There is a substantive source-lifetime mismatch: `transfer_current` rechecks `capture_chosen_scope() == capture.scope` and mount-routing revision throughout validation/confirmation. A later selection, listing or active-pane change can therefore refuse the existing capture. F1 requires a recorded set to survive later listing/selection changes and to support inactive-pane and external sources. Task 1.3 must freeze an explicit recorded-source preparation/capture distinction, then task 3.2 must validate and confirm its retained entries without substituting current selection. Merely adding entries to `ConfirmTransfer` would not provide an editable validation/summary capture. Preserve F5/F6's existing chosen-scope fences. [ADR-0123](../../../../docs/adr/0123-core-owns-confirmed-transfer-intents.md) records those fences and the direct-drop rule; this extension needs an explicit amendment/decision at archive judgment rather than an unnoticed relaxation.

`Query::ExportFiles` already addresses pane/tab/source-ID/generation/fallback-index and works for an inactive pane's active tab (`workspace/interchange.rs::export_files`). It refuses stale rendered identities and non-UTF-8 exports without metadata I/O. Its `FileExportEntry { name, path, os_path }` contains exact VPath text but no listed kind or size; preparing recorded summary/kind checks must use the captured row seam rather than inventing metadata or probing providers. Existing handoff limits are 16,384 entries and 8 MiB of encoded payload, refused before retaining excessive data. F5/F6 preparation currently has its own capture and is not subject to that handoff limit.

**Production consumers and terminal applicability.** Desktop `frontend/src/transferRequest.ts::TransferRequests` calls Prepare/Validate/Confirm/Release; `src/bridge.rs` runs prepared validation/confirmation outside its workspace lock. TUI `transfer_request.rs::{open_transfer,start_transfer_probe,poll_transfer,handle_transfer_key}` uses the same prepared core seam, has cursor-aware insertion/deletion and Ctrl+U for its editable destination, and performs fresh confirmation on Enter. Task 8.2 is required, not N/A. `dismiss_transfer` currently returns to Normal, so picker suspension/return must be added. TUI favorites runtime callers are `app.rs::{query_folder_search,handle_favorites_key,activate_favorite}` and `favorites.rs::FavoritesPicker`; desktop search/activation is `overlays/folderPicker.ts::FolderPickerController`. Headless `helm-cli workspace` query-api/command routes reach core dispatch, which owns FolderSearch, folders.resolve, PrepareTransfer, ValidateTransfer and ConfirmTransfer; preserve those real entry points for the product loop.

The synced direct-drop requirement is now present and still unqualified. Task 1.2 must add its MODIFIED narrowing for visible pane targets before favorite-drop confirmation is implemented. No production behavior or API shape is changed by this reconciliation; task 1.3 owns the new frozen shapes.

**Literal destination validation.** The shipped `workspace/transfer.rs::parse_destination` accepts absolute slash-rooted paths and native absolute Windows drive paths. A bare word such as `archive` or `report-v2.docx` is `InvalidPath`; F1 does not add relative transfer paths. Enter without a highlighted suggestion preserves that literal text and the existing validation result. Native acceptance for bare text must prove that no favorite is substituted, the validation refusal remains visible and no job or filesystem change occurs. Successful rename-on-copy still uses an edited full destination path. Component tests that supply a valid mocked response for a bare string prove literal input forwarding, not a new core path grammar.

### Frozen additive contracts (2026-10-27, task 1.3)

**Bounded drop-menu observations (2026-10-28, task 11.2).** The measured release menu took 208–372 ms for warm populated rendered pages against the unchanged 100 ms budget: one `Hotlist` bridge query followed by 50 per-entry resolution queries in four workers. Extend the transport-only `HotlistEntry` with `#[serde(default)] destination: Option<FolderTransferDestination>`. Core fills `Some(cached_transfer_destination(&record.target))` only for entries emitted in the requested page. `FavoriteRecord`, the persisted store schema/version, settings and examples do not change. Existing Hotlist filtering, saved order, groups, 200-row maximum and store-revision conflict rules stay intact; the drop menu still requests 50 rows. Availability is a current cache observation from the same workspace lock as its page, with no provider, metadata, listing, store or network I/O. Ordinary Hotlist consumers may ignore the additive data.

The drop controller makes the page usable directly from that one response, with no per-entry queries. Its existing invocation epoch rejects late pages after cancellation or replacement. Legacy JSON without the field decodes as `None`; the paired new shell refuses that row with an actionable message requiring the matching core rather than starting a fallback query cascade. Older readers ignore the additive field. Cached availability is only hover feedback: actual drop still resolves the current stable favorite ID and the transfer request validates afresh. Source capture and the non-deleting native handshake remain unchanged. This preserves the v2 compatibility policy and needs a current paired core/shell for destination-capable menus. Algorithmic call-count and zero-I/O regressions protect the seam; the actual native benchmark must be repeated before the 100 ms budget can be called passed.

**Prepare during the mandatory dwell (2026-10-28, task 11.2).** On the first control hover of a continuous boundary, schedule the existing 600 ms spring timer, then start exactly one private `Hotlist { offset: 0, len: 50 }` observation and map at most 50 returned rows. Repeated motion within that boundary starts no additional query. Neither the prepared page nor its failure publishes state, menu DOM or entry feedback before the timer fires; the existing Hold-to-open feedback is unchanged. At spring time the ordinary load path consumes the prepared promise. A slow result shows the ordinary loading menu only after 600 ms, without another query. Leaving before opening, finishing, cancellation or a replacement gesture drops the private page/promise and advances its ownership epoch; reentry starts a fresh full dwell and query. An already-issued pure RPC cannot be aborted, but its abandoned result/error has no visible effect. Nothing is retained across boundaries, and later page scrolling keeps its existing bounded query/revision behavior.

This is an advisory snapshot at the core query's time, observed during the nominal 600 ms dwell; timer scheduling delays can make it older at first reveal. The controller epoch fences ownership only; the Hotlist revision fences store changes during pagination and does not encode remote connection/mount generations. No current-at-600-ms guarantee or new invalidation feed is introduced. Favorites and connections can change during the dwell or afterward: actual drop must still resolve the current stable ID and confirmation must validate afresh before any write. Preparation is cache-only and creates no navigation, provider/network/listing/store I/O, source capture or job. Native measurement must retain the original spring-fired to all-50-usable plus two-RAF endpoint, sample counts and budgets, while separately reporting request timing, preparation duration/lead and the mandatory 600 ms dwell.

These are implementation contracts, grounded in the source paths in the reconciliation above; they take precedence over the earlier proposal sketches below. They extend the shipped API; they do not replace pick-only `folders.resolve`, ordinary `PrepareTransfer`, direct pane drops, or their safety rules. Public structs/enums below live in `helm-api`; new structs reject unknown fields, enums use `#[serde(tag = "kind", rename_all = "snake_case")]`, and optional additions to existing structs default when decoding older payloads. Existing externally tagged `Query`/`QueryResult` conventions remain unchanged.

**Destination search.** Extend `FolderSearchArgs` with `mode: FolderSearchMode` (default `Browse`) and `generation: u64` (default 0). `FolderSearchMode` is the string enum `Browse | Destination` (`browse`/`destination`). Extend `FolderSearchWindow` with echoed `mode`, `generation` and `path_input: bool`; extend `FolderSearchRow` with `destination: Option<FolderTransferDestination>` (None in Browse). Existing `FolderAvailability` stays unchanged for navigation consumers. Destination callers send `source: Favorites`, `len: 20`, their current field generation, and optional `expected_revision`; other sources in Destination are `FavoriteValidation { field: "source" }`, not silently rewritten. The existing default length 50 remains correct for Browse; callers must explicitly request at most 20 for Destination.

`Workspace::folder_search` branches before `record_successful_folder_visits` for Destination: favorites across all groups only, existing direct-ranking helpers only, no fuzzy branch, rank the entire collection before slicing. Empty/whitespace text returns no suggestions; `is_explicit_folder_path(text.trim())` returns no rows with `path_input: true` (including remote-address syntax). Other empty results have `path_input: false`. Preserve `offset`, `total`, `more`, `text`, `source`, diagnostics and store revision. Enforce 1,024 UTF-8 query bytes and 20 rows before allocating candidates/window storage. Use `FavoriteLimit { field: "query", max: 1024 }` / `{ field: "window", max: 20 }`; retain Browse's 200-row limit.

The destination revision hashes the favorite store revision, query text/source/mode and cached connection/mount identity including `mounts.routing_revision()`; it does not depend on observing recent visits. Generation is caller-owned, echoed unchanged and excluded from the revision. An expected-revision mismatch remains `FavoriteConflict`. Each field/controller increments generation on every edit, dismissal, capture replacement and fresh invocation, and accepts a reply only when generation, echoed text, mode and owning transfer capture still match. There is no workspace generation registry or new asynchronous worker for these synchronous observations.

**Destination resolution.** Add these exact shapes:

```rust
pub enum FolderDestinationInput {
    Favorite { id: String },
    SearchResult { id: String, query: FolderSearchArgs, revision: String },
    Target { target: FavoriteTarget, source: FolderSearchSource },
    Path { text: String },
}
pub struct FolderDestinationArgs {
    pub input: FolderDestinationInput,
    pub context: Option<FolderOpenContext>,
    pub generation: u64,
}
pub enum FolderDestinationAvailability {
    Available,
    NotConnected { connection_id: String, label: String },
    NeedsRepair { reason: String },
    NotRepresentable,
    Unsupported { reason: String },
}
pub struct FolderTransferDestination {
    pub target: FavoriteTarget,
    pub display: String,
    pub editable_text: Option<String>,
    pub availability: FolderDestinationAvailability,
}
pub struct FolderDestinationResolution {
    pub generation: u64,
    pub favorite_id: Option<String>,
    pub result_id: Option<String>,
    pub destination: FolderTransferDestination,
}
Query::ResolveTransferDestination { query: FolderDestinationArgs }
QueryResult::TransferDestination(FolderDestinationResolution)
Workspace::resolve_transfer_destination(&self, args: FolderDestinationArgs)
    -> Result<FolderDestinationResolution>
```

`Favorite` looks up the current stable ID (`FavoriteNotFound` for an unknown ID). `SearchResult` accepts either Browse or Destination results: recompute the query's current revision without observing visits, require both the supplied revision and any `query.expected_revision` to agree, then locate `id` in that query's complete ranked candidates, independent of its page. A changed revision or missing result is `FolderTargetStale`; do not accept a caller-supplied replacement target. This requires extracting the cached candidate/revision calculation from `folder_search`; ordinary Browse can retain its existing visit observation before using it. `Target` supports already typed picker/explicit-folder clients without pretending to carry a stale-result guarantee. `Path` reuses explicit classification, normalization and captured-context checks from `parse_folder_path`; relative local paths require valid `context.source`. Echo the outer generation; a SearchResult query's generation must equal it, otherwise `FolderTargetStale`. Resolution does not retain result tokens or mutate workspace state.

Every result retains its durable typed target and display even when unavailable. `editable_text` is Some **only** for Available. Local text must encode the original native path losslessly; no display replacement characters, home shortening, URI spelling or percent decoding into editable text. Append exactly one platform separator unless already present, including roots. Refuse control characters or text exceeding the transfer parser's 1,024-byte bound as NotRepresentable. Prove the text round-trips through the same pure parser used by transfer validation to the exact VPath; do not merely compare display strings.

For a saved remote, first require `cached_saved_folder_connection(connection_id)`, then reuse `mounted_saved_folder(saved, relative_path)`. Missing saved identity and UnresolvedLegacy return NeedsRepair, no matching *currently registered* mount returns NotConnected with the saved ID/nickname, and the helper's ambiguous-mount refusal becomes NeedsRepair with its reason. Never reconstruct a mount from an old saved spelling or cached disconnected record. A current mount produces its logical mounted VPath, encoded as transfer-parser-accepted absolute text plus separator. On Windows, a logical mount without a drive remains slash-rooted; do not project it into an unrelated host-native path or pass an `sftp://` display URL to `parse_destination`. For an explicit mounted native/logical path, recover its cached durable remote target before applying local-target restrictions, so a projected remote mount is not rejected as a fake Local target. Routes without a supported durable target (for example archive folders) return Unsupported. The same cache-only helper populates destination search rows and the drop-menu availability records.

Dispatch requires a workspace for both observations (`NoWorkspace`). Existing argument decoding, `FavoriteValidation { field }`, `FavoriteLimit`, `FolderTargetStale`, `FavoriteNotFound`, and `HotlistSyntax`/`HotlistUnsupportedVersion`/`HotlistIo` remain typed errors; availability is successful data, not a connection error. Neither observation calls provider methods, store refresh/load/write, folder workers, connection admission or recent observation. Store diagnostics/failures already held by the workspace keep their existing typed reporting; observations do not refresh the store to manufacture freshness.

**Recorded preparation and confirmation authority.** `ConfirmTransfer { capture, destination, interpretation }` already carries the authoritative recorded set through its opaque core-owned capture. **Add no recorded-source field to confirmation.** Add a separate preparation query and use the existing draft/result, validation, release and confirmation surfaces:

```rust
pub enum RecordedTransferSource {
    Pane { source: FileSource },
    Retained { capture: u64 },
    External { paths: Vec<String> },
}
pub enum TransferSourceOrigin { Pane { pane: PaneSide }, Dropped }
// Add to TransferDraft: pub origin: TransferSourceOrigin
Query::PrepareRecordedTransfer {
    operation: TransferOperation,
    source: RecordedTransferSource,
    destination: String,
}
Workspace::prepare_recorded_transfer(
    &mut self, operation: TransferOperation,
    source: RecordedTransferSource, destination: String,
) -> Result<TransferDraft>
// QueryResult::TransferDraft, ValidateTransfer, ReleaseTransfer,
// ConfirmTransfer and TransferConfirmation are reused unchanged.
```

Pane recording uses the addressed `FileSource` (including inactive pane) and the **same bounded export/row snapshot** behind `Query::ExportFiles`: chosen set first, fallback row/cursor otherwise, exact VPaths, and listed directory/symlink/size facts under the same listing identity/lock. Share the capture helper rather than doing ExportFiles followed by an independently raced row lookup. Returned `FileExportEntry` values remain `{ name, path, os_path }`; do not accept wire exports as authority or invent kind/size fields. Pointer provider drags record at drop. Native `drag_prepare` records at drag start, alongside its existing native export, retains the opaque transfer token in `drag_drop.rs::Source`, and keeps only OS paths needed by the OS drag plus that token; the frontend does not retain a second VPath vector. At a favorite drop use Retained to attach the selected destination and final Copy/Move operation without rereading the listing or allocating another source vector. Expose the token on that drag's event/bridge handoff, bound to the native drag ID; `withinHelm` or echoed native paths alone do not confer retained-capture authority.

An empty destination is allowed **only as a capture-only preparation**, for native drag start. It cannot pass validation or open a dialog. At an available favorite drop, Retained returns the draft with the resolved editable destination, operation, original count/bytes and origin. All other destination routes prepare with that text immediately. A nonempty preparation destination must satisfy the same text bounds/control-character checks as validation; preparation does not probe existence, validate Directory/ExactPath meaning or enqueue anything. UI opens only after a successful populated draft, displaying Copy/Move, left/right pane or dropped items, count and known bytes/Unknown. External always forces Copy, regardless of requested operation/modifiers.

Internally replace `Capture.scope` with `CaptureMode::Scoped(ChosenScope) | Recorded` and retain its raw VPaths, source facts, origin and routing revision. Ordinary `prepare_transfer` creates Scoped; preserve its current chosen-scope and routing checks and unrestricted F5/F6 capture size. Recorded is an explicit destination-route exception: `transfer_current` checks owned capture identity, input/probe revision, routing revision and the existing admission/confirmation fences, but does **not** compare current selection, listing generation, active tab or pane. Those identities are checked once while recording, before any dialog. Do not remove common routing, ownership, fresh-probe, interpretation, read/write/capability, same-source, alias/containment or positive-storage-identity refusals.

**Recorded kind safety reconciliation (KF3).** Captured paths and the displayed count/size summary remain immutable, but a listed file can become a directory before confirmation. Recorded containment therefore treats every source as a possible directory when comparing logical paths and native paths composed from proven parents. This adds no per-source metadata or canonicalization loop to the common shared-namespace/native-parent path. Only when namespaces differ and either native parent proof is unavailable does directory storage safety need fresh kind metadata for each Recorded source, acquired in the existing off-lock probe and reused rather than read twice. Actual files can still transfer between local and remote providers; a current directory or unresolved kind cannot bypass the positive storage-identity refusal. Directory symlinks keep the existing unsupported-source refusal. A fresh typed NotFound for the final leaf establishes that no directory is present and permits only that directory-kind identity exemption, for pane and external recordings alike; the retained source reaches the job's normal Error Ask outcome. Source/receiving parents, capabilities, routing and conservative containment checks remain required. Permission/unavailable errors and unresolved symlinks are not absence. This exceptional work is bounded by the existing 16,384-entry/8 MiB capture contract, with no additional source-count cap. Tests count one necessary kind read per uncertain source and zero leaf reads across three probes of 2,000 sources in a shared namespace; Scoped F5/F6's existing shared-folder work bound remains unchanged.

Keep one capture per workspace. New Pane/External recording refuses `TransferCaptureBusy` while a capture already exists; Retained must identify that workspace's live Recorded capture or returns `ContextScopeStale`. A private `recorded_prepared: bool` is false only for capture-only preparation; attaching a nonempty destination sets it true, and another Retained preparation refuses Busy. Retained updates destination/operation and invalidates older probe/input revisions; share the immutable source allocation with `Arc<[Source]>` so that update does not copy the source vector. Native drag failure, cancellation, unavailable target and a direct pane drop release its unused recorded token; favorite-drop acceptance hands ownership to the request and drag-end must not release it. Request cancel releases; successful confirmation consumes once. Starting a native drag cannot replace an ordinary open F5/F6 capture. Frontend opening/open gates coalesce repeated activation; no repeated activation may reprepare/replace the owned request. A stale release must never release a newer capture.

External recording checks the entry bound before collecting, then charges UTF-8/JSON-escaped path bytes and envelope against the existing conservative 8 MiB handoff accounting **before retaining each path**. Reuse `import_files_request`'s pure native input rules: absolute path, no URL/NUL/dot traversal, VPath conversion, native-provider projection and exact inverse mapping; no provider metadata calls or existence checks. Keep raw VPaths in core, sort/deduplicate before freezing the displayed count, and never truncate. New preparation errors are `CoreError`/`ApiErrorKind::TransferCaptureLimit { field: String, max: u64 }` (`entries` = 16,384 or `bytes` = 8,388,608, actionable message names ordinary F5/F6), `TransferCaptureBusy`, and `TransferSourceInvalid { reason: String }`; empty/synthetic/non-file sources retain `NothingChosen`, stale pane identity is `ContextScopeStale`. Normalize export-helper limit/stale failures into those typed preparation errors rather than relying on an interchange message string. NoWorkspace applies to preparation too.

External sources have **unknown** listed kind/size: store optional source facts and return `total_bytes: None`. Required kind/alias/containment evidence is acquired only in `PreparedTransferValidation::perform` off-lock, with the existing single-probe permit. Unknown is never asserted to be a file; absent kind evidence is conservatively treated as potentially directory for safety checks. For Recorded sources, NotFound of a source leaf after capture is not a new selection or a silently removed entry: retain it for the job's normal per-item failure decision. This requires the recorded-only missing-leaf handling in validation; preserve positive parent/storage evidence and all other safety refusals, and leave Scoped F5/F6 behavior unchanged. A source metadata error other than NotFound remains a typed validation refusal. The separate dropped-folder Add route uses retained listed kind for Helm and exactly one metadata read off-lock for an external candidate; it must not put that read into recording/search/resolution.

**Scoped-binding compatibility boundary.** Task 6.2 adds `copy_here` and `move_here` to `FolderPickerBindings` as `Option<String>` (default Some("F5") / Some("F6"), None means unbound). Scoped action IDs are `folders.copy_here` and `folders.move_here`; shared metadata must resolve them for the picker and expose the same live chords to desktop menu/help and terminal. Reuse existing `UserOverrides` binding/unbind documents, `Binding`/`Chord`, composition and conflict audit; no setting, new store or persisted schema field. These IDs must be classified as picker-only so their override entries are excluded from the workspace resolver, including prefix/displacement checks; apply those entries over the picker defaults in its scoped resolver. An explicit user binding to either action replaces its default in that scope, and masks remove scoped defaults. Audit against all picker actions and reserved editing/navigation/Escape chords, including prefixes; visible actions survive an unbound/conflicting shortcut. Existing global `file.copy`/`file.move` F5/F6 remain unchanged. Desktop consumes F5 before the webview default; terminal uses the same returned transfer-action metadata rather than hardcoded hints. This filtering/composition is new work, not an assumed shipped seam; keymap loading for these scopes must use already supplied in-memory layers, not read stores during destination observation.

**Task 6.2 composition semantics.** Scope is derived from those two typed action IDs. The existing `[[binding]]` grammar may contain both a global row and a picker row for the same chord; loading, mutation and saving retain both without a new persisted field or version. Picker rebinding replaces that action's previous scoped binding and suppresses its shipped default. It does not alter a global row or clear an unrelated global mask. Unqualified `[[unbind]]` masks remove lower/default bindings in both scopes, then explicit picker bindings layer above those masks. Thus an explicit picker binding at globally masked F5 works inside the picker while global F5 remains masked, including after restart. Existing global binding-plus-mask normalization is unchanged.

`UnbindKey` remains an unqualified **chord** operation: it removes explicit rows at that chord in both scopes and writes the mask. Removing a rebound Copy-here override at Ctrl+Shift+C can therefore restore its unmasked shipped F5 default. It does not write an additional F5 mask or create an action-specific tombstone. Resetting a chord removes its overrides/mask and restores lower layers; reset-all removes the override document. Scoped prefix and reserved-input collisions are refused before persistence. Hand-edited malformed scoped documents follow the existing skipped-user-layer policy.

`Query::FolderPickerBindings` returns the workspace's hydrated, cached metadata without touching the favorites store, settings files or providers. `FolderSearch` uses the same owner; terminal variants project their navigation hints there too. Desktop Keyboard Help loads this metadata separately, while `Query::Commands` stays exactly the global Registry enumeration. Picker actions are never global Execute handlers or palette entries. The open desktop picker refreshes the metadata when the shell refreshes its command registry after a keymap edit.

CLI workspace startup resolves the existing default user store and shares it between global composition and workspace attachment, including the hang-list variant. It retains the existing recovery for malformed/missing layers and default-path failures. Successful keymap mutation directives refresh the CLI context from its attached stores; observation directives do not recompose. No CLI grammar or persisted configuration field is added. Dedicated `keymap` helpers retain their explicit custom-store paths.

**Owners and follow-through.** Core dispatch owns FolderSearch/ResolveTransferDestination/PrepareRecordedTransfer and existing ConfirmTransfer; desktop `TransferRequests`, folder-picker actions and native/pointer drop controllers and TUI `open_transfer`/favorites actions consume them. `helm-cli workspace query-api` and `command` prove preparation leaves the queue empty and confirmation transfers the frozen bytes. TUI's existing editable destination makes suggestions mandatory. API snapshot/generated TypeScript and exhaustive CLI/TUI/desktop matches must include the additions. At archive judgment amend/supersede ADR-0123 explicitly for Recorded scope lifetime and favorite-drop confirmation, retaining ordinary F5/F6 fences and direct visible-pane drops. This is a docs-only freeze: no production behavior, snapshot, test result or product-loop completion is claimed here.

## Goals / Non-Goals

### Dropped-folder Add integration (task 3.3)

`Query::PrepareDroppedFavorite { source: RecordedTransferSource, intent: String }` returns
`QueryResult::DroppedFavoriteDraft { token, name, saved_id, target, connection }`.
This draft has no invented pane identity. `ReleaseDroppedFavorite { token }`
cancels a returned offer; `CancelDroppedFavorite { intent }` cancels in-flight
inspection using a caller-known fresh intent (1–128 bytes, no control characters).
Stale releases/cancellations cannot cancel a newer owner. Exactly one pending dropped-folder owner exists independently of the
transfer capture. Pane input uses the same bounded listed-row capture as export;
Retained borrows one live recorded source with listed folder facts without
attaching, replacing or releasing the transfer. External input passes existing
handoff bounds and exact native inverse validation, then one metadata read in
`PreparedDroppedFavorite::perform`, outside the workspace lock. Finishing rejects
cancelled ownership and changed routing before an offer can appear.

Explicit Save is ordinary `hotlist.add` with optional `dropped_folder: token` and,
only after the existing shared save-connection flow, `saved_connection_id`.
The token owns the classified path, captured favorite revision and durable draft.
Save revalidates routing and connection identity, then uses the existing
`prepare_hotlist_add` / `FavoriteWrite::perform` / `finish_favorite_write`
transaction, duplicate reveal and Undo. It does not inspect metadata again.
The existing `FolderFavoriteDraft` and this draft share path-based derivation.
No new favorite writer, store format, setting or dependency is introduced.
Headless core dispatch is the production owner reachable through CLI workspace
query-api/command. Desktop's lock-releasing query adapter is a required consumer
in the later desktop wiring task; the prepared public seam exists for it.

**Goals:**
- Every favorites-as-destination route reaches a job only through a confirmed transfer request.
- A choice only ever fills a destination.
- The count that is confirmed is the count that is submitted.
- Search and hover perform no I/O.
- The shared contracts can be driven headlessly.
- No new store field, setting, operation kind, queue path or dependency.

**Non-Goals:**
- Connecting disconnected remotes from these routes.
- Folder completion in the F5 field.
- Drop targets other than the toolbar control.
- Automated native-drag proof on Windows or macOS.
- A TUI port of the F5 pre-flight if `copy-move-dialog` did not ship one.

## Decisions

### 1. Extend the dependencies' contracts; never fork them

Every behavior is written as an ADDED requirement on the capability that owns it: `transfer-request`, `folder-navigation`, `frontend-api`, `command-registry`, `desktop-overlays`, `file-interchange` and `helm-tui`.

One rule conflicts. The synced `transfer-request` requirement says drops "SHALL continue to submit without opening the transfer request dialog". F1 needs a drop onto a favorite to open the dialog. Task 1.2 adds a MODIFIED copy scoped to drops whose target is visible in a pane. The main spec then never holds two contradicting requirements.

*Alternative:* MODIFY now against the in-flight text. Rejected: validation and archive would target a requirement that does not exist, and the edit would change another change's in-flight contract.

### 2. Enter always confirms the literal field text

The suggestion list opens only for plain, non-empty text that the shared 8b parser does not classify as an explicit path or a remote address. Because the prefill is always a path, the classic F5 → Enter flow never shows a list.

Keys and choices:
- The list opens with no highlight.
- Down enters the list. Enter on a highlighted row fills the field and returns focus to it.
- Enter with no highlight confirms the literal text (`copy-move-dialog`).
- Escape closes the list first, then the dialog.
- A pointer choice fills the field.

The mode uses direct matches only. Under 8b's fuzzy fallback, a rename such as `report-v2.docx` could match long favorite paths as a scattered subsequence, and a list would then sit on top of a rename.

*Alternative:* highlight the first result, as the picker does. Rejected: Enter would change meaning depending on the collection's contents. A rename to `notes` would become "copy into Notes/" after one more Enter.

*Alternative:* a "Favorites…" button that opens the full picker in pick mode. Deferred: the inline list and F4's `@alias` cover the need.

### 3. A choice writes text, not a hidden binding

Choosing fills the field with the resolved destination text plus the platform separator. `copy-move-dialog`'s own trailing-separator rule then fixes the into-directory interpretation. This holds even if the favorite's folder was deleted: validation refuses the destination instead of reading it as a rename.

After a choice, the text is ordinary text. The user can append `2026/` or a new file name, which gives "rename into a favorite" at no extra cost. The text must be lossless. A path that cannot round-trip through editable text resolves as `not representable` rather than being approximated. The `~` shortening is used for display only and never written into the field.

*Alternative:* a token or chip bound to the favorite ID. Rejected: it creates two sources of truth in one editable field, and the binding goes stale silently after an edit. F4 provides the textual favorite reference (`@alias`).

### 4. Remote favorites are destinations only while mounted

Destination resolution extends pick-only resolution:
- A remote favorite whose saved connection is mounted in this workspace maps through `mounted_saved_folder`'s cached endpoint identity matching to that mount's folder, written in the text form a pane path bar accepts. After a reconnect under a changed mount identity, the favorite maps to the new mount.
- An unmounted remote favorite is `not connected`, with the connection's ID and label.
- Forgotten connections and unresolved legacy targets are `needs repair`.

None of these routes connects. Disabled rows say "open it first". 8b's Open → Other pane keeps source focus and selection, so the fallback is: open in the other pane, then press F5.

*Alternative:* "Connect and continue", which runs the shared sign-in, trust and recovery flow and then opens the pre-flight. Deferred (Open Question 1): it stacks connection prompts on a modal and holds a recorded source through an unbounded sign-in, and 8b's pick-only contract forbids connecting.

### 5. The source set is recorded at invocation and frozen

**Picker actions.** A picker action freezes the invoking pane's rendered `FileSource` through `PrepareRecordedTransfer`, which shares the atomic `ExportFiles` capture. That pane may be inactive, for example when the picker was opened from the right pane's star.

**Drags.** The source depends on how the drag started:
- A native drag that starts in Helm gets its retained core facts and OS projection from one `capture_recorded_file_export` observation at the drag threshold.
- A pointer drag for a non-native provider (SFTP, archive) freezes its full `FileSource`, including source ID, at the same threshold through `drag_prepare(requireNative=false)`. It never rereads the chosen set at drop.
- An external drop records its validated OS paths.

**Guarantees.** Recording does no I/O. The dialog's count comes from the recorded set, and confirmation submits exactly that set. A stale capture is refused before any dialog opens. Items that disappear later go through the job's normal per-item outcomes (`copy-move-dialog`'s failure decisions).

*Alternative:* resolve the chosen set at confirmation behind a generation check. Rejected on two grounds:
- The listing generation advances on every landed batch, sort or rescan, so a harmless watch event would refuse a valid request.
- An inactive-pane source would need a new addressed variant of `file.copy`.

*Trade-off:* a set larger than 16,384 entries or 8 MiB is refused on these routes with a typed limit error that points to F5/F6. F5/F6 themselves are not affected.

### 6. Submission reuses copy-move-dialog's confirmed request

Validation (`copy-move-dialog`'s query) runs against the recorded set and the edited destination. Confirmation goes through `copy-move-dialog`'s existing opaque capture submission with no added source field. Recorded preparation retains the export's exact VPaths in core, so remote and archive sources keep working without accepting arbitrary paths at confirmation.

No new operation kind, queue path or undo rule is added. The conflict policy stays `Ask`, and the error policy is whatever `copy-move-dialog` chose for F5/F6.

*Alternative:* a dedicated `TransferToFavorite` command. Rejected for the same reason in-app drag rejected `TransferBetweenTabs`: it would duplicate destination rules and create a second file-operation contract.

### 7. Drop menu: shell-owned hit-testing and timers over 8b's paged favorites

A pure module, alongside `dragDrop.ts`, resolves the drop target from `data-favorite-drop="control"` and `data-favorite-entry="<id>"`. Both lanes use it: `nativeDropTarget` and the target argument of `PointerDrag.move` and `PointerDrag.up`.

Timings:

| Behavior | Value |
| --- | --- |
| Spring open after continuous hover | 600 ms of elapsed time, not a count of motion events. GTK emits motion only on movement; OLE `DragOver` repeats. |
| Close grace after the pointer leaves the control and the menu | 400 ms |
| Edge auto-scroll zone | 24 px |
| Auto-scroll speed | one row per 100 ms |
| Page size | 50 favorites per `Query::Hotlist` page, loaded on scroll |

Placement and contents:
- The menu is placed with the shell overlay's anchoring and is clamped to the window.
- Groups are non-droppable section headings. There are no submenus, because one level of groups means no second spring level.
- Availability comes from the destination resolution records and needs no I/O.

Drop outcomes:
- A drop on an entry records the source (Decision 5) and opens the request. It never calls `importFiles`.
- A drop on the control is Decision 9.
- Feedback reads `Copy to <label>…` or `Move to <label>…` and reuses `DropTargetFeedback`'s truthful-target pattern.

*Alternative:* open the menu as soon as the pointer enters the control. Rejected: a drag crossing the toolbar toward the other pane would flash menus over its target.

*Alternative:* after a drop on the control, open the full picker. Rejected: the native drag loop has ended by then, so the user would need a second interaction to type. The picker actions already cover keyboard users.

### 8. The OS handshake completes at drop as a non-deleting copy

The source application may be blocked in its drag loop (on Windows, `DoDragDrop` is modal), so the handshake cannot wait for a dialog. When a drop lands on an available entry, Helm finishes it immediately:
- GTK: `drag_finish(true, del = false)`.
- Windows and macOS: a copy effect.

This holds even for a Helm Shift-drop, whose Move is Helm's own job after confirmation. An unavailable entry or invalid data finishes the handshake with accepted = false.

A cancelled pre-flight therefore cannot cause any source application to delete its items, and external drops stay Copy under the existing file-interchange rule.

The actual native source marks a pending drop before event delivery. A single claim transfers its retained capture out of native cleanup ownership; later end, cancel and timeout messages cannot release the request's same capture ID. Only an unclaimed pending drop expires after 15 seconds; an active held gesture and a claimed request do not. Failed marking of an internal source is an actionable refusal, never an external-path fallback. GTK acknowledgement is awaited on its main thread before provider validation starts. Windows compares the outgoing COM object identity. Linux authenticates the incoming context through GTK's source-widget lookup and its source window, requiring both to match the active outgoing source; GTK's source and destination contexts are distinct objects. Source-data, source-end and incoming-context checks retain their exact-context roles. macOS checks the pinned drag source class and observed object under the exclusive-session invariant; macOS compile/runtime remains unverified without a host.

*Alternative:* report the eventual effect after confirmation. Rejected: this is impossible without blocking the source's loop for as long as the dialog stays open.

### 9. Dropping a folder on the control offers to save it

The offer appears only for exactly one folder:
- A Helm row's kind comes from its listed row, with no I/O.
- An external path gets one metadata read off the workspace lock, with a pending indicator after 500 ms and a cancel option.

Saving uses 8b's Add for an explicit folder, which includes revealing an already-saved folder, the unsaved-remote save-connection flow, and refusing unsupported routes such as archive members. The offer places focus on Save. Saved/Edit/Undo feedback appears only after persistence succeeds.

The pending observation is cancellable before its delayed indicator appears and is separate from the folder-only Save dialog. Its caller-known intent fences late metadata and saved-connection receipts. Once the dropped-folder draft owns an independent path and token, the drag capture is released; a persistence retry keeps that draft token and never repeats metadata inspection. External paths retain their external classification route rather than inventing listed folder facts.

*Alternative:* save silently and offer Undo. Rejected: the control is also the spring target, so a drop that misses an entry by a few pixels would add a favorite. The offer costs one Enter.

*Alternative:* accept several folders at once. Deferred to import-style work (F9).

### 10. Picker actions for every folder result, with scoped F5/F6

The Open menu gains Copy selection here… and Move selection here… for every folder result, because pick-only resolves favorites, recents, open-tab folders and explicit paths identically. Restricting the actions to favorites would add a rule with no safety value.

F5/F6 are picker-scoped defaults taken from 8b's scoped binding metadata. The mnemonic is "copy to here". The handler must consume the keys so the webview never reloads on F5. The keys are conflict-audited, and the visible menu items remain whatever the bindings are.

The request opens stacked above the suspended picker, following 8b's nested-Escape ownership. Cancelling returns focus to the picker with its query and selection. Confirming closes both surfaces and focuses the invoking pane.

*Alternative:* close the picker first. Rejected: correcting a wrong favorite would mean pressing Ctrl+D again and retyping, because 8b resets the filter on each fresh invocation.

### 11. TUI and CLI consume the same core seams

**TUI.** The order 9 terminal picker gains both actions, with terminal-safe hints from the shared metadata. They open a terminal confirmation from order 9's dialog family, showing the operation, source pane, recorded count and destination. Field suggestions are wired only if task 1.1 finds that `copy-move-dialog` gave the terminal an editable destination. Otherwise this is recorded as not applicable and not built here. Drag and drop does not apply to a terminal.

**CLI.** The CLI proves each seam through `helm-cli workspace`:
- `query-api` for destination search, destination resolution and `ExportFiles`;
- `command` for submission and dropped-folder Add;
- `query` for the queue.

It asserts that no job exists before confirmation and that bytes land after it. There is no new CLI grammar. `@alias` CLI path arguments belong to F4.

## Risks / Trade-offs

- [Dependency source contracts differ from the original proposal] → Tasks 1.1 and 1.3 reconcile and freeze destination mode, destination resolution and recorded preparation before wiring; confirmation keeps its existing capture authority.
- [The main spec could contradict itself on direct drops] → The MODIFIED conversion in task 1.1, and a note to the copy-move-dialog owner.
- [Native drag on Windows and macOS is not automated, and Windows is the primary development platform] → Hit-testing, the spring state and the handshake choice are pure modules with stepped-clock unit tests. Linux XTest proves real GTK behavior. A recorded manual Windows check (build, date, steps, outcome) gates archiving the drop-menu slice.
- [A remote mount path goes stale between choice and confirmation] → `copy-move-dialog` validation refuses at confirmation, and the field stays editable.
- [Recorded items change before confirmation] → The job's per-item outcomes and failure decisions report them. Nothing is skipped silently.
- [Scoped F5/F6 could collide with bindings or reload the webview] → Shared conflict audit, consumed keys, a source test and a native check. The menu items always remain.
- [A spring menu could hide the pane the user is aiming for] → The 600 ms dwell, anchoring under the toolbar, clamping to the window, and closing on leave after the 400 ms grace.
- [Selections over the handoff bound are refused on these routes] → A typed limit error that names F5/F6. No silent truncation.

## Migration Plan

1. Wait for 8b, order 9 and `copy-move-dialog` to complete and sync. Reconcile their final contracts (task 1). Add the MODIFIED direct-drop narrowing.
2. Ship the core modes and resolution, the API shapes, the snapshot, generated TypeScript, CLI loops and the TUI together. Everything is additive. No persisted data or store schema changes, and no setting is added.
3. Ship the desktop surfaces in value order: field, then picker, then drop menu. The Windows manual check gates the drop-menu slice.
4. Rollback: remove the entrances and the optional fields. Nothing persisted depends on them.

## Open Questions

1. Should a later change add "Connect and continue" for disconnected remote favorites (Decision 4)? This is a product call. Adding it later extends `desktop-overlays` and changes none of these contracts.
2. Should field suggestions later include session recents, and F5 Suggested once it exists? Measure after release. The query's source filter makes this a data change, not a new contract.

## Verification

- **Core tests.**
  - Destination mode: whole-collection coverage, direct matches only, the path-input marker, the 20-row limit error and superseded generations.
  - Resolution: local text plus separator, mount mapping before and after reconnect, not connected, needs repair and not representable.
  - Side effects: counted provider calls are zero, and panes, tabs, selections, history, recents and connections are unchanged.
- **API.** Snapshot and generated TypeScript updated. Exhaustive CLI and TUI consumers handle the new shapes.
- **CLI.** Prepare leaves the queue empty. Confirm lands the recorded bytes in local and SFTP-fixture favorites. Refusals are covered for stale capture, empty set, handoff limit and dropped files.
- **Frontend unit tests.**
  - Field keys: literal Enter, Down, fill, nested Escape, stale replies.
  - Drop-target resolution and the spring and close timers, on a stepped clock.
  - The handshake is accepted as copy with no delete.
  - Picker stacking and focus return.
- **Native Linux e2e** (desktop-overlays acceptance) with the extended waypoint gesture. **Manual Windows check** recorded under `design/workspace-refresh/evidence/favorites-as-destinations/`.
- **Budgets**, measured on recorded hardware with 1,000 favorites and never asserted in `cargo test`:
  - destination-mode warm p95 under 50 ms (8b's search target);
  - first drop-menu page rendered within 100 ms of the spring firing.
