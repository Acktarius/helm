## ADDED Requirements

### Requirement: The dialog offers filter, verify and speed-limit options
The transfer request dialog SHALL offer, without leaving the keyboard flow:
- a filter field that accepts the shared filter text and shows its parsed interpretation (included file patterns, excluded file patterns, excluded folders) as the user types;
- a Verify checkbox whose initial state is the `transfer.verify` setting;
- a speed-limit field that is off by default.

Parse errors SHALL be shown inline with the offending item and SHALL block confirmation, leaving the dialog open and editable. When the destination does not support verification, the Verify checkbox SHALL be unavailable with the typed reason. A Verify checkbox the user has not changed SHALL submit no choice, so the `transfer.verify` setting at confirmation applies, except where the checkbox is unavailable: there it SHALL submit Verify off, so the copy proceeds unverified as the dialog showed. A Verify choice the user made SHALL be submitted as made, so a Verify the user turned on is refused with `verify_unavailable` if the destination cannot verify. When the destination is remote, the dialog SHALL state that verification reads the copy back over the connection. Option changes SHALL perform no I/O beyond the destination validation the dialog already does. The options confirmed SHALL be exactly the ones submitted with the job. Abandoning the dialog SHALL discard them and create nothing.

#### Scenario: Filter interpretation is visible before confirming
- **WHEN** the user types `*.rs | target\` into the filter field
- **THEN** the dialog shows that `*.rs` files are included and the `target` folder is excluded, before confirmation

#### Scenario: Invalid filter blocks confirmation
- **WHEN** the filter field holds `*.rs | a | b` and the user presses Enter
- **THEN** no job exists, the dialog stays open, and the error names the extra separator

#### Scenario: Confirmed options reach the job
- **WHEN** the user enables Verify, sets a 10 MB/s limit and confirms
- **THEN** exactly one job is submitted with `verify = true` and a speed limit of 10,485,760 bytes per second

#### Scenario: An untouched Verify follows the saved setting
- **WHEN** the dialog opens with `transfer.verify` off, the setting is changed to on before confirmation, and the user confirms without touching Verify
- **THEN** the job is verified

#### Scenario: An unavailable Verify copies unverified
- **WHEN** `transfer.verify` is on, the destination cannot verify, and the user confirms without touching Verify
- **THEN** exactly one unverified job is submitted

#### Scenario: Options are keyboard-operable in both frontends
- **WHEN** the desktop or TUI dialog is used with the keyboard alone
- **THEN** the filter, Verify and speed-limit controls can be reached, changed and confirmed without a pointer

## MODIFIED Requirements

### Requirement: The dialog states what is about to happen
The dialog SHALL identify the operation, how many items it covers, and their
total size when known. Where a total is not known it SHALL say so rather than
display a zero or an estimate presented as fact. When a filter is active, the
dialog SHALL state that the item count and total size cover the selection
before filtering and that the transferred totals are known only after the scan.
When verification or a speed limit is selected, the dialog SHALL say so in its
summary.

A confirmation step that does not say what is being confirmed is a keystroke,
not a safeguard.

#### Scenario: The summary describes the selection
- **WHEN** the dialog opens for a multi-item copy
- **THEN** it states that the operation is a copy, how many items it covers, and
  their total size

#### Scenario: An unknown total is stated as unknown
- **WHEN** the selection's total size cannot be determined
- **THEN** the dialog reports the size as unknown and does not display a
  fabricated number

#### Scenario: A filtered summary does not claim filtered totals
- **WHEN** a filter is entered for a copy of two folders
- **THEN** the summary states that the shown totals are before filtering and
  that filtered totals will be known after the scan, and does not display a
  filtered size

#### Scenario: Verify and limit appear in the summary
- **WHEN** Verify is enabled and a speed limit is set
- **THEN** the summary states that the copy will be verified and limited to the
  chosen rate
