//! The sync file: header, master key locked by password and sync secret, encrypted body
//! (ADR-0018, ADR-0048, docs/specs/sync-format-v1.md).

use std::fmt;

use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};
use thiserror::Error;
use zeroize::Zeroizing;

use super::container::{array_at, decrypt, encrypt};
use super::error::VaultError;
use super::kdf::{derive_key, KdfParams, KEY_LENGTH, SALT_LENGTH};
use super::model::VaultData;
use super::payload;
use super::rng::{random_array, Rng};
use super::sync_secret::SyncSecret;

const MAGIC: &[u8; 8] = b"MFASYNC\0";
/// No name in the header.
const VERSION_1: u16 = 1;
/// The password slot is followed by the sync's name.
const VERSION_2: u16 = 2;
const KDF_ARGON2ID_HKDF: u8 = 1;
const AEAD_XCHACHA20_POLY1305: u8 = 1;
const KEK_INFO: &[u8] = b"mfa-provider sync v1 kek";

const NONCE_LENGTH: usize = 24;
const TAG_LENGTH: usize = 16;
const WRAPPED_KEY_LENGTH: usize = KEY_LENGTH + TAG_LENGTH;
pub const SYNC_ID_LENGTH: usize = 16;

const WRAP_AAD_END: usize = 77;
/// The password slot: everything the sync password and secret lock.
const SLOT_LENGTH: usize = 125;
/// Names are at most this long in characters, and in bytes what a length byte can hold.
pub const MAX_NAME_CHARS: usize = 64;
const MAX_NAME_BYTES: usize = 255;
const BODY_LENGTH_FIELD: usize = 4;
/// Longer files are no sync files; storage need not even load them.
pub const MAX_SYNC_FILE_LENGTH: usize = 64 * 1024 * 1024;

pub type SyncId = [u8; SYNC_ID_LENGTH];
/// Tells password locks apart: the SHA-256 of a header.
pub type LockId = [u8; 32];
pub type MasterKey = Zeroizing<[u8; KEY_LENGTH]>;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SyncFileError {
    #[error("not a sync file")]
    NotASyncFile,
    #[error("this sync file needs a newer version of the app")]
    Unsupported,
    #[error("the sync file's header is damaged")]
    InvalidHeader,
    #[error("wrong sync password or sync secret, or a damaged header")]
    UnwrapFailed,
    #[error("the sync file belongs to another master key")]
    OtherMasterKey,
    #[error("the sync file is damaged or has been altered")]
    Damaged,
    #[error(transparent)]
    Vault(#[from] VaultError),
}

/// Whether `name` is one a sync can have: trimmed, 1 to 64 characters, no control characters and
/// no invisible or direction-changing ones, which could make a name read as another (TASK-0073).
#[must_use]
pub fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.trim() == name
        && name.chars().count() <= MAX_NAME_CHARS
        && name.len() <= MAX_NAME_BYTES
        && !name
            .chars()
            .any(|c| c.is_control() || is_invisible_or_bidirectional(c))
}

/// Format characters (Unicode category Cf) that draw nothing or change the reading direction.
/// Variation selectors stay allowed: emoji need them.
fn is_invisible_or_bidirectional(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{061C}'
            | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{FEFF}'
            | '\u{E0000}'..='\u{E007F}'
    )
}

/// The part of a sync file that only a password change, a rename or a new master key rewrites:
/// the password slot, and the name (version 2).
#[derive(Clone, PartialEq, Eq)]
pub struct SyncHeader {
    slot: [u8; SLOT_LENGTH],
    name: Option<String>,
}

impl fmt::Debug for SyncHeader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SyncHeader(..)")
    }
}

