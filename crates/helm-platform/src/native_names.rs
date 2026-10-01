//! Lossless durable name encoding. Display strings never become operation paths.
use std::ffi::{OsStr, OsString};

/// Encode a non-UTF-8 component in the current platform's stable representation.
pub fn encode(name: &OsStr) -> (&'static str, String) {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        ("unix-bytes", hex(name.as_bytes()))
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let bytes: Vec<u8> = name.encode_wide().flat_map(u16::to_le_bytes).collect();
        ("windows-utf16le", hex(&bytes))
    }
}

/// Refuse another OS's raw identity rather than interpreting its lossy display.
pub fn decode(encoding: &str, value: &str) -> Result<OsString, String> {
    let bytes = unhex(value)?;
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        if encoding != "unix-bytes" {
            return Err("This path uses another operating system's native name encoding".into());
        }
        Ok(OsString::from_vec(bytes))
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt;
        if encoding != "windows-utf16le" || !bytes.len().is_multiple_of(2) {
            return Err("This path requires valid Windows UTF-16 components".into());
        }
        let units: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        Ok(OsString::from_wide(&units))
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(value: &str) -> Result<Vec<u8>, String> {
    if !value.len().is_multiple_of(2) || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("Native path component must contain complete hexadecimal bytes".into());
    }
    value
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            let digits = std::str::from_utf8(pair).map_err(|error| error.to_string())?;
            u8::from_str_radix(digits, 16).map_err(|error| error.to_string())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_name_round_trip_preserves_invalid_unicode() {
        #[cfg(unix)]
        let name = {
            use std::os::unix::ffi::OsStringExt;
            OsString::from_vec(vec![b'a', 0xff])
        };
        #[cfg(windows)]
        let name = {
            use std::os::windows::ffi::OsStringExt;
            OsString::from_wide(&[0x61, 0xd800])
        };
        assert!(name.to_str().is_none());
        let (encoding, value) = encode(&name);
        assert_eq!(decode(encoding, &value).expect("decode native name"), name);
        assert!(decode(encoding, "f").is_err());
        assert!(decode("unknown", &value).is_err());
    }
}
