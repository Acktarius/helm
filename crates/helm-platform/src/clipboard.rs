//! Bounded native clipboard payloads and single-use Cut accounting (ADR-0096).
use serde::{Deserialize, Serialize};
use std::path::{Component, Path};

pub const MAX_FILES: usize = 16_384;
pub const MAX_BYTES: usize = 8 * 1024 * 1024;
pub const PRIVATE_TARGET: &str = "application/x-helm-file-offer";
pub type Result<T> = std::result::Result<T, String>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Files {
    pub paths: Vec<String>,
    pub cut: bool,
}
impl Files {
    pub fn new(paths: Vec<String>, cut: bool) -> Result<Self> {
        if paths.is_empty() {
            return Err("The clipboard contains no files".into());
        }
        if paths.len() > MAX_FILES {
            return Err("Too many clipboard files; choose a smaller batch".into());
        }
        let mut bytes = 0usize;
        for path in &paths {
            bytes = bytes.saturating_add(path.len()).saturating_add(1);
            if bytes > MAX_BYTES {
                return Err("Clipboard data is too large; choose a smaller batch".into());
            }
            let parsed = Path::new(path);
            if path.contains('\0')
                || !parsed.is_absolute()
                || parsed
                    .components()
                    .any(|part| matches!(part, Component::CurDir | Component::ParentDir))
                || path
                    .split(std::path::MAIN_SEPARATOR)
                    .any(|part| part == "." || part == "..")
            {
                return Err(
                    "Clipboard files must be exact absolute OS paths without NUL or dot segments"
                        .into(),
                );
            }
        }
        Ok(Self { paths, cut })
    }
}

pub fn validate_text(text: &str) -> Result<()> {
    if text.len() > MAX_BYTES {
        return Err("Clipboard text is too large; choose a smaller batch".into());
    }
    if text.contains('\0') {
        return Err("Clipboard text contains NUL".into());
    }
    Ok(())
}

#[cfg(target_os = "linux")]
pub fn encode_uris(files: &Files) -> Result<String> {
    use gio::prelude::FileExt;
    let mut list = String::new();
    for path in &files.paths {
        let uri = gio::File::for_path(path).uri();
        // URI list and GNOME list both carry the same encoded paths.
        if list
            .len()
            .saturating_add(uri.len())
            .saturating_add(2)
            .saturating_mul(2)
            .saturating_add(256)
            > MAX_BYTES
        {
            return Err("Encoded clipboard data is too large; choose a smaller batch".into());
        }
        list.push_str(&uri);
        list.push_str("\r\n");
    }
    Ok(list)
}

/// Refuse malformed URI text before an OS URL constructor can normalize it.
pub fn validate_file_uri(uri: &str) -> Result<()> {
    if uri.len() > MAX_BYTES {
        return Err("Clipboard URI is too large; choose a smaller batch".into());
    }
    if !(uri.starts_with("file:///") || uri.starts_with("file://localhost/"))
        || uri
            .bytes()
            .any(|b| b <= 32 || b == 127 || b == b'?' || b == b'#')
    {
        return Err(
            "Clipboard contains an invalid or non-local file URI; copy files locally first".into(),
        );
    }
    let mut bytes = uri.bytes();
    while let Some(byte) = bytes.next() {
        if byte == b'%'
            && !(bytes.next().is_some_and(|b| b.is_ascii_hexdigit())
                && bytes.next().is_some_and(|b| b.is_ascii_hexdigit()))
        {
            return Err("Clipboard contains an invalid percent escape".into());
        }
    }
    Ok(())
}

