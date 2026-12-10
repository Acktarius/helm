//! Archive sniffing and archive-backed [`VfsProvider`]s.

mod inspect;
mod pack;
#[cfg(feature = "unrar")]
mod rar;
mod sevenz;
mod sevenz_pack;
mod sniff;
mod tar;
mod tar_headers;
mod tar_index;
mod tar_stream;
mod verify;
mod walk;
mod zip;

pub use inspect::{
    inspect_archive_bytes, inspect_archive_from_provider, ArchiveInspectLimits,
    ArchiveInspectOutcome, ArchiveMemberInfo, ArchiveVisitor, MemberAction,
};
pub use pack::{
    member_names_for_sources, pack_and_publish, pack_and_publish_with_proof, pack_kind_from_name,
    PackInput, PackPublication,
};
#[cfg(feature = "unrar")]
pub use rar::RarArchiveProvider;
pub use sevenz::SevenZArchiveProvider;
pub use sniff::{is_archive_extension, sniff_archive, sniff_archive_bytes, ArchiveKind};
pub use tar::TarArchiveProvider;
pub use tar_index::ArchiveIndexStatus;
pub use verify::{verify_archive, ArchiveVerifyError, ArchiveVerifyFailure};
pub use walk::{ArchiveWalk, WalkMember};
pub use zip::ZipArchiveProvider;

use std::sync::Arc;

use crate::{Result, VPath, VfsProvider};

/// Build the browsing provider for a sniffed archive on its parent provider.
pub fn open_archive_provider(
    parent: Arc<dyn VfsProvider + Send + Sync>,
    path: VPath,
    kind: ArchiveKind,
) -> Result<Arc<dyn VfsProvider + Send + Sync>> {
    match kind {
        ArchiveKind::Zip => Ok(Arc::new(ZipArchiveProvider::new(parent, path))),
        ArchiveKind::Tar
        | ArchiveKind::TarGz
        | ArchiveKind::TarXz
        | ArchiveKind::TarZstd
        | ArchiveKind::TarBzip2 => Ok(Arc::new(TarArchiveProvider::new(parent, path, kind))),
        ArchiveKind::Iso => Err(crate::VfsError::Unsupported { op: "enter" }),
        ArchiveKind::SevenZ => Ok(Arc::new(SevenZArchiveProvider::new(parent, path))),
        #[cfg(feature = "unrar")]
        ArchiveKind::Rar => Ok(Arc::new(RarArchiveProvider::new(parent, path))),
        #[cfg(not(feature = "unrar"))]
        ArchiveKind::Rar => Err(crate::VfsError::Unsupported { op: "enter" }),
    }
}