impl SyncHeader {
    /// Locks `master_key` so that only `password` and `secret` together open it, and names the
    /// sync.
    ///
    /// # Errors
    /// [`SyncFileError::InvalidHeader`] for a name no sync can have; if key derivation or
    /// encryption fails.
    pub fn lock(
        password: &str,
        secret: &SyncSecret,
        sync_id: SyncId,
        name: &str,
        master_key: &MasterKey,
        params: KdfParams,
        rng: &mut dyn Rng,
    ) -> Result<Self, SyncFileError> {
        if !is_valid_name(name) {
            return Err(SyncFileError::InvalidHeader);
        }
        let salt = random_array::<SALT_LENGTH>(rng);
        let wrap_nonce = random_array::<NONCE_LENGTH>(rng);
        let mut header = [0_u8; SLOT_LENGTH];
        header[..8].copy_from_slice(MAGIC);
        header[8..10].copy_from_slice(&VERSION_2.to_be_bytes());
        header[10] = KDF_ARGON2ID_HKDF;
        header[11] = AEAD_XCHACHA20_POLY1305;
        header[12..28].copy_from_slice(&sync_id);
        header[28..32].copy_from_slice(&params.memory_kib().to_be_bytes());
        header[32..36].copy_from_slice(&params.iterations().to_be_bytes());
        header[36] = params.lanes();
        header[37..53].copy_from_slice(&salt);
        header[53..WRAP_AAD_END].copy_from_slice(&wrap_nonce);
        let kek = unlock_key(password, secret, &sync_id, &salt, params)?;
        let wrapped = encrypt(&kek, &wrap_nonce, &wrap_aad(&header), &**master_key)?;
        header[WRAP_AAD_END..].copy_from_slice(&wrapped[..WRAPPED_KEY_LENGTH]);
        Ok(Self {
            slot: header,
            name: Some(name.to_owned()),
        })
    }

    #[must_use]
    pub fn sync_id(&self) -> SyncId {
        array_at(&self.slot, 12)
    }

    /// What the sync is called; `None` in a version 1 file.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The same password slot under another name, in the current version. The slot is not
    /// touched, so no password is needed and the lock stays the same.
    ///
    /// # Errors
    /// [`SyncFileError::InvalidHeader`] for a name no sync can have.
    pub fn named(&self, name: &str) -> Result<Self, SyncFileError> {
        if !is_valid_name(name) {
            return Err(SyncFileError::InvalidHeader);
        }
        let mut slot = self.slot;
        slot[8..10].copy_from_slice(&VERSION_2.to_be_bytes());
        Ok(Self {
            slot,
            name: Some(name.to_owned()),
        })
    }

    /// Tells password locks apart. The name and the version are not part of it, so renaming
    /// or upgrading a file does not look like a new password.
    #[must_use]
    pub fn lock_id(&self) -> LockId {
        Sha256::digest(version_1_form(&self.slot)).into()
    }

    /// Everything before the body nonce, as written and as authenticated by the body.
    fn written(&self) -> Vec<u8> {
        let mut bytes = self.slot.to_vec();
        if let Some(name) = &self.name {
            let length = u8::try_from(name.len()).expect("a valid name fits a length byte");
            bytes.push(length);
            bytes.extend_from_slice(name.as_bytes());
        }
        bytes
    }

    /// A complete sync file with this header.
    ///
    /// # Errors
    /// If the data cannot be encoded or encryption fails.
    pub fn seal(
        &self,
        master_key: &MasterKey,
        revision: u64,
        data: &VaultData,
        rng: &mut dyn Rng,
    ) -> Result<Vec<u8>, SyncFileError> {
        let padded = payload::pad(&payload::encode_shared(data, revision)?);
        let nonce = random_array::<NONCE_LENGTH>(rng);
        let written = self.written();
        let body = encrypt(master_key, &nonce, &written, &padded)?;
        let length = u32::try_from(body.len()).map_err(|_| SyncFileError::InvalidHeader)?;
        let mut file =
            Vec::with_capacity(written.len() + NONCE_LENGTH + BODY_LENGTH_FIELD + body.len());
        file.extend_from_slice(&written);
        file.extend_from_slice(&nonce);
        file.extend_from_slice(&length.to_be_bytes());
        file.extend_from_slice(&body);
        Ok(file)
    }
}

