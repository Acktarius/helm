use std::io::Cursor;

use sevenz_rust::{SevenZArchiveEntry, SevenZWriter};

use crate::error::{Result, VfsError};

pub(super) fn encode_sevenz(members: &[(String, Vec<u8>)]) -> Result<Vec<u8>> {
    let mut writer = SevenZWriter::new(Cursor::new(Vec::new())).map_err(|err| VfsError::Io {
        message: format!("7z writer: {err}"),
    })?;
    for (name, data) in members {
        let mut entry = SevenZArchiveEntry::new();
        entry.name.clone_from(name);
        let source = (!data.is_empty()).then_some(data.as_slice());
        writer
            .push_archive_entry(entry, source)
            .map_err(|err| VfsError::Io {
                message: format!("7z member {name}: {err}"),
            })?;
    }
    writer
        .finish()
        .map(Cursor::into_inner)
        .map_err(|err| VfsError::Io {
            message: format!("7z finish: {err}"),
        })
}
