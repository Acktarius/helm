## ADDED Requirements

### Requirement: User docs explain favorites import and export
`docs/tc-migration.md` SHALL include a section that shows a Total Commander user how to import their directory hotlist with a dry run first. The section SHALL explain how submenus flatten to one group level, what happens to accelerators, `%COMMANDER_PATH%`-style variables, second-pane paths and command entries, how `RedirectSection` is handled, which encodings are accepted, and how to undo. `docs/user-guide.md` SHALL cover every import source and both export formats. It SHALL state the platform limits: Explorer Quick Access works on Windows only, cannot tell pinned folders from frequent ones and imports only selected folders. Finder sidebar import is not supported. Export contains paths and host names but no credentials. `docs/running-helm.md` SHALL list the CLI grammar.

#### Scenario: TC user finds the import path
- **WHEN** a Total Commander user reads `docs/tc-migration.md`
- **THEN** it shows the `helm-cli hotlist import --from tc … --dry-run` command and the desktop Import… route, and explains that hotlist commands are skipped

#### Scenario: Platform limits are stated
- **WHEN** a macOS user looks for Finder sidebar import in the user guide
- **THEN** the guide states that it is not supported and why, rather than omitting it