/// A sync file that has been opened and authenticated.
#[derive(Debug)]
pub struct OpenedSyncFile {
    pub header: SyncHeader,
    pub revision: u64,
    pub data: VaultData,
}

struct Parsed<'a> {
    header: SyncHeader,
    params: KdfParams,
    body_nonce: [u8; NONCE_LENGTH],
    body: &'a [u8],
}

/// Opens a file with the master key a joined device already holds.
///
/// # Errors
/// [`SyncFileError::OtherMasterKey`] if the file has another sync id;
/// [`SyncFileError::Damaged`] if the header or body does not authenticate; or a malformed or
/// unsupported file.
pub fn open_with_master_key(
    sync_id: &SyncId,
    master_key: &MasterKey,
    file: &[u8],
) -> Result<OpenedSyncFile, SyncFileError> {
    let parsed = parse(file)?;
    if parsed.header.sync_id() != *sync_id {
        return Err(SyncFileError::OtherMasterKey);
    }
    open_body(parsed, master_key)
}

/// Opens a file the way a joining device does, and also returns its master key.
///
/// # Errors
/// [`SyncFileError::UnwrapFailed`] for a wrong password or secret (indistinguishable from a
/// tampered password slot); otherwise as [`open_with_master_key`].
pub fn open_with_password(
    password: &str,
    secret: &SyncSecret,
    file: &[u8],
) -> Result<(MasterKey, OpenedSyncFile), SyncFileError> {
    let parsed = parse(file)?;
    let slot = &parsed.header.slot;
    let kek = unlock_key(
        password,
        secret,
        &parsed.header.sync_id(),
        &array_at(slot, 37),
        parsed.params,
    )?;
    let unwrapped = decrypt(
        &kek,
        &array_at(slot, 53),
        &wrap_aad(slot),
        &slot[WRAP_AAD_END..],
    )
    .ok_or(SyncFileError::UnwrapFailed)?;
    let master_key = Zeroizing::new(
        <[u8; KEY_LENGTH]>::try_from(unwrapped.as_slice())
            .map_err(|_| SyncFileError::UnwrapFailed)?,
    );
    let opened = open_body(parsed, &master_key)?;
    Ok((master_key, opened))
}

/// A payload written by a newer version of the app is not damage: this app has to be updated
/// (ADR-0030). Anything else wrong with the payload is damage.
fn payload_problem(error: VaultError) -> SyncFileError {
    match error {
        VaultError::UnsupportedPayloadVersion(_) => SyncFileError::Unsupported,
        other => other.into(),
    }
}

fn open_body(parsed: Parsed<'_>, master_key: &MasterKey) -> Result<OpenedSyncFile, SyncFileError> {
    let padded = decrypt(
        master_key,
        &parsed.body_nonce,
        &parsed.header.written(),
        parsed.body,
    )
    .ok_or(SyncFileError::Damaged)?;
    let (revision, data) =
        payload::decode_shared(payload::unpad(&padded)?).map_err(payload_problem)?;
    Ok(OpenedSyncFile {
        header: parsed.header,
        revision,
        data,
    })
}

