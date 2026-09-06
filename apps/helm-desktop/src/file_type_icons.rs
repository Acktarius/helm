//! Themed file-type icons, from the platform port to the webview.
//!
//! The pane's icon controller (`frontend/src/panel/fileTypeIcons.ts`) enriches
//! its bounded visible window one *type* at a time, never one file at a time,
//! and calls [`resolve_file_type_icons`] through
//! `frontend/src/panel/fileTypeIconCatalog.ts`. Nothing here is keyed by a
//! path and nothing here touches the filesystem: each request carries the type
//! key the frontend already deduplicated on plus one real listing *name* of
//! that type, and `helm_platform`'s port derives the content type from that
//! name as text.
//!
//! Bytes cross, not paths: the webview cannot read theme directories, so a
//! resolved icon becomes a `data:` URL an `<img>` can render directly.
//!
//! "This type has no themed icon" and "this system has no icon theme" are both
//! ordinary answers here, not errors — the row keeps Helm's bundled artwork and
//! the user is told nothing. The only error this module can produce is Helm's
//! own batch bound, which the frontend never crosses.

use std::sync::{Arc, OnceLock};

use helm_platform::file_type_icons::{
    EntryKind, FileTypeIconCache, IconAnswer, IconFormat, IconSize, OsFileTypeIcons, ThemedIcon,
};
use serde::{Deserialize, Serialize};

/// Most distinct types one call may ask for.
///
/// The frontend's own batch is `ICON_BATCH_SIZE` (16); this is the bound Helm
/// enforces on its own side so a frontend bug cannot turn one IPC call into an
/// unbounded run of theme lookups.
pub const MAX_ICON_BATCH: usize = 32;

/// One type to resolve: the frontend's dedupe key, and one listing name of
/// that type for the platform to derive the content type from.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct FileTypeIconRequest {
    /// Opaque to this module — whatever the frontend keys its rows by.
    pub key: String,
    /// A real name from the listing. Only its final component is read, as
    /// text; it is never opened, stat-ed or resolved on disk.
    pub name: String,
}

/// One themed icon, keyed by the request that asked for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResolvedFileTypeIcon {
    /// The key the frontend asked under.
    pub key: String,
    /// A `data:` URL an `<img>` can render.
    pub src: String,
}

/// Helm's own bound, refused before the platform is asked.
///
/// Deliberately *not* the shape an unavailable theme takes: a missing icon
/// theme is an ordinary empty answer, while this is a caller error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error)]
#[error("{message}")]
pub struct FileTypeIconRefusal {
    /// Helm's own reason, shown to no one — the frontend keeps bundled art.
    pub message: String,
}

/// Resolve one bounded batch against `cache`.
///
/// Injectable so tests can assert exactly which content types and sizes reached
/// the platform. Types the theme cannot answer are simply absent from the
/// result; a theme that cannot be asked at all ends the batch early with
/// whatever was already resolved, and is not an error.
pub(crate) fn resolve_batch(
    cache: &FileTypeIconCache,
    requests: &[FileTypeIconRequest],
    size_px: u32,
) -> Result<Vec<ResolvedFileTypeIcon>, FileTypeIconRefusal> {
    if requests.len() > MAX_ICON_BATCH {
        return Err(FileTypeIconRefusal {
            message: format!(
                "{} file types asked for at once; Helm resolves at most {MAX_ICON_BATCH} per call",
                requests.len()
            ),
        });
    }
    let size = IconSize::clamped(size_px);
    let mut resolved = Vec::with_capacity(requests.len());
    for request in requests {
        if request.key.is_empty() || request.name.is_empty() {
            continue;
        }
        match cache.icon_for(&request.name, EntryKind::File, size) {
            Ok(IconAnswer::Icon(icon)) => {
                if let Some(src) = data_url(&icon) {
                    resolved.push(ResolvedFileTypeIcon {
                        key: request.key.clone(),
                        src,
                    });
                }
            }
            Ok(IconAnswer::None) => {}
            // The theme is unavailable, not silent about one type: asking for
            // the rest of the batch would repeat the same bounded native call
            // for every remaining type and get the same answer.
            Err(_) => break,
        }
    }
    Ok(resolved)
}

/// The `data:` URL for a resolved icon, or `None` for a form the webview
/// cannot render directly.
///
/// `Rgba8` is raw pixels, which no `<img>` accepts and which nothing in Helm
/// encodes today; only the Windows and macOS adapters can produce it, and both
/// are unverified. Until one of them is real, such an answer is treated the
/// same way as "no themed icon for this type": the row keeps bundled artwork.
fn data_url(icon: &ThemedIcon) -> Option<String> {
    let mime = match icon.format {
        IconFormat::Svg => "image/svg+xml",
        IconFormat::Png => "image/png",
        IconFormat::Rgba8 { .. } => return None,
    };
    Some(format!("data:{mime};base64,{}", base64(&icon.data)))
}

