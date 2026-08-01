//! Archive sniffing and archive-backed [`VfsProvider`]s.

mod pack;
mod sevenz;
mod sniff;
mod tar;
mod zip;

pub use pack::{member_names_for_sources, pack_and_publish, pack_kind_from_name, PackInput};
pub use sevenz::SevenZArchiveProvider;
pub use sniff::{is_archive_extension, sniff_archive, ArchiveKind};
pub use tar::TarArchiveProvider;
pub use zip::ZipArchiveProvider;