/// Checks everything that can be checked without a key, including the cost settings, before
/// anything is derived from an untrusted header.
fn parse(file: &[u8]) -> Result<Parsed<'_>, SyncFileError> {
    if !file.starts_with(MAGIC) {
        return Err(SyncFileError::NotASyncFile);
    }
    if file.len() > MAX_SYNC_FILE_LENGTH || file.len() <= SLOT_LENGTH {
        return Err(SyncFileError::InvalidHeader);
    }
    let version = u16::from_be_bytes(array_at(file, 8));
    if !(version == VERSION_1 || version == VERSION_2)
        || file[10] != KDF_ARGON2ID_HKDF
        || file[11] != AEAD_XCHACHA20_POLY1305
    {
        return Err(SyncFileError::Unsupported);
    }
    let (name, header_length) = read_name(file, version)?;
    let body_start = header_length + NONCE_LENGTH + BODY_LENGTH_FIELD;
    if file.len() < body_start {
        return Err(SyncFileError::InvalidHeader);
    }
    let params = KdfParams::new(
        u32::from_be_bytes(array_at(file, 28)),
        u32::from_be_bytes(array_at(file, 32)),
        file[36],
    )?;
    let length = usize::try_from(u32::from_be_bytes(array_at(
        file,
        header_length + NONCE_LENGTH,
    )))
    .map_err(|_| SyncFileError::InvalidHeader)?;
    if length < TAG_LENGTH || length > file.len() - body_start {
        return Err(SyncFileError::InvalidHeader);
    }
    Ok(Parsed {
        header: SyncHeader {
            slot: array_at(file, 0),
            name,
        },
        params,
        body_nonce: array_at(file, header_length),
        // Some storage leaves the old tail behind a shorter rewrite (ADR-0040).
        body: &file[body_start..body_start + length],
    })
}

/// The name of a version 2 file and where its header ends.
fn read_name(file: &[u8], version: u16) -> Result<(Option<String>, usize), SyncFileError> {
    if version == VERSION_1 {
        return Ok((None, SLOT_LENGTH));
    }
    let end = SLOT_LENGTH + 1 + usize::from(file[SLOT_LENGTH]);
    let name = file
        .get(SLOT_LENGTH + 1..end)
        .and_then(|bytes| std::str::from_utf8(bytes).ok())
        .filter(|name| is_valid_name(name))
        .ok_or(SyncFileError::InvalidHeader)?;
    Ok((Some(name.to_owned()), end))
}

/// What the sync is called, read without any key. `None` for a version 1 file.
///
/// # Errors
/// As [`file_fingerprint`].
pub fn file_name(file: &[u8]) -> Result<Option<String>, SyncFileError> {
    Ok(parse(file)?.header.name)
}

/// The slot as a version 1 file wrote it: the form the wrapped key and the lock id are bound to,
/// so that upgrading a file to version 2 does not need the sync password.
fn version_1_form(slot: &[u8; SLOT_LENGTH]) -> [u8; SLOT_LENGTH] {
    let mut form = *slot;
    form[8..10].copy_from_slice(&VERSION_1.to_be_bytes());
    form
}

fn wrap_aad(slot: &[u8; SLOT_LENGTH]) -> [u8; WRAP_AAD_END] {
    array_at(&version_1_form(slot), 0)
}

/// A short text that tells sync files with different locks apart, for two people or two
/// devices to compare by eye: eight hex digits of the header's hash, as `AB12-CD34`. The header
/// is readable without any key, so this reveals nothing; it is not a security check.
///
/// # Errors
/// [`SyncFileError::NotASyncFile`], [`SyncFileError::Unsupported`] or
/// [`SyncFileError::InvalidHeader`] if the bytes are no sync file this version can read.
pub fn file_fingerprint(file: &[u8]) -> Result<String, SyncFileError> {
    let lock = parse(file)?.header.lock_id();
    Ok(format!(
        "{:02X}{:02X}-{:02X}{:02X}",
        lock[0], lock[1], lock[2], lock[3]
    ))
}

/// Argon2id of the password, then bound to the sync secret and sync id with HKDF-SHA-256.
fn unlock_key(
    password: &str,
    secret: &SyncSecret,
    sync_id: &SyncId,
    salt: &[u8; SALT_LENGTH],
    params: KdfParams,
) -> Result<MasterKey, SyncFileError> {
    let stretched = derive_key(password, salt, params)?;
    let info = [KEK_INFO, sync_id].concat();
    Ok(hkdf_sha256(secret.as_bytes(), &*stretched, &info))
}

/// HKDF (RFC 5869) for one output block of 32 bytes.
fn hkdf_sha256(salt: &[u8], input: &[u8], info: &[u8]) -> MasterKey {
    let pseudo_random_key = Zeroizing::new(hmac_sha256(salt, &[input]));
    Zeroizing::new(hmac_sha256(&*pseudo_random_key, &[info, &[1]]))
}