const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard base64 with padding (RFC 4648 §4).
///
/// Written here rather than pulled in as a dependency: this is the only place
/// in the workspace that needs it, and it is eight lines against a well-known
/// specification with published test vectors.
fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = chunk.get(1).copied().map_or(0, u32::from);
        let b2 = chunk.get(2).copied().map_or(0, u32::from);
        let packed = (b0 << 16) | (b1 << 8) | b2;
        // 3 bytes carry 4 symbols, 2 bytes carry 3, 1 byte carries 2; the
        // remainder of the quantum is padding.
        let symbols = chunk.len() + 1;
        for shift in [18, 12, 6, 0].into_iter().take(symbols) {
            out.push(char::from(
                BASE64_ALPHABET[((packed >> shift) & 0x3f) as usize],
            ));
        }
        for _ in symbols..4 {
            out.push('=');
        }
    }
    out
}

/// The process-wide cache in front of the running system's icon theme.
///
/// One cache, not one per window: the whole point of keying on type is that
/// every pane in every window asks the same small set of questions.
fn shared_cache() -> &'static FileTypeIconCache {
    static CACHE: OnceLock<FileTypeIconCache> = OnceLock::new();
    CACHE.get_or_init(|| FileTypeIconCache::new(Arc::new(OsFileTypeIcons::default())))
}

