//! Chunked content scan for find (overlapping reads, never `read_to_end`).

use std::fmt::Write as _;

use helm_vfs::ReadHandle;
use regex::bytes::{Regex, RegexBuilder};

use crate::error::Result;

/// How a content needle matches (find power-search filters).
///
/// Default (both flags false) reproduces the original raw byte search.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct ContentMatchOptions {
    /// Byte-exact comparison when true; ASCII-case-insensitive otherwise
    /// (folding is ASCII-only — multi-byte case folding is out of scope for
    /// a byte-level scan).
    pub(crate) case_sensitive: bool,
    /// Bytes immediately before/after a match must not be ASCII alphanumeric
    /// or `_`; stream boundaries count as word boundaries.
    pub(crate) whole_words: bool,
}

/// A find content needle, compiled once per walk and reused for every file.
pub(crate) struct ContentMatcher {
    finder: LiteralFinder,
    whole_words: bool,
}

impl ContentMatcher {
    pub(crate) fn new(needle: &str, options: ContentMatchOptions) -> Self {
        Self {
            finder: LiteralFinder::new(needle.as_bytes(), options.case_sensitive),
            whole_words: options.whole_words,
        }
    }
}

/// Leading stream bytes checked for a NUL byte to tell binary from text —
/// git's rule and size. A NUL there makes the file binary: never a content
/// hit, and reading stops at once instead of scanning object code or media
/// for a text needle.
pub(crate) const BINARY_PROBE: usize = 8 * 1024;

/// Scan `handle` for the matcher's needle using reads of at most
/// `chunk_size` bytes, retaining an overlap so a match that straddles two
/// chunks is still found.
///
/// Matching is a byte search for the needle (equivalent to a UTF-8
/// substring search on valid text, and safe across chunk boundaries that
/// bisect multi-byte codepoints), refined by [`ContentMatchOptions`]. A
/// binary file (see [`BINARY_PROBE`]) never matches. An empty needle
/// matches immediately (caller should treat empty content pattern as "no
/// content filter" before calling).
///
/// `is_cancelled` is polled before each read so a find cancel mid-file can
/// abort without draining the rest of the stream. Cancel returns `Ok(false)`.
pub(crate) fn content_contains(
    handle: &mut ReadHandle,
    matcher: &ContentMatcher,
    chunk_size: usize,
    mut is_cancelled: impl FnMut() -> bool,
) -> Result<bool> {
    let needle_len = matcher.finder.len();
    if needle_len == 0 {
        return Ok(true);
    }
    let chunk_size = chunk_size.max(1);
    // Whole-word needs one extra byte of overlap: a match whose needle ends
    // exactly at a window's end has an undecidable right boundary until the
    // next chunk arrives, so the FULL match must survive in the carry.
    let overlap = if matcher.whole_words {
        needle_len
    } else {
        needle_len.saturating_sub(1)
    };
    let mut carry: Vec<u8> = Vec::new();
    // Byte immediately before `carry` in the stream (`None` at stream start)
    // — the left word-boundary context for a match at the carry's first byte.
    let mut context: Option<u8> = None;
    let mut buf = vec![0u8; chunk_size];
    // Leading bytes proven NUL-free so far. A match found before the probe
    // completes waits for it, so the verdict never depends on chunk size.
    let mut probed = 0usize;
    let mut matched = false;

    loop {
        if is_cancelled() {
            return Ok(false);
        }
        let n = handle.read(&mut buf)?;
        if n == 0 {
            // Stream end: the carry's right edge is a word boundary. Deferred
            // whole-word matches (needle flush against the last window's end)
            // sit at the carry's start and are decided here.
            return Ok(matched || window_match(&carry, matcher, context, true));
        }
        if probed < BINARY_PROBE {
            let probe = &buf[..n.min(BINARY_PROBE - probed)];
            if probe.contains(&0) {
                return Ok(false);
            }
            probed += probe.len();
        }
        if !matched {
            // Search window = overlap carry + this chunk (bytes; no UTF-8 slice).
            let mut window = Vec::with_capacity(carry.len().saturating_add(n));
            window.extend_from_slice(&carry);
            window.extend_from_slice(&buf[..n]);
            // On a miss, keep a suffix long enough for the next chunk to
            // complete a match, and remember the byte just before it for
            // left-boundary checks.
            if window_match(&window, matcher, context, false) {
                matched = true;
            } else if window.len() > overlap {
                if overlap > 0 {
                    context = Some(window[window.len() - overlap - 1]);
                }
                carry.clear();
                carry.extend_from_slice(&window[window.len() - overlap..]);
            } else {
                // Carry grows (window not yet longer than overlap); the byte
                // before it is unchanged.
                carry = window;
            }
        }
        if matched && probed >= BINARY_PROBE {
            return Ok(true);
        }
    }
}

