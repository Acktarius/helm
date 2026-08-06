# shell-acceptance Specification

## Purpose
TBD - created by archiving change phase-2b-i-desktop-shell. Update Purpose after archive.
## Requirements
### Requirement: The shell is proven by a scripted run, not by looking at it
The shell SHALL be verifiable without a human at the keyboard: an autorun mode that opens a window, drives a **scripted** interaction, measures, prints a machine-readable result to stdout, and exits.

The scroll must be scripted rather than manual because a human produces a different velocity every run, and comparing results across machines is the entire point of measuring at all.

#### Scenario: The acceptance run completes unattended
- **WHEN** the shell is started in autorun mode
- **THEN** it renders, performs the scripted interaction, prints its measurements, and exits without input

#### Scenario: A shell that renders nothing fails the run
- **WHEN** the webview fails to map a window or render a frame
- **THEN** the run fails rather than reporting an empty success

### Requirement: Structural assertions run everywhere; timing assertions run where they mean something
The acceptance run SHALL **always** assert what does not depend on the host's graphics: that a window rendered, that a full window of rows was populated, and that windowed queries stayed within the R2 roundtrip budget.

It SHALL enforce the 60 fps frame budget **only** where the environment declares the hardware can be trusted to measure it, following the existing benchmark-budget precedent. Where it is not enforced, the run still executes and still reports its numbers.

A gate that is always red is ignored within a week, and asserting 60 fps on a software renderer would be always red. Asserting nothing about frames would instead let R9 quietly stop being tracked.

#### Scenario: Structural assertions hold on any host
- **WHEN** the acceptance run executes on a host with no GPU acceleration
- **THEN** the render, full-window and roundtrip assertions still run and still gate the result

#### Scenario: The frame budget is enforced only where declared
- **WHEN** the acceptance run executes on a host that has not declared trustworthy graphics
- **THEN** frame times are measured and reported but do not fail the run

#### Scenario: Numbers are reported regardless
- **WHEN** the acceptance run completes on any host
- **THEN** its frame-time and roundtrip measurements appear in the machine-readable output

### Requirement: Measurements state the hardware they came from
Reported results SHALL identify whether the host was declared trustworthy for timing, so a number cannot be quoted later without its caveat.

Frame rates measured on the development machine — a virtual guest with a software adapter — are inconclusive by construction (`docs/benchmarks.md` rule 0). A number that travels without that context will eventually be cited as evidence.

#### Scenario: An untrusted host is marked as such
- **WHEN** the acceptance run reports from a host that has not declared trustworthy graphics
- **THEN** the output marks its timing figures as unenforced

### Requirement: R9 remains open until measured on real hardware
Documentation SHALL continue to record R9 as unresolved until the frame budget has been measured on bare metal, across both display servers, on more than one GPU vendor. Shipping this shell SHALL NOT be treated as having answered it.

#### Scenario: The risk register still shows R9 open
- **WHEN** a reader consults the risk register after this change ships
- **THEN** R9 is still marked open, with the reason no development-machine measurement can close it

### Requirement: Overlay smoke is autorunnable

The desktop acceptance/autorun surface SHALL include a scripted path that
opens the command palette (or hotlist) overlay, performs a pick that has a
domain side effect, prints a machine-readable success/failure token, and
exits without human input.

#### Scenario: Palette or hotlist autorun completes

- **WHEN** the shell is started with the overlays autorun scenario enabled
- **THEN** it opens the overlay, completes the scripted pick, prints a
  success token only if the domain side effect occurred, and exits

### Requirement: Session restore round-trip is product-loop proven

Session restore SHALL be proven by an executable headless product loop:
open a workspace with an injectable session store, mutate panes/tabs/cursor/
selection/history, flush or close, reopen with the same store, and assert
the restored domain state matches. The loop MUST fail if restore is a no-op
(fresh defaults despite a flushed snapshot).

#### Scenario: CLI reopen restores flushed state

- **WHEN** the change's e2e script drives `helm-cli workspace` through
  mutate → flush → reopen against a temp `session.toml`
- **THEN** the script reports success only when restored paths, tabs, active
  side, cursor/selection names, and history stacks match the pre-close state

### Requirement: Playwright smoke is an MVP acceptance gate on Linux

In addition to autorun modes, the shell acceptance surface SHALL include a
Playwright smoke against the real desktop webview on Linux CI: dual panes
visible with rows, plus one keyboard chord with an observable UI effect. The
smoke MUST fail on attach timeout, missing frontend assets, or empty panes.

#### Scenario: Playwright smoke completes unattended

- **WHEN** the Linux CI (or change e2e) Playwright smoke runs under `xvfb`
- **THEN** it attaches, asserts panes and rows, exercises one chord, and
  exits non-zero on failure without human input

#### Scenario: Autorun is not removed

- **WHEN** Playwright smoke is added
- **THEN** existing `HELM_UI_AUTORUN` structural acceptance remains a separate
  required gate

### Requirement: Locations menu smoke is autorunnable

The desktop acceptance/autorun surface SHALL include a scripted path that
opens the locations overlay (via `panel.drive_menu` or equivalent), picks a
known location from an injectable drives fixture when needed, asserts the
target pane path changed, prints a machine-readable success/failure token,
and exits without human input.

#### Scenario: Locations autorun completes

- **WHEN** the shell is started with the locations-menu autorun scenario
  enabled
- **THEN** it opens the overlay, completes the scripted pick, prints a
  success token only if the pane navigated to the chosen location root, and
  exits

### Requirement: Config UI smoke is autorunnable

The shell SHALL carry an autorun mode that drives the Config UI against a real window and reports a
machine-readable result, in the same shape as the existing intro, overlays, locations-menu and
theme-cycle modes.

The capabilities behind this surface are already proven headless; what this mode proves is that a
person at the window can reach them.

#### Scenario: The autorun mode reports a result

- **WHEN** the shell is started in the Config UI autorun mode
- **THEN** it opens the Config UI, exercises it, and reports a machine-readable success or failure
  token

#### Scenario: The mode fails when the surface is unreachable

- **WHEN** the Config UI cannot be opened or its controls cannot be driven
- **THEN** the autorun reports failure rather than exiting successfully

### Requirement: Playwright covers the paths that were broken

The Playwright suite SHALL cover the three desktop capabilities this slice makes reachable: the
theme becoming selectable from the window, a chord being rebound and reported, and the
permanent-delete chord producing a confirmation prompt rather than doing nothing.

These three are named because each was a live defect before this slice: the theme had no picker,
rebinds were refused for want of an attached store, and the permanent-delete chord was dead in the
window.

#### Scenario: Theme selection is covered

- **WHEN** the suite selects a theme in the Config UI
- **THEN** it asserts the shell reflects that theme

#### Scenario: Rebinding is covered

- **WHEN** the suite rebinds a chord through the Config UI
- **THEN** it asserts the new binding is reported and reflected in the listing

#### Scenario: The delete confirmation is covered

- **WHEN** the suite presses the permanent-delete chord with confirmation at its default
- **THEN** it asserts a prompt appears and that dismissing it leaves the target in place