/// Resolve themed icons for a bounded batch of file types.
///
/// Called by `frontend/src/panel/fileTypeIconCatalog.ts`'s `resolveThemed`,
/// which is the pane icon controller's themed channel. An empty result is
/// ordinary: every row it does not answer keeps Helm's bundled artwork.
#[tauri::command]
pub async fn resolve_file_type_icons(
    requests: Vec<FileTypeIconRequest>,
    size_px: u32,
) -> Result<Vec<ResolvedFileTypeIcon>, FileTypeIconRefusal> {
    // Theme lookups read files; the port bounds them, but they still must not
    // run on the webview's thread.
    tauri::async_runtime::spawn_blocking(move || resolve_batch(shared_cache(), &requests, size_px))
        .await
        .unwrap_or_else(|error| {
            Err(FileTypeIconRefusal {
                message: format!("the icon request ended without an answer: {error}"),
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use helm_platform::file_type_icons::{ContentType, FakeFileTypeIcons, FileTypeIconSource};

    const SIZE_PX: u32 = 48;

    fn request(key: &str, name: &str) -> FileTypeIconRequest {
        FileTypeIconRequest {
            key: key.to_owned(),
            name: name.to_owned(),
        }
    }

    fn cache_over(fake: Arc<FakeFileTypeIcons>) -> FileTypeIconCache {
        let source: Arc<dyn FileTypeIconSource> = fake;
        FileTypeIconCache::new(source)
    }

    #[test]
    fn the_name_the_frontend_sent_is_what_the_platform_derives_the_type_from() {
        let fake = Arc::new(FakeFileTypeIcons::available().with_icon(
            "test/rs",
            "text-rust",
            IconFormat::Svg,
            b"<svg/>".to_vec(),
        ));
        let cache = cache_over(Arc::clone(&fake));

        let resolved = resolve_batch(&cache, &[request("rs", "src/main.rs")], SIZE_PX)
            .expect("a batch inside Helm's bound is not refused");

        assert_eq!(
            fake.resolved(),
            vec![(ContentType::new("test/rs"), SIZE_PX)],
            "exactly one type, at the requested size, reached the platform"
        );
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].key, "rs");
    }

    #[test]
    fn an_svg_icon_crosses_as_a_base64_svg_data_url() {
        let fake = Arc::new(FakeFileTypeIcons::available().with_icon(
            "test/rs",
            "text-rust",
            IconFormat::Svg,
            b"<svg/>".to_vec(),
        ));
        let cache = cache_over(fake);

        let resolved = resolve_batch(&cache, &[request("rs", "main.rs")], SIZE_PX)
            .expect("a batch inside Helm's bound is not refused");

        assert_eq!(
            resolved,
            vec![ResolvedFileTypeIcon {
                key: "rs".to_owned(),
                // `printf '<svg/>' | base64`
                src: "data:image/svg+xml;base64,PHN2Zy8+".to_owned(),
            }]
        );
    }

    #[test]
    fn a_png_icon_crosses_as_a_base64_png_data_url() {
        let fake = Arc::new(FakeFileTypeIcons::available().with_icon(
            "test/png",
            "image-png",
            IconFormat::Png,
            b"\x89PNG\r\n\x1a\n".to_vec(),
        ));
        let cache = cache_over(fake);

        let resolved = resolve_batch(&cache, &[request("png", "logo.png")], SIZE_PX)
            .expect("a batch inside Helm's bound is not refused");

        assert_eq!(
            resolved,
            vec![ResolvedFileTypeIcon {
                key: "png".to_owned(),
                // `printf '\x89PNG\r\n\x1a\n' | base64`
                src: "data:image/png;base64,iVBORw0KGgo=".to_owned(),
            }]
        );
    }

    #[test]
    fn raw_pixels_are_left_to_bundled_artwork_rather_than_sent_unrenderable() {
        let fake = Arc::new(FakeFileTypeIcons::available().with_icon(
            "test/ico",
            "image-ico",
            IconFormat::Rgba8 {
                width: 1,
                height: 1,
            },
            vec![1, 2, 3, 4],
        ));
        let cache = cache_over(fake);

        let resolved = resolve_batch(&cache, &[request("ico", "favicon.ico")], SIZE_PX)
            .expect("an unrenderable form is not a refusal");

        assert!(resolved.is_empty(), "{resolved:?}");
    }

    #[test]
    fn a_type_the_theme_cannot_answer_is_absent_rather_than_an_error() {
        let fake = Arc::new(
            FakeFileTypeIcons::available()
                .without_icon("test/xyz")
                .with_icon("test/rs", "text-rust", IconFormat::Svg, b"<svg/>".to_vec()),
        );
        let cache = cache_over(fake);

        let resolved = resolve_batch(
            &cache,
            &[request("xyz", "a.xyz"), request("rs", "b.rs")],
            SIZE_PX,
        )
        .expect("an unanswered type is ordinary, not a refusal");

        assert_eq!(
            resolved
                .iter()
                .map(|icon| icon.key.as_str())
                .collect::<Vec<_>>(),
            vec!["rs"]
        );
    }

    #[test]
    fn a_system_with_no_icon_theme_answers_nothing_and_reports_no_error() {
        let fake = Arc::new(FakeFileTypeIcons::unavailable("no icon theme on this seat"));
        let cache = cache_over(fake);

        let resolved = resolve_batch(&cache, &[request("rs", "main.rs")], SIZE_PX)
            .expect("an unavailable theme is ordinary operation, not an error");

        assert!(resolved.is_empty());
    }

    #[test]
    fn an_unavailable_theme_ends_the_batch_instead_of_asking_every_remaining_type() {
        let fake = Arc::new(FakeFileTypeIcons::unavailable("no icon theme on this seat"));
        let cache = cache_over(Arc::clone(&fake));

        let requests: Vec<FileTypeIconRequest> = (0..MAX_ICON_BATCH)
            .map(|i| request(&format!("t{i}"), &format!("f{i}.t{i}")))
            .collect();
        let resolved = resolve_batch(&cache, &requests, SIZE_PX).expect("still ordinary operation");

        assert!(resolved.is_empty());
        assert!(
            fake.resolved().is_empty(),
            "an unavailable platform records nothing: {:?}",
            fake.resolved()
        );
    }

    #[test]
    fn an_oversized_batch_is_refused_before_the_platform_is_asked() {
        let fake = Arc::new(FakeFileTypeIcons::available().with_icon(
            "test/rs",
            "text-rust",
            IconFormat::Svg,
            b"<svg/>".to_vec(),
        ));
        let cache = cache_over(Arc::clone(&fake));
        let requests: Vec<FileTypeIconRequest> = (0..=MAX_ICON_BATCH)
            .map(|i| request("rs", &format!("f{i}.rs")))
            .collect();

        let error = resolve_batch(&cache, &requests, SIZE_PX)
            .expect_err("Helm's own bound refuses before asking");

        assert!(
            error.message.contains(&MAX_ICON_BATCH.to_string()),
            "{error:?}"
        );
        assert!(
            fake.resolved().is_empty(),
            "a refusal must not have asked the platform: {:?}",
            fake.resolved()
        );
    }

    #[test]
    fn a_request_with_no_key_or_no_name_never_reaches_the_platform() {
        let fake = Arc::new(FakeFileTypeIcons::available().with_icon(
            "test/rs",
            "text-rust",
            IconFormat::Svg,
            b"<svg/>".to_vec(),
        ));
        let cache = cache_over(Arc::clone(&fake));

        let resolved = resolve_batch(
            &cache,
            &[
                request("", "main.rs"),
                request("rs", ""),
                request("rs", "main.rs"),
            ],
            SIZE_PX,
        )
        .expect("a batch inside Helm's bound is not refused");

        assert_eq!(resolved.len(), 1);
        assert_eq!(
            fake.resolved(),
            vec![(ContentType::new("test/rs"), SIZE_PX)],
            "only the well-formed request reached the platform"
        );
    }

    #[test]
    fn base64_matches_the_rfc_4648_test_vectors() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foob"), "Zm9vYg==");
        assert_eq!(base64(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn base64_encodes_every_byte_value_without_dropping_or_reordering_one() {
        let all: Vec<u8> = (0..=255u8).collect();
        let encoded = base64(&all);
        assert_eq!(encoded.len(), 344, "256 bytes pad to 344 characters");
        assert!(encoded.ends_with("/P3+/w=="), "{encoded}");
        assert!(
            encoded.starts_with("AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8gISIjJCUmJygpKissLS4v")
        );
    }
}