#[cfg(target_os = "linux")]
pub fn decode_uris(data: &[u8], cut: bool) -> Result<Files> {
    if data.len() > MAX_BYTES {
        return Err("Clipboard data is too large; choose a smaller batch".into());
    }
    let text = std::str::from_utf8(data).map_err(|_| "Clipboard data is not exact UTF-8")?;
    let mut paths = Vec::new();
    for uri in text
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
    {
        if paths.len() == MAX_FILES {
            return Err("Too many clipboard files; choose a smaller batch".into());
        }
        validate_file_uri(uri)?;
        let (path, host) = glib::filename_from_uri(uri).map_err(|e| e.to_string())?;
        if host.is_some_and(|host| host.as_str() != "localhost") {
            return Err("Remote clipboard URI is not an OS-mounted path".into());
        }
        paths.push(
            path.to_str()
                .ok_or("Clipboard filename is not exact UTF-8")?
                .to_owned(),
        );
    }
    Files::new(paths, cut)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadDecision {
    Available,
    Consumed(u64),
}
#[derive(Debug, Clone)]
struct Observed {
    epoch: u64,
    cut: bool,
    owned: Option<String>,
}
#[derive(Debug, Clone)]
struct Consumed {
    offer: Observed,
    job: u64,
}
#[derive(Debug, Default)]
pub struct CutTracker {
    next: u64,
    pending: Option<(u64, Option<Observed>)>,
    consumed: Option<Consumed>,
}
impl CutTracker {
    pub fn begin(&mut self) -> Result<u64> {
        if self.pending.is_some() {
            return Err("A clipboard action is already pending".into());
        }
        self.next = self.next.wrapping_add(1);
        self.pending = Some((self.next, None));
        Ok(self.next)
    }
    pub fn observe(
        &mut self,
        lease: u64,
        epoch: u64,
        cut: bool,
        owned: Option<String>,
    ) -> Result<ReadDecision> {
        if self.pending.as_ref().map(|p| p.0) != Some(lease) {
            return Err("Clipboard request expired".into());
        }
        if let Some(consumed) = &self.consumed {
            if cut && consumed.offer.epoch == epoch {
                let job = consumed.job;
                self.pending = None;
                return Ok(ReadDecision::Consumed(job));
            }
        }
        self.pending = Some((lease, Some(Observed { epoch, cut, owned })));
        Ok(ReadDecision::Available)
    }
    pub fn finish(&mut self, lease: u64, job: Option<u64>) -> Result<()> {
        if self.pending.as_ref().map(|p| p.0) != Some(lease) {
            return Err("Clipboard request expired".into());
        }
        if let Some((_, Some(offer))) = self.pending.take() {
            if let Some(job) = job.filter(|_| offer.cut) {
                self.consumed = Some(Consumed { offer, job });
            }
        }
        Ok(())
    }
    pub fn clear_candidate(&self, epoch: u64, token: Option<&str>) -> Option<u64> {
        self.consumed
            .as_ref()
            .filter(|c| {
                c.offer.epoch == epoch && token.is_some() && c.offer.owned.as_deref() == token
            })
            .map(|c| c.job)
    }

    /// Whether the Cut offer Helm consumed is no longer the clipboard's
    /// owner — another application has replaced it.
    ///
    /// The exact complement of [`Self::clear_candidate`] over the same two
    /// facts: there IS a consumed offer, and the clipboard's current identity
    /// is not the one it was written under. `false` when Helm holds no
    /// consumed offer at all, which says nothing about the clipboard either
    /// way, so a caller cannot mistake "nothing to say" for "it was taken".
    ///
    /// Why it exists: the two cases are indistinguishable from
    /// `clear_candidate`'s `None`, and only one of them means the product
    /// state describing that offer (core's pending-cut rows) is now wrong —
    /// `file-interchange`'s "outstanding sources SHALL remain identifiable
    /// until the offer is replaced or cleared".
    pub fn offer_lost(&self, epoch: u64, token: Option<&str>) -> bool {
        self.consumed.as_ref().is_some_and(|c| {
            c.offer.epoch != epoch || token.is_none() || c.offer.owned.as_deref() != token
        })
    }
}

#[derive(Debug, Deserialize)]
pub enum Write {
    Files(Files),
    Text(String),
}
impl Write {
    pub fn validate(self) -> Result<Self> {
        match self {
            Self::Files(files) => Ok(Self::Files(Files::new(files.paths, files.cut)?)),
            Self::Text(text) => {
                validate_text(&text)?;
                Ok(Self::Text(text))
            }
        }
    }
}
#[derive(Debug)]
pub struct NativeRead {
    pub files: Files,
    pub epoch: u64,
    pub owned: Option<String>,
}
pub type ReadCallback = Box<dyn FnOnce(Result<NativeRead>)>;

/// CF_HDROP's DROPFILES header and double-NUL-terminated UTF-16 list.
pub fn encode_dropfiles(paths: &[String]) -> Result<Vec<u8>> {
    if paths.is_empty() || paths.len() > MAX_FILES {
        return Err("Invalid clipboard file count; choose a smaller batch".into());
    }
    let size = paths.iter().try_fold(22usize, |size, path| {
        if path.contains('\0') {
            return Err("Clipboard path contains NUL".to_string());
        }
        let size = size.saturating_add(
            path.encode_utf16()
                .count()
                .saturating_add(1)
                .saturating_mul(2),
        );
        if size > MAX_BYTES {
            Err("Encoded clipboard data is too large; choose a smaller batch".into())
        } else {
            Ok(size)
        }
    })?;
    let mut out = Vec::with_capacity(size);
    for word in [20u32, 0, 0, 0, 1] {
        out.extend_from_slice(&word.to_le_bytes());
    }
    for path in paths {
        for word in path.encode_utf16().chain(std::iter::once(0)) {
            out.extend_from_slice(&word.to_le_bytes());
        }
    }
    out.extend_from_slice(&[0, 0]);
    Ok(out)
}
pub fn decode_dropfiles(data: &[u8]) -> Result<Vec<String>> {
    if data.len() < 24 || data.len() > MAX_BYTES {
        return Err("Invalid CF_HDROP size; choose a smaller batch".into());
    }
    let offset = u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize;
    if offset < 20 || offset >= data.len() || data[16..20] != 1u32.to_le_bytes() {
        return Err("CF_HDROP must contain exact Unicode filenames".into());
    }
    let mut paths = Vec::new();
    let mut name = Vec::new();
    let mut ended = false;
    for bytes in data[offset..].chunks_exact(2) {
        let word = u16::from_le_bytes([bytes[0], bytes[1]]);

        if word == 0 {
            if name.is_empty() {
                ended = true;
                break;
            }
            if paths.len() == MAX_FILES {
                return Err("Too many clipboard files; choose a smaller batch".into());
            }
            paths.push(
                String::from_utf16(&name).map_err(|_| "Clipboard filename is not exact Unicode")?,
            );
            name.clear();
        } else {
            name.push(word);
        }
    }
    if !ended || paths.is_empty() {
        return Err("Unterminated or empty CF_HDROP file list".into());
    }
    Ok(paths)
}

#[cfg(target_os = "windows")]
#[path = "clipboard/windows.rs"]
pub mod native;
#[cfg(target_os = "macos")]
#[path = "clipboard/macos.rs"]
pub mod native;

/// Preferred DropEffect is a DWORD; an HGLOBAL may contain allocation slack.
pub fn decode_drop_effect(data: &[u8]) -> Result<bool> {
    match data.get(..4) {
        Some([1, 0, 0, 0]) => Ok(false),
        Some([2, 0, 0, 0]) => Ok(true),
        _ => Err("Clipboard has an unsupported drop effect".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `clear_candidate` answering `None` means one of two very different
    /// things, and only one of them says the product state describing that
    /// offer is now wrong. `offer_lost` is the half that distinguishes them.
    #[test]
    fn a_lost_offer_is_told_apart_from_holding_no_offer_at_all() {
        // Everything below is derived from these three: the identity the
        // offer was written under, and the one that replaced it.
        let epoch = 10u64;
        let owner = "mine";
        let replacement = "someone-elses";
        assert_ne!(
            owner, replacement,
            "the fixture must have a real replacement"
        );

        let mut tracker = CutTracker::default();
        assert!(
            !tracker.offer_lost(epoch, Some(owner)),
            "holding no consumed offer says nothing about the clipboard"
        );

        let lease = tracker.begin().expect("a first request must begin");
        tracker
            .observe(lease, epoch, true, Some(owner.to_owned()))
            .expect("the offer must be observable");
        let job = 42u64;
        tracker
            .finish(lease, Some(job))
            .expect("the paste consumes it");

        assert!(!tracker.offer_lost(epoch, Some(owner)));
        assert_eq!(tracker.clear_candidate(epoch, Some(owner)), Some(job));

        // Another application replaced the offer: same clipboard, different
        // owner token.
        assert!(tracker.offer_lost(epoch, Some(replacement)));
        assert_eq!(tracker.clear_candidate(epoch, Some(replacement)), None);

        // A newer clipboard epoch is the same story.
        assert!(tracker.offer_lost(epoch + 1, Some(owner)));

        // And a platform that cannot report an owner at all cannot claim the
        // offer is still ours.
        assert!(tracker.offer_lost(epoch, None));
        assert_eq!(tracker.clear_candidate(epoch, None), None);
    }
}