fn hmac_sha256(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC takes keys of any length");
    for part in parts {
        mac.update(part);
    }
    mac.finalize().into_bytes().into()
}

#[cfg(test)]
mod tests {
    use std::fmt::Write;

    use super::*;
    use crate::vault::test_support::{sample_vault, CountingRng};

    const PASSWORD: &str = "a long sync passphrase";
    const SYNC_ID: SyncId = [7; SYNC_ID_LENGTH];

    fn secret() -> SyncSecret {
        SyncSecret::from_bytes([9; 16])
    }

    fn master_key() -> MasterKey {
        Zeroizing::new([5; KEY_LENGTH])
    }

    fn header() -> SyncHeader {
        SyncHeader::lock(
            PASSWORD,
            &secret(),
            SYNC_ID,
            "Work",
            &master_key(),
            KdfParams::MINIMUM,
            &mut CountingRng(0),
        )
        .unwrap()
    }

    fn file() -> Vec<u8> {
        header()
            .seal(&master_key(), 3, &sample_vault(), &mut CountingRng(100))
            .unwrap()
    }

    fn flipped(file: &[u8], index: usize) -> Vec<u8> {
        let mut copy = file.to_vec();
        copy[index] ^= 1;
        copy
    }

    fn with_key(file: &[u8]) -> Result<OpenedSyncFile, SyncFileError> {
        open_with_master_key(&SYNC_ID, &master_key(), file)
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().fold(String::new(), |mut text, byte| {
            write!(text, "{byte:02x}").expect("writing to a String cannot fail");
            text
        })
    }

    #[test]
    fn the_fingerprint_is_eight_hex_digits_and_the_same_for_the_same_file() {
        let fingerprint = file_fingerprint(&file()).unwrap();
        assert_eq!(fingerprint.len(), 9);
        assert!(
            fingerprint
                .chars()
                .all(|c| c == '-' || c.is_ascii_digit() || ('A'..='F').contains(&c)),
            "{fingerprint}"
        );
        assert_eq!(fingerprint.as_bytes()[4], b'-');
        assert_eq!(file_fingerprint(&file()).unwrap(), fingerprint);
    }

    #[test]
    fn a_new_body_under_the_same_lock_keeps_the_fingerprint() {
        let sealed_later = header()
            .seal(&master_key(), 4, &sample_vault(), &mut CountingRng(200))
            .unwrap();
        assert_eq!(
            file_fingerprint(&sealed_later).unwrap(),
            file_fingerprint(&file()).unwrap()
        );
    }

    #[test]
    fn a_new_password_changes_the_fingerprint() {
        let relocked = SyncHeader::lock(
            "another long sync passphrase",
            &secret(),
            SYNC_ID,
            "Work",
            &master_key(),
            KdfParams::MINIMUM,
            &mut CountingRng(0),
        )
        .unwrap()
        .seal(&master_key(), 3, &sample_vault(), &mut CountingRng(100))
        .unwrap();
        assert_ne!(
            file_fingerprint(&relocked).unwrap(),
            file_fingerprint(&file()).unwrap()
        );
    }

    #[test]
    fn what_is_no_sync_file_has_no_fingerprint() {
        assert_eq!(file_fingerprint(b"hello"), Err(SyncFileError::NotASyncFile));
        assert_eq!(
            file_fingerprint(&file()[..60]),
            Err(SyncFileError::InvalidHeader)
        );
    }

    #[test]
    fn hkdf_matches_the_first_block_of_rfc_5869_test_case_1() {
        let salt: Vec<u8> = (0x00..=0x0c).collect();
        let info: Vec<u8> = (0xf0..=0xf9).collect();
        let output = hkdf_sha256(&salt, &[0x0b; 22], &info);
        assert_eq!(
            hex(&*output),
            "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf"
        );
    }

