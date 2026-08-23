# Post-V2 roadmap assessment (proposal)

Status: **proposal, not committed scope.** V2 scope is fixed in [V2-PLAN.md](V2-PLAN.md);
this document assesses what comes after and proposes additions/reordering for the
V3+ horizon (V2-PLAN §7). Each candidate still gets its own grilling, OpenSpec
proposal, and plan when its release comes — nothing here skips that.

Sources: Helm capability inventory (code + `openspec/specs/`, 2026-08), Total
Commander feature analysis, and a competitive scan of Double Commander, Directory
Opus, XYplorer, Krusader, far2l, fman, muCommander, One Commander, Files, Yazi,
superfile, nnn, xplr, broot, Spacedrive, television, and adjacent CLI tools
(fzf, zoxide, ripgrep, rclone, bat, lazygit).

## 1. Where Helm stands vs Total Commander

**At or past parity today:** dual-pane + tabs, TC-exact selection model, persistent
crash-safe job queue (TC's background transfer manager, more robust), archives as
directories (zip/tar read+write; 7z/rar read), SFTP built in (TC needs a WFX
plugin), streaming find with content search + feed-to-listbox, streaming internal
viewer, quick view, multi-rename with live preview, hotlist/history, keymaps as
data, headless core with full CLI parity, CI-enforced 100k-entry budgets.

**Still missing vs TC (moat gaps):** directory sync/compare, compare by content,
regex multi-rename, branch view, custom/plugin columns, internal editor, button
bar / user commands, thumbnails view, drag-out-to-OS, plugin ecosystem.

**Where TC is structurally weak (our opening):** Windows-only desktop, no fuzzy
navigation, no undo for file ops, no git awareness, no cloud providers natively,
no end-user scripting (DLL plugins only), dated viewer, no terminal image
previews.

## 2. What the competition proves valuable

Recurring themes across modern projects (Yazi, Spacedrive, superfile, XYplorer,
Opus, lazygit): async-everything with progress/cancel (Helm already has this);
**fuzzy-first navigation**; **rich previews** (terminal image protocols matured —
kitty/Sixel/iTerm2 work even in Windows Terminal); **tags/virtual collections**;
**multi-level undo and operation preview**; **git status in the file view**;
cloud/remote as first-class VFS (OpenDAL, rclone); end-user scripting (Lua/WASM,
not native DLLs).

The unoccupied niche Helm targets: **dual-pane, TC keymap, async, preview-rich** —
mc/far2l have the panes but no media previews; Yazi has previews but single-pane
Miller style.

## 3. Proposed candidates

Ordered by value-per-effort; T1 = strongest. "Horizon" marks items already in
V2-PLAN §7 that this assessment argues to reorder.

### Tier 1 — propose for the next 1–2 releases

| # | Candidate | Why | Cost notes |
|---|-----------|-----|------------|
| R1 | **Multi-level operation undo** | TC has none; XYplorer users cite it as top-tier. The ops journal already records enough to replay in reverse; trash makes delete trivially reversible. Strongest "better than TC" claim, on-brand with P4 reliability. | Medium — journal replay + `job.undo` command; needs failure-mode spec (what if target changed since?) |
| R2 | **Fuzzy-first navigation** | Universal jump: fuzzy over paths, history, hotlist, tabs, find results (television-style channels) + zoxide-style frecency in the hotlist. `Query::Commands` fuzzy backend already exists. Biggest daily-driver UX win. | Low-medium — extend existing query machinery |
| R3 | **Syntax-highlighted viewer** | ViewerSession already produces "best-effort syntax spans" — finish it (syntect or tree-sitter per tech-stack grilling), add markdown-render and CSV-align modes. `bat` sets the bar; makes F3 feel 2026. | Low-medium — viewer internals exist |
| R4 | **Git awareness in listing** | Status emblem/column (modified, untracked, branch). Yazi/broot/Files all ship it; TC never will. Speaks to the dev audience. Start directory-level, opt-in. | Medium — metadata layer must not break P1 budgets; measure |
| R5 | **Regex + `$EDITOR` bulk rename** | Closes a noted TC-parity gap (regex deferred out of MVP, not out of product). The vidir pattern (edit selection as a file, diff on save) costs little and power users love it. | Low |

### Tier 2 — strong, mostly sequencing decisions

| # | Candidate | Why | Cost notes |
|---|-----------|-----|------------|
| R6 | **Compare by content, then sync/compare dirs** (horizon — propose pulling ahead of Ask Helm/Rules) | TC moat feature; backup/verification workflows. BLAKE3 streaming compare first, directory sync second. | High for sync; medium for compare-only |
| R7 | **User commands + configurable button bar** | Bind shell commands with placeholders (`%P`, selected list) as settings data; surface in button bar / context menu. 80% of TC button-bar and Krusader UserActions value; the honest interim answer to "no plugin API yet". | Low-medium — registry + menu are already data-driven |
| R8 | **Checksums + duplicate finder** | Hash columns (BLAKE3) + find-duplicates mode over the existing walk. Shares hashing code with R6. Opus/muCommander ship it; TC doesn't natively. | Medium |
| R9 | **Custom columns as data** | TOML column sets (built-in types first: git status, hash, image dimensions). Windowed listing makes metadata columns cheap. Don't wait for a plugin API. | Medium |
| R10 | **Terminal image/media preview (helm-tui)** | kitty/Sixel/iTerm2 preview in quick view + viewer. The exact niche nobody occupies: TC keymap + async + preview-rich terminal manager. | Medium-high — lands with V2-c viewer work or just after |
| R11 | **Branch view (Ctrl+B)** | Flattened recursive view via the FindSession virtual-listing machinery. Classic TC moat feature, low architectural risk. | Low-medium |

### Tier 3 — strategic, spike-first

| # | Candidate | Why | Cost notes |
|---|-----------|-----|------------|
| R12 | **Cloud VFS via OpenDAL** (horizon: "cloud providers") | One crate → S3/GDrive/Dropbox/OneDrive/WebDAV behind the existing VfsProvider trait; the bet Spacedrive made. Spike before committing; rclone interop is the fallback escape hatch (nnn/Yazi precedent). | Spike first; medium-high |
| R13 | **Operation preview / dry-run** | Pre-flight size/count/conflict summary for copy/move/sync (Spacedrive "transactional actions"). Queue + journal make `queue preview` natural; reinforces the reliability brand. | Medium |
| R14 | **Lua/WASM plugin layer** | TC's moat is WCX/WFX/WLX/WDX, but native DLLs are its ceiling. WASM-sandboxed (or Lua) previewers/columns/VFS providers, headless-first and socket-safe per P2. Post-V3, but shape `helm-api` evolution toward it early. | High — needs its own ADR set |
| R15 | **Thumbnails view** | TC parity item; polish, not moat. After V2-d identity pass settles. | Medium |

## 4. Proposed V3+ sequencing

V2-PLAN §7 order: Helm Index → Ask Helm → Rules → Helm Send → remote core →
sync/compare → cloud → tags → portable mode. This assessment proposes:

1. **V3: the "better than TC" release** — R1 undo (flagship), R2 fuzzy nav,
   R3 viewer highlighting, R5 regex/bulk rename. Cohesive story: *reversible,
   fuzzy, modern*. All headless-first, all CLI-provable.
2. **V4: sync/compare release** — R6 (flagship) + R8 checksums/duplicates
   (shared hashing) + R13 operation preview.
3. **V5: cloud release** — R12 OpenDAL spike → providers (flagship) + R11
   branch view + R9 custom columns as filler.
4. **V6+: Helm Index, then the V2-PLAN §7 remainder** (Ask Helm spike-first,
   Rules, Helm Send, remote core, tags/collections, portable mode), re-grilled
   per release. R14 plugin layer gets its ADR discussion once `helm-api`
   stabilizes; R10 rides with V2-c/V2-d or V3, whichever fits.

Rationale for reordering: Helm Index and Ask Helm are differentiators but large
and unproven; R1–R6 close the loudest TC moat gaps with infrastructure Helm
already has, and they compound the reliability story (undo → preview → verified
sync) that P4 makes credible.

## 5. Explicit non-changes

- In-app SMB stays deferred (ADR-0038; revisit when a pure-Rust SMB crate
  matures). SFTP pooling, NAS auto-appear: unchanged deferrals.
- No theme marketplace; thumbnails (R15) only after V2-d.
- One flagship per release (V2-PLAN D2) is preserved — T1 bundles are filler
  around a single flagship, not parallel flagships.