/// Whether `window` contains the matcher's needle. `left_context` is the
/// byte just before `window` (`None` = stream start); `right_is_stream_end`
/// marks `window`'s right edge as end-of-stream (a word boundary).
fn window_match(
    window: &[u8],
    matcher: &ContentMatcher,
    left_context: Option<u8>,
    right_is_stream_end: bool,
) -> bool {
    let len = matcher.finder.len();
    let mut from = 0usize;
    while let Some(pos) = matcher.finder.find_at(window, from) {
        if !matcher.whole_words {
            return true;
        }
        let left_ok = if pos > 0 {
            !is_word_byte(window[pos - 1])
        } else {
            left_context.is_none_or(|b| !is_word_byte(b))
        };
        // Right edge undecidable mid-stream (more bytes may follow);
        // the match survives in the carry and is retried next window.
        let right_ok = if pos + len < window.len() {
            !is_word_byte(window[pos + len])
        } else {
            right_is_stream_end
        };
        if left_ok && right_ok {
            return true;
        }
        from = pos + 1;
    }
    false
}

/// A literal byte needle, compiled once and searched many times.
///
/// Shared by find-content and viewer search so both surfaces use the same
/// ASCII-only case folding rule. The search runs on `regex::bytes`, whose
/// pure-literal patterns are SIMD scans (measured 3–4.5 GB/s against
/// ~200 MB/s for the per-position compare this replaced).
pub(crate) struct LiteralFinder {
    needle: Vec<u8>,
    case_sensitive: bool,
    /// `None` for the empty needle, or when the regex refuses the pattern
    /// (a needle past its size limit) — both fall back to the plain scan.
    compiled: Option<Regex>,
}

