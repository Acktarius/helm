//! Shared identity rules for validated environment-variable names.

/// Compare names as native environment lookup does: Windows uses ordinal
/// case-insensitive comparison; other platforms preserve exact spelling.
/// Reuse this policy for injected lookups and per-resolution snapshots.
pub fn names_equal(left: &str, right: &str) -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::Globalization::{CompareStringOrdinal, CSTR_EQUAL};

        let left: Vec<u16> = left.encode_utf16().collect();
        let right: Vec<u16> = right.encode_utf16().collect();
        // SAFETY: both UTF-16 buffers stay alive for the call; the binding passes
        // their lengths. Validated names are nonempty and at most 128 UTF-8 bytes.
        unsafe { CompareStringOrdinal(&left, &right, true) == CSTR_EQUAL }
    }
    #[cfg(not(windows))]
    {
        left == right
    }
}
