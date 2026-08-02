//! Chunked content scan for find (overlapping reads, never `read_to_end`).

use helm_vfs::ReadHandle;

use crate::error::Result;

/// Scan `handle` for a UTF-8 substring `needle` using reads of at most
/// `chunk_size` bytes, retaining an overlap of `needle.len() - 1` bytes so a
/// match that straddles two chunks is still found.
///
/// Matching is a raw byte search for `needle.as_bytes()` (equivalent to a
/// UTF-8 substring search on valid text, and safe across chunk boundaries
/// that bisect multi-byte codepoints). Empty `needle` matches immediately
/// (caller should treat empty content pattern as "no content filter" before
/// calling).
///
/// `is_cancelled` is polled before each read so a find cancel mid-file can
/// abort without draining the rest of the stream. Cancel returns `Ok(false)`.
pub(crate) fn content_contains(
    handle: &mut ReadHandle,
    needle: &str,
    chunk_size: usize,
    mut is_cancelled: impl FnMut() -> bool,
) -> Result<bool> {
    if needle.is_empty() {
        return Ok(true);
    }
    let chunk_size = chunk_size.max(1);
    let needle_bytes = needle.as_bytes();
    let overlap = needle_bytes.len().saturating_sub(1);
    let mut carry: Vec<u8> = Vec::new();
    let mut buf = vec![0u8; chunk_size];

    loop {
        if is_cancelled() {
            return Ok(false);
        }
        let n = handle.read(&mut buf)?;
        if n == 0 {
            return Ok(false);
        }
        // Search window = overlap carry + this chunk (bytes; no UTF-8 slice).
        let mut window = Vec::with_capacity(carry.len().saturating_add(n));
        window.extend_from_slice(&carry);
        window.extend_from_slice(&buf[..n]);
        if contains_bytes(&window, needle_bytes) {
            return Ok(true);
        }
        // Keep a suffix long enough for the next chunk to complete a match.
        if overlap == 0 {
            carry.clear();
        } else if window.len() <= overlap {
            carry = window;
        } else {
            let start = window.len() - overlap;
            carry.clear();
            carry.extend_from_slice(&window[start..]);
        }
    }
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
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
        content_contains(handle, needle, chunk_size, || false).expect("scan")
    }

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
        let found = content_contains(&mut h, "NEEDLE", 4, || {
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
}