    #[test]
    fn password_and_secret_together_open_the_file_and_give_the_master_key() {
        let (key, opened) = open_with_password(PASSWORD, &secret(), &file()).unwrap();
        assert_eq!(key, master_key());
        assert_eq!((opened.revision, opened.header), (3, header()));
        assert_eq!(opened.data, sample_vault());
    }

    #[test]
    fn neither_the_password_nor_the_secret_is_enough_alone() {
        let wrong_secret = SyncSecret::from_bytes([8; 16]);
        for (password, secret) in [(PASSWORD, wrong_secret), ("another passphrase", secret())] {
            assert_eq!(
                open_with_password(password, &secret, &file()).unwrap_err(),
                SyncFileError::UnwrapFailed
            );
        }
    }

    #[test]
    fn a_joined_device_needs_only_the_master_key() {
        let opened = with_key(&file()).unwrap();
        assert_eq!((opened.revision, opened.data), (3, sample_vault()));
    }

    #[test]
    fn another_sync_id_is_told_apart_from_damage() {
        let other = open_with_master_key(&[1; 16], &master_key(), &file());
        assert_eq!(other.unwrap_err(), SyncFileError::OtherMasterKey);
        let wrong_key = Zeroizing::new([6; KEY_LENGTH]);
        let damaged = open_with_master_key(&SYNC_ID, &wrong_key, &file());
        assert_eq!(damaged.unwrap_err(), SyncFileError::Damaged);
    }

    #[test]
    fn a_change_anywhere_in_the_header_or_body_is_noticed_by_a_joined_device() {
        let file = file();
        // Cost settings, salt, nonce, wrapped key, name, body nonce, length and body.
        for index in [
            31,
            35,
            37,
            52,
            53,
            76,
            77,
            124,
            125,
            126,
            129,
            130,
            153,
            154,
            158,
            file.len() - 1,
        ] {
            assert!(with_key(&flipped(&file, index)).is_err(), "byte {index}");
        }
    }

    #[test]
    fn the_password_slot_cannot_be_swapped_for_another_valid_one() {
        let other = SyncHeader::lock(
            "someone else's passphrase",
            &secret(),
            SYNC_ID,
            "Work",
            &master_key(),
            KdfParams::MINIMUM,
            &mut CountingRng(200),
        )
        .unwrap();
        let mut swapped = file();
        swapped[..SLOT_LENGTH].copy_from_slice(&other.slot);
        assert_eq!(with_key(&swapped).unwrap_err(), SyncFileError::Damaged);
    }

    #[test]
    fn a_payload_from_a_newer_app_is_a_matter_of_updating_not_of_damage() {
        assert_eq!(
            payload_problem(VaultError::UnsupportedPayloadVersion(3)),
            SyncFileError::Unsupported
        );
        assert!(matches!(
            payload_problem(VaultError::InvalidPayload("x".into())),
            SyncFileError::Vault(_)
        ));
    }

    #[test]
    fn foreign_newer_truncated_and_costly_files_are_refused_before_any_key_work() {
        let file = file();
        assert_eq!(
            with_key(b"MFAVAULT and more").unwrap_err(),
            SyncFileError::NotASyncFile
        );
        assert_eq!(
            with_key(&flipped(&file, 9)).unwrap_err(),
            SyncFileError::Unsupported
        );
        for length in [8, 100, 128, 157, 158, file.len() - 1] {
            assert_eq!(
                with_key(&file[..length]).unwrap_err(),
                SyncFileError::InvalidHeader,
                "length {length}"
            );
        }
        let mut costly = file;
        costly[28..32].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(matches!(
            with_key(&costly).unwrap_err(),
            SyncFileError::Vault(VaultError::InvalidKdfParams(_))
        ));
    }

    #[test]
    fn what_follows_the_declared_end_is_ignored() {
        let mut file = file();
        let clean = with_key(&file).unwrap();
        file.extend_from_slice(&[0xab; 1024]);
        let opened = with_key(&file).unwrap();
        assert_eq!((opened.revision, opened.data), (clean.revision, clean.data));
    }

