# ADR-0152: Isolate bounded PDF page rendering

- **Status**: Accepted
- **Date**: 2026-11-30
- **Area**: internal viewer, Quick View, platform

Helm opens documents through the VFS, including archive entries and remote
files. PDF rendering needs random access to the document and can allocate
substantial memory even for a small compressed input. The viewer needs a
boundary that can stop decoding and rendering when the selected file changes.

## Decision

Use [Hayro](https://github.com/LaurenzV/hayro), an MIT or Apache-2.0 licensed
Rust CPU renderer. Use its embedded fonts and CMaps, with no V8, shell tools,
renderer downloads, or machine font lookup. Each shipped application
re-enters its own executable in a private worker mode. Packaging uses the
existing binaries. Binary distributions need the renderer notices and the
separate notices for its embedded assets. Hayro's fonts carry the PDFium
BSD notice, Adobe CMaps carry their own redistribution terms, and the
bundled color profiles are CC0. The desktop bundle carries the
[locked renderer notices](../../apps/helm-desktop/resources/PDF-THIRD-PARTY-NOTICES.txt)
as a resource. The static TUI release includes the same notices beside
the executable.

The worker receives PDF bytes and a one-based page number over pipes. It
receives no VFS path or credentials and returns one bounded PNG and a page
count. The parent validates the response before exposing it. Helm admits up
to two active preview jobs and limits each input to 12 MiB, output to
1,048,576 pixels and 1,536 pixels on either axis, and raster scale to
144 DPI. Each live viewer keeps only its latest request while the slots
are occupied. A subsequent poll starts that request when a slot is free,
without a waiting thread. The five-second deadline starts when the PDF
bytes are ready and the page is submitted to the renderer. The process
uses a 768 MiB hard memory limit established before parsing. Windows uses
a [Job object](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-jobobject_extended_limit_information).
Linux uses [RLIMIT_AS](https://man7.org/linux/man-pages/man2/setrlimit.2.html).
macOS uses [RLIMIT_AS enforced by XNU](https://github.com/apple-oss-distributions/xnu/blob/main/osfmk/vm/vm_map.c).

Closing or replacing the viewer, or requesting a different page, cancels
the old generation. Cancellation and timeout terminate the worker. VFS
opening and reads use the provider's own timeout. A call already in
progress can return after cancellation, and the retired job discards its
bytes before rendering. Provider-side buffering, including opening an
archive, is governed by the provider. The PDF input cap applies to the
member sent to the renderer. Parser failure, encryption, invalid dimensions,
failed isolation setup and resource limits produce typed fallback notices.
The document card and raw modes remain available.
Encryption detection is conservative because Hayro can open some encrypted
files with an empty password. A PDF name token for its encryption dictionary,
including an escaped spelling, sends the document to metadata fallback.

The subprocess provides crash and resource isolation. It runs under the
user's account. Hayro interprets page graphics and the worker never invokes
document actions, JavaScript, external files, or URLs.

## Alternatives

- Windows [WinRT PDF](https://learn.microsoft.com/en-us/uwp/api/windows.data.pdf.pdfpage.rendertostreamasync)
  and macOS [PDFKit](https://developer.apple.com/documentation/pdfkit/pdfpage)
  provide native page rendering. They require separate adapters and Linux
  needs a third renderer. Their asynchronous operations alone give Helm
  no common process memory or termination boundary.
- [PDFium](https://pdfium.googlesource.com/pdfium/) has broad coverage and a
  permissive license with third-party notices. A pinned binary or Chromium
  toolchain build for each target adds distribution and update work.
- [Poppler](https://poppler.freedesktop.org/) provides page-range tools and
  native bindings. Its GPL terms and external binaries and encoding data
  require a separate packaging and licensing decision.
- Rendering in a thread of the main application leaves allocation failure
  and unchecked library work in the viewer process.

References: [OpenSpec change](../../openspec/changes/archive/2026-12-01-rich-previews-and-viewer-search/proposal.md),
ADR-0042, ADR-0080 and ADR-0082.
