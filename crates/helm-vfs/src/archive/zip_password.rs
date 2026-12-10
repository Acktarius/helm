//! Password and integrity checks for a single ZIP member.

use std::io::{Cursor, Read};

use hmac::{KeyInit, Mac, SimpleHmac};
use sha1::Sha1;
use zeroize::Zeroizing;
use zip::read::{HasZipMetadata, ZipFile};
use zip::result::ZipError;
use zip::{AesMode, ZipArchive};

use super::zip::map_zip_error;
use crate::{ArchiveEncryptionMethod, ArchivePassword, Result, VPath, VfsError};

const AES_VERIFIER_LEN: usize = 2;
const AES_TAG_LEN: usize = 10;
const ZIP_CRYPTO_HEADER_LEN: usize = 12;

pub(super) struct EncryptedZipMember<'a> {
    aes_key_len: Option<usize>,
    payload: &'a [u8],
    end: u64,
    size: u64,
}

impl<'a> EncryptedZipMember<'a> {
    pub(super) fn unsupported_flags<R: Read>(file: &ZipFile<'_, R>) -> bool {
        // ZIP APPNOTE general-purpose bits for PKWARE strong encryption and
        // local headers masked by central directory encryption.
        file.get_metadata().flags & ((1 << 6) | (1 << 13)) != 0
    }

    pub(super) fn inspect<R: Read>(
        file: &ZipFile<'_, R>,
        bytes: &'a [u8],
        path: &VPath,
    ) -> Result<Option<Self>> {
        if Self::unsupported_flags(file) {
            return Err(VfsError::ArchiveEncryptionUnsupported {
                method: "PKWARE strong encryption",
            });
        }
        if !file.encrypted() {
            return Ok(None);
        }
        let aes_key_len = file.get_metadata().aes_mode.map(|(mode, _, _)| match mode {
            AesMode::Aes128 => 16,
            AesMode::Aes192 => 24,
            AesMode::Aes256 => 32,
        });
        let invalid = || VfsError::InvalidInput {
            message: format!("invalid encrypted ZIP member size at {path}"),
        };
        let start = file.data_start().ok_or_else(invalid)?;
        let end = start
            .checked_add(file.compressed_size())
            .ok_or_else(invalid)?;
        let start = usize::try_from(start).map_err(|_| invalid())?;
        let end_index = usize::try_from(end).map_err(|_| invalid())?;
        let min_len = aes_key_len.map_or(ZIP_CRYPTO_HEADER_LEN, |len| {
            len / 2 + AES_VERIFIER_LEN + AES_TAG_LEN
        });
        let payload = bytes
            .get(start..end_index)
            .filter(|payload| payload.len() >= min_len)
            .ok_or_else(invalid)?;
        Ok(Some(Self {
            aes_key_len,
            payload,
            end,
            size: file.size(),
        }))
    }

    pub(super) fn method(&self) -> ArchiveEncryptionMethod {
        if self.aes_key_len.is_some() {
            ArchiveEncryptionMethod::ZipAes
        } else {
            ArchiveEncryptionMethod::ZipCrypto
        }
    }

    pub(super) fn read(
        &self,
        mut archive: ZipArchive<Cursor<&[u8]>>,
        index: usize,
        password: &ArchivePassword,
        path: &VPath,
    ) -> Result<Vec<u8>> {
        let rejected = || VfsError::ArchivePasswordRejected {
            archive: path.clone(),
        };
        let password = password.expose_secret().as_bytes();
        let mut file = archive
            .by_index_decrypt(index, password)
            .map_err(|err| match err {
                ZipError::InvalidPassword => rejected(),
                _ => map_zip_error(&err, &path.display()),
            })?;
        // Read to EOF before exposing any bytes. The ZipCrypto header alone
        // accepts some wrong passwords. The codec also checks the member CRC.
        let mut content = Vec::new();
        file.read_to_end(&mut content).map_err(|_| rejected())?;
        drop(file);
        if content.len() as u64 != self.size {
            return Err(rejected());
        }
        if let Some(key_len) = self.aes_key_len {
            // The codec authenticates when it reads the whole ciphertext and
            // tag. Empty stored members or early codec EOF can leave it unread.
            if archive.into_inner().position() != self.end
                && !verify_aes_tag(self.payload, key_len, password)
            {
                return Err(rejected());
            }
        }
        Ok(content)
    }
}

fn verify_aes_tag(payload: &[u8], key_len: usize, password: &[u8]) -> bool {
    let (salt, rest) = payload.split_at(key_len / 2);
    let (_, ciphertext_and_tag) = rest.split_at(AES_VERIFIER_LEN);
    let (ciphertext, tag) = ciphertext_and_tag.split_at(ciphertext_and_tag.len() - AES_TAG_LEN);
    let mut keys = Zeroizing::new([0; 2 * 32 + AES_VERIFIER_LEN]);
    if pbkdf2::pbkdf2::<SimpleHmac<Sha1>>(
        password,
        salt,
        1_000,
        &mut keys[..2 * key_len + AES_VERIFIER_LEN],
    )
    .is_err()
    {
        return false;
    }
    let Ok(mut mac) = SimpleHmac::<Sha1>::new_from_slice(&keys[key_len..2 * key_len]) else {
        return false;
    };
    mac.update(ciphertext);
    mac.verify_truncated_left(tag).is_ok()
}