    #[test]
    fn the_file_has_the_documented_layout() {
        let file = file();
        assert_eq!(&file[..12], b"MFASYNC\x00\x00\x02\x01\x01");
        assert_eq!(&file[12..28], &SYNC_ID);
        assert_eq!((file[125], &file[126..130]), (4, b"Work".as_slice()));
        let length = u32::from_be_bytes(file[154..158].try_into().unwrap()) as usize;
        assert_eq!(file.len(), 158 + length);
        assert_eq!(length % 1024, TAG_LENGTH);
    }

    fn version_1_file() -> Vec<u8> {
        let mut old = header();
        old.slot[8..10].copy_from_slice(&VERSION_1.to_be_bytes());
        old.name = None;
        old.seal(&master_key(), 3, &sample_vault(), &mut CountingRng(100))
            .unwrap()
    }

    #[test]
    fn the_name_can_be_read_without_any_key() {
        assert_eq!(file_name(&file()).unwrap().as_deref(), Some("Work"));
        assert_eq!(file_name(&version_1_file()).unwrap(), None);
    }

    #[test]
    fn a_version_1_file_is_still_read_with_a_key_or_a_password() {
        let old = version_1_file();
        assert_eq!(with_key(&old).unwrap().data, sample_vault());
        let (key, opened) = open_with_password(PASSWORD, &secret(), &old).unwrap();
        assert_eq!((key, opened.header.name()), (master_key(), None));
    }

    #[test]
    fn naming_a_version_1_file_needs_no_password_and_keeps_it_openable() {
        let old = open_with_master_key(&SYNC_ID, &master_key(), &version_1_file())
            .unwrap()
            .header;
        let named = old.named("Home").unwrap();
        assert_eq!(named.lock_id(), old.lock_id());
        let upgraded = named
            .seal(&master_key(), 4, &sample_vault(), &mut CountingRng(7))
            .unwrap();
        assert_eq!(file_name(&upgraded).unwrap().as_deref(), Some("Home"));
        assert_eq!(
            file_fingerprint(&upgraded).unwrap(),
            file_fingerprint(&version_1_file()).unwrap()
        );
        assert!(open_with_password(PASSWORD, &secret(), &upgraded).is_ok());
    }

    #[test]
    fn renaming_changes_the_name_but_not_the_lock() {
        let renamed = header().named("Home").unwrap();
        assert_eq!(renamed.name(), Some("Home"));
        assert_eq!(renamed.lock_id(), header().lock_id());
        let sealed = renamed
            .seal(&master_key(), 4, &sample_vault(), &mut CountingRng(7))
            .unwrap();
        assert_eq!(with_key(&sealed).unwrap().header.name(), Some("Home"));
        assert_eq!(
            file_fingerprint(&sealed).unwrap(),
            file_fingerprint(&file()).unwrap()
        );
    }

    #[test]
    fn a_name_no_sync_can_have_is_refused_everywhere() {
        let too_long = "x".repeat(MAX_NAME_CHARS + 1);
        for bad in [
            "",
            " padded",
            "line\nbreak",
            too_long.as_str(),
            "zero\u{200B}width",
            "evil\u{202E}gnp.exe",
            "isolate\u{2066}d",
            "bom\u{FEFF}",
            "soft\u{00AD}hyphen",
            "tag\u{E0041}",
        ] {
            assert!(!is_valid_name(bad), "{bad:?}");
            assert_eq!(header().named(bad), Err(SyncFileError::InvalidHeader));
        }
        assert!(
            is_valid_name("Home \u{1F3E0}\u{FE0F}"),
            "emoji keep working"
        );
        let mut forged = file();
        forged[126] = b'\n';
        assert_eq!(with_key(&forged).unwrap_err(), SyncFileError::InvalidHeader);
    }

    /// Pins the bytes: any change to this value is a change of format.
    #[test]
    fn golden_vector() {
        assert_eq!(
            hex(&Sha256::digest(file())),
            "7d141a651d20cbc927ee1e0135fcca4935954d175435ee927a5d3fdd29749a0f"
        );
    }
}
