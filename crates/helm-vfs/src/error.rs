//! Typed VFS errors — fallible paths never panic.

use thiserror::Error;

/// Errors from [`crate::VfsProvider`] operations.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum VfsError {
    /// The provider does not support this operation.
    ///
    /// Callers MUST treat this as a typed capability miss — never a panic.
    #[error("unsupported VFS operation: {op}")]
    Unsupported {
        /// Operation name (`"read"`, `"watch"`, …).
        op: &'static str,
    },

    /// The path does not exist in this provider.
    #[error("path not found: {path}")]
    NotFound {
        /// Display form of the missing path.
        path: String,
    },

    /// The path already exists and the operation refuses to disturb it.
    ///
    /// Returned by [`crate::VfsProvider::mkdir`] onto any existing path, and
    /// by [`crate::VfsProvider::rename`] whose destination exists and whose
    /// [`crate::RenameOptions::overwrite`] is not set (or is set but the
    /// destination is a directory — those are never implicitly replaced).
    ///
    /// Mirrors [`std::io::ErrorKind::AlreadyExists`] so a real-filesystem
    /// provider maps the OS error mechanically instead of by message text.
    #[error("path already exists: {path}")]
    AlreadyExists {
        /// Display form of the existing path.
        path: String,
    },

    /// A non-recursive [`crate::VfsProvider::delete`] targeted a directory
    /// that still has entries. Nothing was removed.
    ///
    /// Distinct from [`Self::Other`] because callers genuinely branch on it:
    /// the operation engine's answer is "retry recursively, or ask the user",
    /// which it cannot decide by matching error text. Mirrors
    /// [`std::io::ErrorKind::DirectoryNotEmpty`].
    #[error("directory not empty: {path}")]
    DirectoryNotEmpty {
        /// Display form of the populated directory.
        path: String,
    },

    /// A path component that had to be a directory is not one — e.g.
    /// `mkdir /notes.txt/sub`, or listing a file.
    ///
    /// Mirrors [`std::io::ErrorKind::NotADirectory`] (`ENOTDIR`).
    #[error("not a directory: {path}")]
    NotADirectory {
        /// Display form of the offending path.
        path: String,
    },

    /// A path that had to be a file is a directory — e.g. reading or writing
    /// a directory.
    ///
    /// Mirrors [`std::io::ErrorKind::IsADirectory`] (`EISDIR`). Kept separate
    /// from [`Self::NotADirectory`] for the same reason `std` keeps them
    /// separate: "you named a file where a directory belongs" and "you named
    /// a directory where a file belongs" call for opposite remedies.
    #[error("is a directory: {path}")]
    IsADirectory {
        /// Display form of the offending path.
        path: String,
    },

    /// A rename cannot cross the boundary between the two paths, so the move
    /// has to be performed as a copy followed by a delete.
    ///
    /// Distinct from [`Self::Io`] because it is the one rename failure that is
    /// **not** a failure: the operation engine answers it by falling back
    /// rather than by reporting anything. Folded into `Io` it would be
    /// indistinguishable from a permission denial, and the engine would either
    /// retry every refused rename as a copy or none of them.
    ///
    /// Mirrors [`std::io::ErrorKind::CrossesDevices`] (`EXDEV`). A provider
    /// with no notion of devices never produces it.
    #[error("cannot rename across a boundary: {from} -> {to}")]
    CrossDevice {
        /// Display form of the source.
        from: String,
        /// Display form of the destination.
        to: String,
    },

    /// The arguments cannot be honoured whatever the medium contains — e.g.
    /// renaming a directory into its own descendant, or deleting the
    /// provider root.
    ///
    /// Mirrors [`std::io::ErrorKind::InvalidInput`] (`EINVAL`, which is
    /// exactly what `rename(2)` returns for the descendant case). Unlike
    /// [`Self::Other`] this is a *specified* outcome of a documented
    /// contract, so a caller may match on it.
    #[error("invalid operation: {message}")]
    InvalidInput {
        /// Human-readable description naming the paths involved.
        message: String,
    },

    /// SSH host key is unknown (not present in `known_hosts`).
    ///
    /// Raised by [`crate::SftpProvider::connect`] when
    /// `insecure_accept_any_host_key` is false, `accept_new_host_key` is
    /// false, and the server key is not present in the OpenSSH-format
    /// known_hosts file. Use `accept_new_host_key` to record it (TOFU).
    #[error("SSH host key not trusted for {host}:{port} (fingerprint {fingerprint})")]
    HostKeyUntrusted {
        /// Hostname or IP that presented the key.
        host: String,
        /// TCP port of the SSH connection.
        port: u16,
        /// SHA256 fingerprint of the presented key (for prompts / CLI).
        fingerprint: String,
    },

    /// SSH host key changed relative to the recorded `known_hosts` entry.
    ///
    /// Raised when the server presents a different key for the same host:port.
    /// `accept_new_host_key` MUST NOT overwrite a changed key.
    #[error("SSH host key mismatch for {host}:{port} (fingerprint {fingerprint})")]
    HostKeyMismatch {
        /// Hostname or IP that presented the key.
        host: String,
        /// TCP port of the SSH connection.
        port: u16,
        /// SHA256 fingerprint of the presented (new) key.
        fingerprint: String,
    },

    /// Other provider-level failure with actionable context.
    #[error("{message}")]
    Other {
        /// Human-readable failure description.
        message: String,
    },

    /// Underlying I/O failure that doesn't map to a more specific variant
    /// (e.g. permission denied, not-a-directory). [`std::io::Error`] isn't
    /// `PartialEq`/`Eq`/`Clone`, so the message is captured as a string.
    #[error("I/O error: {message}")]
    Io {
        /// Human-readable I/O failure description (includes the failing
        /// path when known).
        message: String,
    },

    /// [`crate::MountTable::resolve`] found no mount covering the path.
    #[error("no mount covers path: {path}")]
    NoMount {
        /// Display form of the unresolvable path.
        path: String,
    },
}

/// Result alias for VFS fallible paths.
pub type Result<T> = std::result::Result<T, VfsError>;
