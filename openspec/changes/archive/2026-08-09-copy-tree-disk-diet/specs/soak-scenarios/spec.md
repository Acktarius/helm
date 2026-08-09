## MODIFIED Requirements

### Requirement: Copy-tree soak proves the operation engine at scale
`soak copy-tree` SHALL generate a nested, size-distributed forest (full profile:
1,000,000 entries; smoke: 100,000), copy it through the real operation engine
(queue, pre-scan, progress — not a bypass path), and verify the copy by total entry
count plus a seeded sample of content hashes (~1/1000 entries). The throughput
budget SHALL be relative and scoped the way ARCHITECTURE §3 scopes it — to large
files: bytes/s over the forest's multi-megabyte files ≥ 95% of a baseline copy of
the same forest performed in the same run by the platform's native recursive copy,
with the baseline tool and both ratios (large-file gated, whole-forest
informational) recorded in the report. The whole-forest ratio is informational
because §3's budget never covered small-file-dominated workloads, where per-entry
queue overhead (journaling, progress) structurally dominates; gating it would gate
a number §3 never promised.

The scenario SHALL run the gated large-file copy pair before the informational
whole-forest pair. After the gated pair completes, it SHALL remove the large-subset
scratch trees (mirrored subset source and both large-only destinations) before
materializing whole-forest destinations, so those phases do not hold disk
concurrently. Disk/inode preflight projection for this scenario SHALL be the peak
concurrent footprint across those sequential phases (not the lifetime sum of every
tree the scenario ever creates).

#### Scenario: Full profile copies a million entries
- **WHEN** `soak copy-tree --profile full` runs with sufficient disk
- **THEN** one million generated entries are copied through the operation queue, the destination entry count matches, and every sampled hash matches its source

#### Scenario: Throughput gated relative to native copy
- **WHEN** the operation-engine copy achieves less than 95% of the same-run native baseline throughput over the forest's large files (after multiplier)
- **THEN** the scenario FAILs naming the achieved large-file ratio

#### Scenario: Whole-forest ratio recorded but not gated
- **WHEN** the whole-forest engine/native throughput ratio falls below the large-file budget
- **THEN** the run does not FAIL on that account and the report records the whole-forest ratio alongside the gated large-file ratio

#### Scenario: Corrupt destination fails verification
- **WHEN** a sampled destination file's content differs from its source
- **THEN** the scenario FAILs identifying the mismatched path

#### Scenario: Large-subset scratch freed before whole-forest pair
- **WHEN** the gated large-file copy pair has finished
- **THEN** the large-subset source and both large-only destinations are removed before the whole-forest engine copy begins

#### Scenario: Preflight projects peak concurrent footprint
- **WHEN** copy-tree computes its disk/inode preflight requirement for a profile
- **THEN** the projected bytes and inodes equal the maximum of the gated-phase peak and the whole-forest-phase peak, not the sum of all trees across both phases
