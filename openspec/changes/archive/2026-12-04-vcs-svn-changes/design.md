## Decisions

Run the installed `svn` executable directly with argument arrays, `--xml --non-interactive`, and no shell. On Windows spawn it hidden in a private job object, as Git does. TortoiseSVN installs without command-line tools by default, so the unavailable message names that option.

Discover the working-copy root with `svn info --show-item wc-root`. Canonicalize it and share scans by root with the same generation, coalescing, retention and 30-second deadline rules as Git Changes.

Local status is `svn status --xml` with externals included. It needs no network. Parse `wc-status` attributes `item`, `props`, `tree-conflicted`, `switched`, `wc-locked` and any `lock` element. Keep `item` and `props` as two fields; a property-only edit must not show as a content change. Missing (`!`) and scheduled delete (`D`) stay distinct.

The server check is a separate command running `svn status --xml -u`. Its result is merged with the local rows by path and working-copy root: rows present locally keep their local state and gain `repos-status` and the server lock owner, and paths reported only by the server (out of date or locked elsewhere, no local change) are added as rows. The merged view gets a new generation and is labelled with the check's time. A cached local lock token never claims current server ownership. Authentication failures surface as a typed outcome; Helm never prompts for or stores SVN credentials.

Externals appear as boundary rows. Their own changes are listed under the external path with the external's root recorded, so jump and refresh address the right working copy.

Bound XML parsing with `quick-xml` (already a workspace dependency): limit total bytes and rows retained, and report partial coverage when a limit is hit.

Do not extract a shared Git/SVN backend trait. Share only page and freshness conventions and the settings guard.
