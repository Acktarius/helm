## ADDED Requirements

### Requirement: Discover existing output without relocation

Developer Storage SHALL inspect approved locations in place, including existing per-worktree build trees inside managed cache buckets. It SHALL identify Cargo output, sccache, npm, pnpm, pip and uv caches, temporary and test output, dependency installations and worktrees. It SHALL distinguish actual paths from configured routing and report unsupported or inaccessible areas. It SHALL NOT move, link, adopt or modify discovered files. Explicit legacy Scan & Move remains separate.

#### Scenario: Profile-free shell
- **WHEN** Cargo writes to the checkout while a second output tree exists under a configured cache
- **THEN** both appear independently without a proposed relocation, even if a Cargo profile is enabled

#### Scenario: Additional storage
- **WHEN** a selected location contains installed dependencies or known Docker or WSL storage
- **THEN** Helm shows review-only entries and any available size without entering a virtual filesystem or executing a prune

### Requirement: Incomplete totals stay visible

Both intake and protection scans SHALL distinguish known logical bytes, pending items, incomplete coverage and estimated recoverable bytes. A partial sum SHALL be labelled as partial in text, JSON and both frontends. Bounded scans SHALL support cancellation and continued measurement without double counting aliases or nested results.

#### Scenario: One large candidate
- **WHEN** the only candidate exceeds 25,000 entries and its size is pending
- **THEN** the total is reported as unknown rather than a completed zero-byte scan and continued measurement can resolve it

#### Scenario: Mixed sizes
- **WHEN** a measured folder has a hard-linked alias and a separate folder is pending
- **THEN** Helm exposes the pending count and does not promise duplicate recoverable bytes
