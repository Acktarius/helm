//! Pure SMB assistance planning.
//!
//! This module prepares text for an OS-owned handoff. It never launches a
//! process, mounts a share, or handles credentials.

use std::net::IpAddr;

use thiserror::Error;

const MAX_DNS_NAME_BYTES: usize = 253;
const MAX_SHARE_BYTES: usize = 255;

/// Supported platform command styles for SMB assistance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmbMountOs {
    Linux,
    MacOs,
    Windows,
}

impl SmbMountOs {
    fn label(self) -> &'static str {
        match self {
            Self::Linux => "linux",
            Self::MacOs => "macos",
            Self::Windows => "windows",
        }
    }
}

/// A validated, non-secret OS handoff. Helm displays this plan but does not
/// execute its copyable command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmbMountPlan {
    /// Stable lowercase platform label.
    pub os: String,
    /// Canonical credential-free SMB URL.
    pub url: String,
    /// Copyable platform command for display only.
    pub command: String,
}

/// Validation or platform-selection failures from SMB assistance planning.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SmbMountError {
    /// The host is not a bounded DNS name or IP address.
    #[error("invalid SMB host `{host}`: {reason}")]
    InvalidHost { host: String, reason: String },
    /// The share is not a safe single path segment.
    #[error("invalid SMB share `{share}`: {reason}")]
    InvalidShare { share: String, reason: String },
    /// This build target has no supported SMB assistance plan.
    #[error("SMB assistance is not supported on this operating system")]
    UnsupportedOs,
}

/// Plan an SMB handoff for the current build target.
pub fn plan_smb_mount(host: &str, share: &str) -> Result<SmbMountPlan, SmbMountError> {
    let os = current_os().ok_or(SmbMountError::UnsupportedOs)?;
    plan_smb_mount_for(os, host, share)
}

/// Plan an SMB handoff using one supported platform's exact command style.
///
/// This explicit form keeps all three platform contracts testable on every
/// build host. Production callers use [`plan_smb_mount`].
pub fn plan_smb_mount_for(
    os: SmbMountOs,
    host: &str,
    share: &str,
) -> Result<SmbMountPlan, SmbMountError> {
    let validated_host = validate_host(host)?;
    validate_share(share)?;
    if os == SmbMountOs::Windows {
        validate_windows_share(share)?;
    }

    let encoded_share = encode_url_segment(share);
    let url = format!("smb://{}/{encoded_share}", validated_host.url);
    let command = match os {
        SmbMountOs::Linux => format!("gio mount '{url}'"),
        SmbMountOs::MacOs => format!("open '{url}'"),
        SmbMountOs::Windows => {
            format!(r#"explorer.exe "\\{}\{share}""#, validated_host.windows_unc)
        }
    };
    Ok(SmbMountPlan {
        os: os.label().to_owned(),
        url,
        command,
    })
}

fn current_os() -> Option<SmbMountOs> {
    #[cfg(target_os = "linux")]
    {
        Some(SmbMountOs::Linux)
    }
    #[cfg(target_os = "macos")]
    {
        Some(SmbMountOs::MacOs)
    }
    #[cfg(target_os = "windows")]
    {
        Some(SmbMountOs::Windows)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        None
    }
}

struct ValidatedHost {
    url: String,
    windows_unc: String,
}

fn validate_host(host: &str) -> Result<ValidatedHost, SmbMountError> {
    let invalid = |reason: &str| SmbMountError::InvalidHost {
        host: host.to_owned(),
        reason: reason.to_owned(),
    };
    if host.is_empty() {
        return Err(invalid("host is empty"));
    }
    if host.chars().any(char::is_control) {
        return Err(invalid("host contains a control character"));
    }

    if let Ok(address) = host.parse::<IpAddr>() {
        return Ok(match address {
            IpAddr::V4(address) => {
                let address = address.to_string();
                ValidatedHost {
                    url: address.clone(),
                    windows_unc: address,
                }
            }
            IpAddr::V6(address) => {
                let address = address.to_string();
                ValidatedHost {
                    url: format!("[{address}]"),
                    windows_unc: format!("{}.ipv6-literal.net", address.replace(':', "-")),
                }
            }
        });
    }

    let dns = host.strip_suffix('.').unwrap_or(host);
    if dns.is_empty()
        || dns.len() > MAX_DNS_NAME_BYTES
        || !dns.is_ascii()
        || dns.split('.').any(|label| {
            label.is_empty()
                || label.len() > 63
                || label.starts_with('-')
                || label.ends_with('-')
                || !label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
    {
        return Err(invalid("host must be a DNS name or IP address"));
    }
    Ok(ValidatedHost {
        url: host.to_owned(),
        windows_unc: host.to_owned(),
    })
}

fn validate_share(share: &str) -> Result<(), SmbMountError> {
    let invalid = |reason: &str| SmbMountError::InvalidShare {
        share: share.to_owned(),
        reason: reason.to_owned(),
    };
    if share.is_empty() {
        return Err(invalid("share is empty"));
    }
    if share.len() > MAX_SHARE_BYTES {
        return Err(invalid("share is longer than 255 UTF-8 bytes"));
    }
    if share.chars().any(char::is_control) {
        return Err(invalid("share contains a control character"));
    }
    if share.contains('/') || share.contains('\\') {
        return Err(invalid("share must be one path segment"));
    }
    if matches!(share, "." | "..") {
        return Err(invalid("share cannot be a relative path segment"));
    }
    if share.contains('"') {
        return Err(invalid("share contains a command delimiter"));
    }
    Ok(())
}

fn validate_windows_share(share: &str) -> Result<(), SmbMountError> {
    if share.chars().any(|character| {
        matches!(
            character,
            '"' | '\\'
                | '/'
                | '['
                | ']'
                | ':'
                | '|'
                | '<'
                | '>'
                | '+'
                | '='
                | ';'
                | ','
                | '*'
                | '?'
                | '%'
                | '!'
                | '^'
                | '&'
                | '('
                | ')'
        )
    }) {
        return Err(SmbMountError::InvalidShare {
            share: share.to_owned(),
            reason: "share contains a character unsafe for a Windows UNC command".to_owned(),
        });
    }
    Ok(())
}

fn encode_url_segment(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            use std::fmt::Write as _;
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}