impl LiteralFinder {
    pub(crate) fn new(needle: &[u8], case_sensitive: bool) -> Self {
        let compiled = (!needle.is_empty())
            .then(|| RegexBuilder::new(&literal_pattern(needle, case_sensitive)).build())
            .and_then(std::result::Result::ok);
        Self {
            needle: needle.to_vec(),
            case_sensitive,
            compiled,
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.needle.len()
    }

    /// The next match starting at or after `from`. Callers that need
    /// overlapping matches continue at `found + 1`.
    pub(crate) fn find_at(&self, haystack: &[u8], from: usize) -> Option<usize> {
        match &self.compiled {
            // `Regex::find_at` panics on a start past the end.
            Some(_) if from > haystack.len() => None,
            Some(regex) => regex.find_at(haystack, from).map(|found| found.start()),
            None => scan_literal(haystack, &self.needle, self.case_sensitive, from),
        }
    }

    #[cfg(test)]
    fn is_compiled(&self) -> bool {
        self.compiled.is_some()
    }
}

/// A Unicode-off pattern matching exactly `needle`'s bytes: ASCII
/// alphanumerics as themselves (so `(?i)` folds the letters, ASCII only),
/// every other byte as `\xNN` — never a metacharacter, and valid for bytes
/// that are not UTF-8 on their own.
fn literal_pattern(needle: &[u8], case_sensitive: bool) -> String {
    let mut pattern = String::from(if case_sensitive { "(?-u)" } else { "(?i-u)" });
    for &byte in needle {
        if byte.is_ascii_alphanumeric() {
            pattern.push(char::from(byte));
        } else {
            let _ = write!(pattern, "\\x{byte:02X}");
        }
    }
    pattern
}

fn bytes_equal(a: &[u8], b: &[u8], case_sensitive: bool) -> bool {
    if case_sensitive {
        a == b
    } else {
        a.eq_ignore_ascii_case(b)
    }
}

/// Per-position literal compare — the fallback when there is no compiled
/// pattern (empty needle, or one the regex size limit refused).
fn scan_literal(
    haystack: &[u8],
    needle: &[u8],
    case_sensitive: bool,
    from: usize,
) -> Option<usize> {
    if needle.is_empty() {
        return (from <= haystack.len()).then_some(from);
    }
    if needle.len() > haystack.len() || from > haystack.len() - needle.len() {
        return None;
    }
    (from..=haystack.len() - needle.len()).find(|&position| {
        bytes_equal(
            &haystack[position..position + needle.len()],
            needle,
            case_sensitive,
        )
    })
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

#[cfg(test)]
mod tests {
    use super::*;
    use helm_vfs::ReadSource;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    struct SliceSource {
        data: Vec<u8>,
        pos: usize,
        max_chunk: usize,
    }

    impl ReadSource for SliceSource {
        fn read_chunk(&mut self, buf: &mut [u8]) -> helm_vfs::Result<usize> {
            let cap = buf.len().min(self.max_chunk);
            let remain = self.data.len().saturating_sub(self.pos);
            let take = remain.min(cap);
            buf[..take].copy_from_slice(&self.data[self.pos..self.pos + take]);
            self.pos += take;
            Ok(take)
        }
    }

    fn handle(data: &[u8], max_chunk: usize) -> ReadHandle {
        ReadHandle::new(Box::new(SliceSource {
            data: data.to_vec(),
            pos: 0,
            max_chunk,
        }))
    }

    fn scan(handle: &mut ReadHandle, needle: &str, chunk_size: usize) -> bool {
        scan_with(handle, needle, chunk_size, ContentMatchOptions::default())
    }

    fn scan_with(
        handle: &mut ReadHandle,
        needle: &str,
        chunk_size: usize,
        options: ContentMatchOptions,
    ) -> bool {
        let matcher = ContentMatcher::new(needle, options);
        content_contains(handle, &matcher, chunk_size, || false).expect("scan")
    }

    /// The speed of the whole scan rests on this: a needle that silently
    /// fell back to the per-position compare would still pass every
    /// correctness test while running ~20x slower.
    #[test]
    fn literal_finder_compiles_every_non_empty_needle() {
        for needle in ["needle", "a.b(*[", "\\x41", "€uro", " ", "ÿ"] {
            for case_sensitive in [true, false] {
                assert!(
                    LiteralFinder::new(needle.as_bytes(), case_sensitive).is_compiled(),
                    "{needle:?} (case_sensitive={case_sensitive}) fell back to the plain scan"
                );
            }
        }
        // Raw non-UTF-8 bytes too (the viewer passes bytes, not text).
        assert!(LiteralFinder::new(&[0xFF, 0x00, b'a'], false).is_compiled());
    }

    #[test]
    fn literal_finder_treats_regex_syntax_as_literal_bytes() {
        let finder = LiteralFinder::new(b"a.b(*", true);
        assert_eq!(finder.find_at(b"axb(* a.b(*", 0), Some(6));
        let finder = LiteralFinder::new(b"\\x41", true);
        assert_eq!(finder.find_at(b"A \\x41", 0), Some(2));
    }

    #[test]
    fn literal_finder_folds_ascii_only() {
        let finder = LiteralFinder::new("€URO".as_bytes(), false);
        assert_eq!(finder.find_at("x€uro".as_bytes(), 0), Some(1));
        let finder = LiteralFinder::new("É".as_bytes(), false);
        assert_eq!(
            finder.find_at("é".as_bytes(), 0),
            None,
            "case folding stays ASCII-only"
        );
        let finder = LiteralFinder::new(b"Needle", true);
        assert_eq!(finder.find_at(b"needle Needle", 0), Some(7));
    }

    /// Viewer search walks every match by restarting at `found + 1`.
    #[test]
    fn literal_finder_finds_overlapping_matches_and_bounds_from() {
        let finder = LiteralFinder::new(b"aa", true);
        let hits = [0, 1, 2, 3, 4, 5].map(|from| finder.find_at(b"aaaa", from));
        assert_eq!(hits, [Some(0), Some(1), Some(2), None, None, None]);
        let empty = LiteralFinder::new(b"", true);
        assert_eq!(empty.find_at(b"ab", 1), Some(1));
        assert_eq!(empty.find_at(b"ab", 3), None);
    }

    /// git's rule: a NUL byte in the first 8 KiB makes the file binary —
    /// never a hit, wherever the needle sits and whatever the chunk size.
    #[test]
    fn a_nul_byte_in_the_first_8_kib_makes_the_file_binary() {
        let needle_then_nul = b"needle \0".to_vec();
        let nul_then_needle = b"\0 needle".to_vec();
        let mut nul_ending_the_probe = vec![b' '; BINARY_PROBE - 1];
        nul_ending_the_probe.push(0);
        nul_ending_the_probe.extend_from_slice(b"needle");
        let mut nul_past_the_probe = b"needle".to_vec();
        nul_past_the_probe.resize(BINARY_PROBE, b' ');
        nul_past_the_probe.push(0);
        for chunk in [1, 3, 64, 64 * 1024] {
            for binary in [&needle_then_nul, &nul_then_needle, &nul_ending_the_probe] {
                assert!(
                    !scan(&mut handle(binary, chunk), "needle", chunk),
                    "binary file matched at chunk size {chunk}"
                );
            }
            assert!(
                scan(&mut handle(&nul_past_the_probe, chunk), "needle", chunk),
                "a NUL past the probe leaves the file text (chunk size {chunk})"
            );
        }
    }

    /// Skipping is the point: a binary file costs one chunk, not a full read.
    #[test]
    fn a_binary_file_is_not_read_past_its_first_chunk() {
        struct Counting {
            data: Vec<u8>,
            pos: usize,
            read: Arc<AtomicUsize>,
        }
        impl ReadSource for Counting {
            fn read_chunk(&mut self, buf: &mut [u8]) -> helm_vfs::Result<usize> {
                let take = buf.len().min(self.data.len() - self.pos);
                buf[..take].copy_from_slice(&self.data[self.pos..self.pos + take]);
                self.pos += take;
                self.read.fetch_add(take, Ordering::SeqCst);
                Ok(take)
            }
        }
        let mut data = vec![0u8];
        data.resize(1 << 20, b'a');
        let read = Arc::new(AtomicUsize::new(0));
        let mut h = ReadHandle::new(Box::new(Counting {
            data,
            pos: 0,
            read: Arc::clone(&read),
        }));
        assert!(!scan(&mut h, "needle", 4096));
        assert_eq!(read.load(Ordering::SeqCst), 4096);
    }

    #[test]
    fn non_ascii_needle_matches_across_chunk_boundaries() {
        let data = "xx€UROyy".as_bytes();
        for chunk in 1..=data.len() {
            let mut h = handle(data, chunk);
            assert!(scan(&mut h, "€uro", chunk), "chunk size {chunk}");
        }
    }

    const CASE_SENSITIVE: ContentMatchOptions = ContentMatchOptions {
        case_sensitive: true,
        whole_words: false,
    };

    const WHOLE_WORDS: ContentMatchOptions = ContentMatchOptions {
        case_sensitive: false,
        whole_words: true,
    };

    #[test]
    fn finds_needle_inside_single_chunk() {
        let mut h = handle(b"hello needle world", 64);
        assert!(scan(&mut h, "needle", 64));
    }

    #[test]
    fn finds_needle_across_chunk_boundary() {
        let mut h = handle(b"xxNEEDLEyy", 4);
        assert!(scan(&mut h, "NEEDLE", 4));
    }

    #[test]
    fn misses_when_absent() {
        let mut h = handle(b"xxNExxEDLEyy", 4);
        assert!(!scan(&mut h, "NEEDLE", 4));
    }

    /// Regression: overlap carry used to slice a `String` with a byte length
    /// that can land mid-UTF-8 codepoint (`€` = 3 bytes, overlap = 1).
    #[test]
    fn overlap_carry_survives_multibyte_utf8_at_chunk_boundary() {
        // First 3-byte chunk is exactly `€`; needle "xy" → overlap 1.
        // String slicing at `len - 1` would panic mid-codepoint.
        let data = "€xy".as_bytes();
        let mut h = handle(data, 3);
        assert!(
            scan(&mut h, "xy", 3),
            "must still find needle after a multi-byte prefix chunk"
        );
    }

    #[test]
    fn cancel_between_chunks_aborts_without_match() {
        // Payload has the needle only after the first chunk; cancel fires
        // before the second read so a correct poll must not report a hit.
        let mut h = handle(b"xxxxNEEDLE", 4);
        let mut polls = 0usize;
        let matcher = ContentMatcher::new("NEEDLE", ContentMatchOptions::default());
        let found = content_contains(&mut h, &matcher, 4, || {
            polls += 1;
            // First poll (before first read) continues; subsequent polls cancel.
            polls > 1
        })
        .expect("scan");
        assert!(
            !found,
            "cancel observed between chunks must abort as non-match"
        );
    }

    #[test]
    fn case_insensitive_is_the_default() {
        let mut h = handle(b"xxNEEDLEyy", 4);
        assert!(scan(&mut h, "needle", 4), "default must fold ASCII case");
    }

    #[test]
    fn case_sensitive_requires_exact_bytes() {
        let mut h = handle(b"xxNEEDLEyy", 64);
        assert!(!scan_with(&mut h, "needle", 64, CASE_SENSITIVE));
        let mut h = handle(b"xxNEEDLEyy", 4);
        assert!(
            scan_with(&mut h, "NEEDLE", 4, CASE_SENSITIVE),
            "exact-case match must survive chunking"
        );
    }

    #[test]
    fn whole_words_rejects_embedded_matches() {
        let mut h = handle(b"concatenation", 64);
        assert!(!scan_with(&mut h, "cat", 64, WHOLE_WORDS));
        let mut h = handle(b"the cat sat", 64);
        assert!(scan_with(&mut h, "cat", 64, WHOLE_WORDS));
        // `_` and digits are word bytes: no boundary there.
        let mut h = handle(b"my_cat cat9", 64);
        assert!(!scan_with(&mut h, "cat", 64, WHOLE_WORDS));
    }

    #[test]
    fn whole_words_stream_edges_are_boundaries() {
        let mut h = handle(b"cat", 64);
        assert!(
            scan_with(&mut h, "cat", 64, WHOLE_WORDS),
            "start+end of stream count as boundaries"
        );
        let mut h = handle(b"a cat", 2);
        assert!(scan_with(&mut h, "cat", 2, WHOLE_WORDS));
    }

    /// Needle flush against a chunk end: the right boundary is undecidable
    /// until the next chunk (or EOF) arrives — both outcomes.
    #[test]
    fn whole_words_match_at_chunk_end_is_decided_by_next_chunk() {
        // "cat" ends chunk 1 (".cat"); next byte `9` is a word byte → not a
        // word match.
        let mut h = handle(b".cat9", 4);
        assert!(
            !scan_with(&mut h, "cat", 4, WHOLE_WORDS),
            "word byte after a chunk-end match must reject it"
        );
        // Same layout but the next byte is a boundary → match.
        let mut h = handle(b".cat.", 4);
        assert!(
            scan_with(&mut h, "cat", 4, WHOLE_WORDS),
            "boundary after a chunk-end match must accept it"
        );
        // Match flush against the very end of the stream.
        let mut h = handle(b".cat", 4);
        assert!(
            scan_with(&mut h, "cat", 4, WHOLE_WORDS),
            "stream end after a chunk-end match must accept it"
        );
    }

    /// Left boundary straddling the carry: the byte before the match lives in
    /// the previous chunk and must come from the remembered context.
    #[test]
    fn whole_words_left_boundary_uses_previous_chunk_context() {
        // Chunks "acat" | "." : at the second window the match sits at the
        // carry's start, so its left byte ('a') only exists as context.
        let mut h = handle(b"acat.", 4);
        assert!(
            !scan_with(&mut h, "cat", 4, WHOLE_WORDS),
            "left word byte remembered across chunks must reject the match"
        );
        let mut h = handle(b".cat.", 4);
        assert!(
            scan_with(&mut h, "cat", 4, WHOLE_WORDS),
            "left boundary remembered across chunks must accept the match"
        );
    }

    #[test]
    fn whole_words_honours_case_folding() {
        let mut h = handle(b"a Cat sat", 64);
        assert!(
            scan_with(&mut h, "cat", 64, WHOLE_WORDS),
            "whole-word must still fold ASCII case by default"
        );
    }
}
