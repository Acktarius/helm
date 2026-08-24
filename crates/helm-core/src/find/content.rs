//! Chunked content scan for find (overlapping reads, never `read_to_end`).

use helm_vfs::ReadHandle;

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

/// Scan `handle` for a UTF-8 substring `needle` using reads of at most
/// `chunk_size` bytes, retaining an overlap so a match that straddles two
/// chunks is still found.
///
/// Matching is a byte search for `needle` (equivalent to a UTF-8 substring
/// search on valid text, and safe across chunk boundaries that bisect
/// multi-byte codepoints), refined by `options` (see
/// [`ContentMatchOptions`]). Empty `needle` matches immediately (caller
/// should treat empty content pattern as "no content filter" before
/// calling).
///
/// `is_cancelled` is polled before each read so a find cancel mid-file can
/// abort without draining the rest of the stream. Cancel returns `Ok(false)`.
pub(crate) fn content_contains(
    handle: &mut ReadHandle,
    needle: &str,
    chunk_size: usize,
    options: ContentMatchOptions,
    mut is_cancelled: impl FnMut() -> bool,
) -> Result<bool> {
    if needle.is_empty() {
        return Ok(true);
    }
    let chunk_size = chunk_size.max(1);
    let needle_bytes: Vec<u8> = if options.case_sensitive {
        needle.as_bytes().to_vec()
    } else {
        needle.bytes().map(|b| b.to_ascii_lowercase()).collect()
    };
    // Whole-word needs one extra byte of overlap: a match whose needle ends
    // exactly at a window's end has an undecidable right boundary until the
    // next chunk arrives, so the FULL match must survive in the carry.
    let overlap = if options.whole_words {
        needle_bytes.len()
    } else {
        needle_bytes.len().saturating_sub(1)
    };
    let mut carry: Vec<u8> = Vec::new();
    // Byte immediately before `carry` in the stream (`None` at stream start)
    // — the left word-boundary context for a match at the carry's first byte.
    let mut context: Option<u8> = None;
    let mut buf = vec![0u8; chunk_size];

    loop {
        if is_cancelled() {
            return Ok(false);
        }
        let n = handle.read(&mut buf)?;
        if n == 0 {
            // Stream end: the carry's right edge is a word boundary. Deferred
            // whole-word matches (needle flush against the last window's end)
            // sit at the carry's start and are decided here.
            return Ok(window_match(&carry, &needle_bytes, options, context, true));
        }
        // Search window = overlap carry + this chunk (bytes; no UTF-8 slice).
        let mut window = Vec::with_capacity(carry.len().saturating_add(n));
        window.extend_from_slice(&carry);
        window.extend_from_slice(&buf[..n]);
        if window_match(&window, &needle_bytes, options, context, false) {
            return Ok(true);
        }
        // Keep a suffix long enough for the next chunk to complete a match,
        // and remember the byte just before it for left-boundary checks.
        if window.len() > overlap {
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
}

/// Whether `window` contains `needle` under `options`. `left_context` is the
/// byte just before `window` (`None` = stream start); `right_is_stream_end`
/// marks `window`'s right edge as end-of-stream (a word boundary).
fn window_match(
    window: &[u8],
    needle: &[u8],
    options: ContentMatchOptions,
    left_context: Option<u8>,
    right_is_stream_end: bool,
) -> bool {
    let len = needle.len();
    let mut pos = 0usize;
    while pos.saturating_add(len) <= window.len() {
        let Some(found) = find_literal(window, needle, options.case_sensitive, pos) else {
            return false;
        };
        pos = found;
        if bytes_equal(&window[pos..pos + len], needle, options.case_sensitive) {
            if !options.whole_words {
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
        }
        pos += 1;
    }
    false
}

fn bytes_equal(a: &[u8], b: &[u8], case_sensitive: bool) -> bool {
    if case_sensitive {
        a == b
    } else {
        a.eq_ignore_ascii_case(b)
    }
}

/// Find the next literal byte match at or after `from`.
///
/// This is shared by find-content and viewer search so both surfaces use the
/// same ASCII-only case folding rule. Callers that need overlapping matches
/// continue at `found + 1`.
pub(crate) fn find_literal(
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
        content_contains(
            handle,
            needle,
            chunk_size,
            ContentMatchOptions::default(),
            || false,
        )
        .expect("scan")
    }

    fn scan_with(
        handle: &mut ReadHandle,
        needle: &str,
        chunk_size: usize,
        options: ContentMatchOptions,
    ) -> bool {
        content_contains(handle, needle, chunk_size, options, || false).expect("scan")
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
        let found = content_contains(&mut h, "NEEDLE", 4, ContentMatchOptions::default(), || {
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
