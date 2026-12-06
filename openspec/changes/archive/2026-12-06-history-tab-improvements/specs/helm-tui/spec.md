## ADDED Requirements

### Requirement: TUI History can be filtered, grouped by day and acted on
The TUI Jobs History view SHALL group rows under day headings with the same rules as the desktop, show each row's operation, route summary, status and time, and filter through the core History window query: `f` cycles the status group (All, Problems, Completed, Cancelled), `t` cycles the operation type, and `/` edits the path text with `Enter` applying and `Escape` clearing it. The current filter and the per-status counts SHALL be shown in the Jobs title line. On the selected History row, `R` (Shift+r) SHALL retry failed items when available, `S` SHALL reveal the source and `D` SHALL reveal the destination, each reporting a refusal or missing item in the status line. Existing Active-view and conflict keys SHALL keep their meaning, and the hint line SHALL list the History keys while History is shown.

#### Scenario: Filter to problems in the TUI
- **WHEN** History holds jobs with and without failures and the user presses `f` once
- **THEN** only jobs with failures are listed and the title shows the Problems filter with its count

#### Scenario: Retry from the TUI
- **WHEN** the selected History row has three recorded failed files and the user presses `R`
- **THEN** a linked retry job is submitted and appears in Active

#### Scenario: Reveal a missing source
- **WHEN** the user presses `S` on a row whose source file no longer exists
- **THEN** the active pane opens the nearest existing folder and the status line says the file is missing
