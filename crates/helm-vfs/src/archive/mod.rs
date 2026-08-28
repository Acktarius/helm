//! Archive sniffing and archive-backed [`VfsProvider`]s.

mod pack;
#[cfg(feature = "unrar")]
mod rar;
mod sevenz;
mod sniff;
mod tar;
mod zip;

pub use pack::{
    member_names_for_sources, pack_and_publish, pack_and_publish_with_proof, pack_kind_from_name,
    PackInput, PackPublication,
};
#[cfg(feature = "unrar")]
pub use rar::RarArchiveProvider;
pub use sevenz::SevenZArchiveProvider;
pub use sniff::{is_archive_extension, sniff_archive, ArchiveKind};
pub use tar::TarArchiveProvider;
pub use zip::ZipArchiveProvider;
