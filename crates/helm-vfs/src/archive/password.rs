//! Password requests and archive identity shared by providers and the session store.

use std::fmt;

use zeroize::Zeroizing;

use crate::VPath;

/// The archive identity used to look up a session password.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ArchiveKey {
    /// Absolute virtual path, including any outer archive.
    pub path: VPath,
    /// Size in bytes.
    pub size: u64,
    /// Modification time in Unix epoch seconds, if known.
    pub mtime: Option<i64>,
}

/// Session password lookup for archive providers.
pub trait ArchivePasswordSource: Send + Sync {
    /// Obtain an owned password for this version of the archive.
    fn password_for(&self, key: &ArchiveKey) -> Option<ArchivePassword>;

    /// Notify the source that this archive's password failed verification.
    fn rejected(&self, key: &ArchiveKey);

    /// Reject the password used by this read. Stores can preserve a newer
    /// password supplied while the read was in progress.
    fn reject_if_current(&self, key: &ArchiveKey, _password: &ArchivePassword) {
        self.rejected(key);
    }
}

/// An owned password whose buffer is zeroized on drop.
pub struct ArchivePassword(Zeroizing<String>);

impl ArchivePassword {
    /// Take ownership of the supplied password buffer.
    #[must_use]
    pub fn new(password: String) -> Self {
        Self(Zeroizing::new(password))
    }

    /// Borrow the password when passing it to an archive codec.
    #[must_use]
    pub fn expose_secret(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Display for ArchivePassword {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[REDACTED]")
    }
}

impl fmt::Debug for ArchivePassword {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// The part of an archive that requires a password.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchivePasswordScope {
    Headers,
    Members,
}

impl fmt::Display for ArchivePasswordScope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Headers => "headers",
            Self::Members => "members",
        })
    }
}

/// The encryption method for a password request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveEncryptionMethod {
    ZipCrypto,
    ZipAes,
    SevenZAes,
}

impl fmt::Display for ArchiveEncryptionMethod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::ZipCrypto => "ZipCrypto",
            Self::ZipAes => "WinZip AES",
            Self::SevenZAes => "7z AES",
        })
    }
}
