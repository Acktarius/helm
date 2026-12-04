# 0167. Run SVN through the installed client with an explicit server check

- **Status**: Accepted
- **Date**: 2026-12-04
- **Area**: Workspace, version control and frontends
- **Related**: [ADR-0162](0162-run-optional-git-scans-in-the-workspace.md), [archived change](../../openspec/changes/archive/2026-12-04-vcs-svn-changes/proposal.md)

## Context

Developers who use SVN need the same working-copy overview that Git Changes gives Git users. SVN differs from Git in ways that matter here. It has separate content and property state, and it distinguishes a scheduled delete from a missing file. It also has externals, switched paths and locks. Its status and lock owners come from either a local scan or a repository query. The repository query can need network access and credentials.

## Decision

Run the installed `svn` client from `helm-vcs`, using the same hidden, cancellable process launcher as Git. Pass `--xml --non-interactive --no-auth-cache` every time. Parse the output with bounded `quick-xml`. Helm never prompts for, stores or logs SVN credentials. An authentication failure is a typed result that the view shows.

Opening and refreshing the view run only local commands (`svn info --xml`, `svn status --xml`). A separate, user-requested server check runs `svn status --xml -u`. Its result is merged with the local rows by path and working-copy root. Local rows keep their state and gain out-of-date and lock-owner fields. Paths reported only by the server are added. The merged view gets a new generation and the check's time. A failed recheck keeps the last successful check on screen.

Keep SVN a concrete provider beside Git. It has its own `vcs.svn` preference (off by default), its own status types and its own server check. It shares only the generic generation-tagged scan cache, the page and jump rules, and the settings guard from ADR-0162.

## Alternatives considered

- **Embedding libsvn.** This would add a large native dependency and a second implementation of working-copy semantics, and it would put credential handling inside Helm.
- **Querying the server on every refresh.** This makes listing depend on the network and credentials. A cached local lock token would also look like current ownership.
- **Decorating only local rows.** This hides files that are out of date or locked elsewhere, which is the main reason to check the server.
- **A shared Git/SVN status model.** This loses SVN's property column, externals and lock state, or forces Git to carry them.

## Consequences

**Positive:** The CLI, desktop and TUI share one SVN scan and one navigation model. Nothing contacts the repository without an explicit action. Disabling SVN cancels running scans and checks.

**Negative:** SVN works only when the command-line client is installed. TortoiseSVN leaves it out by default, so Helm shows an install hint. Each refresh pays process startup and scan cost. CI must install Subversion: `HELM_REQUIRE_SVN_TESTS=1` turns the CLI product loop from a skip into a failure.

**Neutral:** Later SVN actions, such as lock and unlock, should reuse the client and keep the non-interactive, no-credential rule.

## References

- [SVN Changes specification](../../openspec/specs/vcs-svn-changes/spec.md)
- [Archived change](../../openspec/changes/archive/2026-12-04-vcs-svn-changes/proposal.md)
- [ADR-0162](0162-run-optional-git-scans-in-the-workspace.md)
