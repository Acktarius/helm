## ADDED Requirements

### Requirement: Copy-tree soak gates large-file and whole-forest throughput
`soak copy-tree` SHALL generate the same nested, size-distributed forest for the
full (1,000,000 entries) and smoke (100,000 entries) profiles, copy the
whole forest through the real operation engine (queue, pre-scan, and progress,
not a bypass), and verify its total entry count plus a deterministic
content-hash sample.

Before that whole-forest copy, the gated large-file phase SHALL copy the
forest's multi-megabyte-file subset in four fixed counterbalanced pairs:
`Q,N / N,Q / N,Q / Q,N`, where `Q` is the real operation queue and `N` is the
platform-native recursive copy. Only two destination trees are reset and reused
between rows. On Unix a checked sync completes before every row; other
platforms disclose `platform_sync_unavailable`. The page cache is not dropped.
Each of the eight rows SHALL be validated outside its timer for exact
membership and type, every file size, file and byte totals, and a deterministic
hash sample; a valid row is never rerun or discarded.

The stable primary metric
`copy-tree-large-file-throughput-ratio = sum(N seconds) / sum(Q seconds)` SHALL
cover all four pairs.
`copy-tree-large-file-queue-first-throughput-ratio` SHALL cover pairs 1 and 4,
and `copy-tree-large-file-native-first-throughput-ratio` SHALL cover pairs 2
and 3. After the configured multiplier, each ratio independently SHALL satisfy
the unchanged `AtLeast 0.95` budget; any one below budget fails the scenario.
The report SHALL honestly record the fixed order, every timed row, cache state,
native tool and mechanism, and all three gated ratios. The whole-forest
engine/native ratio `copy-tree-whole-forest-throughput-ratio` (native seconds over
engine seconds for the whole-forest copy) SHALL satisfy an `AtLeast 0.8` budget
after the configured multiplier; below it the scenario FAILs. It is measured
against the same platform-native single-threaded recursive copy the large-file
phase uses, so small-file-dominated workloads are held to a stated budget rather
than only reported.

The gated phase SHALL precede the whole-forest phase. Its mirrored subset source
and both reused destinations SHALL be removed before the whole-forest copies
begin. Disk/inode preflight SHALL project the peak concurrent
footprint of the sequential phases, not the lifetime sum of every tree created.

#### Scenario: Full profile copies a million entries
- **WHEN** `soak copy-tree --profile full` runs with sufficient disk
- **THEN** one million generated entries are copied through the operation queue, the destination entry count matches, and every deterministically sampled hash matches its source

#### Scenario: All gated ratios pass relative to native copy
- **WHEN** all four fixed pairs complete and the primary, queue-first, and native-first large-file ratios are evaluated after the multiplier
- **THEN** the scenario passes the throughput gate only when all three ratios independently satisfy `AtLeast 0.95`

#### Scenario: Queue-first order group fails independently
- **WHEN** `copy-tree-large-file-queue-first-throughput-ratio` is below 0.95 after the multiplier while the other gated ratios satisfy their budgets
- **THEN** the scenario FAILs naming the queue-first ratio and achieved value

#### Scenario: Native-first order group fails independently
- **WHEN** `copy-tree-large-file-native-first-throughput-ratio` is below 0.95 after the multiplier while the other gated ratios satisfy their budgets
- **THEN** the scenario FAILs naming the native-first ratio and achieved value

#### Scenario: Primary aggregate fails independently
- **WHEN** `copy-tree-large-file-throughput-ratio` is below 0.95 after the multiplier while both order-group ratios satisfy their budgets
- **THEN** the scenario FAILs naming the primary ratio and achieved value

#### Scenario: Every timed row is verified without cherry-picking
- **WHEN** any of the eight timed destinations has missing or extra entries, a wrong type or size, wrong file or byte totals, or a mismatched sampled hash
- **THEN** the scenario FAILs identifying the row and mismatch without rerunning or discarding any otherwise valid row

#### Scenario: Cache controls and provenance are disclosed
- **WHEN** the gated phase runs on Unix or on a platform without the checked sync facility
- **THEN** the report records each row in fixed order, the native tool and mechanism, that page cache was not dropped, and either successful checked sync before every row or `platform_sync_unavailable`

#### Scenario: Whole-forest ratio is gated
- **WHEN** `copy-tree-whole-forest-throughput-ratio` is below 0.8 after the multiplier while all three large-file ratios satisfy their budgets
- **THEN** the scenario FAILs naming the whole-forest ratio and achieved value, and the report records it alongside the three large-file ratios

#### Scenario: Whole-forest ratio at budget passes
- **WHEN** the whole-forest ratio is at or above 0.8 after the multiplier and the large-file ratios pass
- **THEN** the throughput gate passes and the report records all four gated ratios

#### Scenario: Corrupt whole-forest destination fails verification
- **WHEN** a sampled whole-forest destination file's content differs from its source
- **THEN** the scenario FAILs identifying the mismatched path

#### Scenario: Large-subset scratch freed before whole-forest pair
- **WHEN** all four gated large-file pairs have finished
- **THEN** the mirrored subset source and both reused destinations are removed before the whole-forest engine copy begins

#### Scenario: Preflight projects peak concurrent footprint
- **WHEN** copy-tree computes its disk/inode preflight requirement for a profile
- **THEN** the projected bytes and inodes equal the maximum of the gated-phase peak and whole-forest-phase peak, not the sum of all trees across both phases

## REMOVED Requirements

### Requirement: Copy-tree soak proves the operation engine at scale
**Reason**: Its whole-forest ratio was informational and ungated; small-file throughput is now held to a budget.
**Migration**: Replaced by "Copy-tree soak gates large-file and whole-forest throughput", which keeps every large-file obligation and scenario unchanged and gates the whole-forest ratio at AtLeast 0.8.
