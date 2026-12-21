//! The export file (ADR-0052): a vault file made for carrying accounts, and optionally their
//! folders, to another copy of the app. It holds nothing that belongs to this device.

use ciborium::Value;

use super::container::{create, open};
use super::error::VaultError;
use super::kdf::KdfParams;
use super::model::{Entry, Folder, VaultData};
use super::rng::Rng;
use crate::secret::Secret;

const MARKER_KEY: &str = "export";
const MARKER_VALUE: &str = "mfa-provider/1";

/// What the person chose to put in the file besides the accounts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportOptions {
    /// Folders, and which account sits in which. Without them every account is outside any folder.
    pub folders: bool,
}

/// Writes the accounts of `data`, and with `options` the folders, into a file that `password`
/// opens. Nothing of this device (sync targets and keys, placements, history) is written.
///
/// # Errors
/// If key derivation or encryption fails.
pub fn write_export(
    data: &VaultData,
    options: ExportOptions,
    password: &str,
    params: KdfParams,
    rng: &mut dyn Rng,
) -> Result<Vec<u8>, VaultError> {
    let mut contents = VaultData::empty(data.created_at);
    contents.updated_at = data.updated_at;
    contents.entries = data
        .entries
        .iter()
        .map(|entry| copy(entry, options))
        .collect();
    if options.folders {
        contents.folders.clone_from(&data.folders);
    }
    contents
        .extra
        .insert(MARKER_KEY.to_owned(), Value::Text(MARKER_VALUE.to_owned()));
    let (_, file) = create(password, &contents, params, rng)?;
    Ok(file)
}

fn copy(entry: &Entry, options: ExportOptions) -> Entry {
    Entry {
        id: entry.id,
        otp_type: entry.otp_type.clone(),
        issuer: entry.issuer.clone(),
        account: entry.account.clone(),
        secret: Secret::new(entry.secret.as_bytes().to_vec()),
        params: entry.params.clone(),
        icon: entry.icon.clone(),
        tags: entry.tags.clone(),
        notes: entry.notes.clone(),
        folder: entry.folder.filter(|_| options.folders),
        created_at: entry.created_at,
        updated_at: entry.updated_at,
        extra: entry.extra.clone(),
    }
}

/// What an export file holds.
#[derive(Debug, PartialEq)]
pub struct ExportContents {
    pub entries: Vec<Entry>,
    pub folders: Vec<Folder>,
}

/// Opens an export file. Only accounts and folders come out, whatever else the file carries.
///
/// # Errors
/// If the file is damaged or unsupported, the password is wrong, or the file is a vault file and
/// not an export ([`VaultError::NotAnExport`]).
pub fn read_export(password: &str, file: &[u8]) -> Result<ExportContents, VaultError> {
    let (_, data) = open(password, file)?;
    if data.extra.get(MARKER_KEY) != Some(&Value::Text(MARKER_VALUE.to_owned())) {
        return Err(VaultError::NotAnExport);
    }
    Ok(ExportContents {
        entries: data.entries,
        folders: data.folders,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::model::Extra;
    use crate::vault::model::Placement;
    use crate::vault::test_support::CountingRng;
    use crate::vault::test_support::{entry, id, sync_state};

    fn cheap() -> KdfParams {
        KdfParams::MINIMUM
    }

    fn folder(number: u8, name: &str, parent: Option<u8>) -> Folder {
        Folder {
            id: id(number),
            name: name.into(),
            color: "blue".into(),
            icon: "briefcase".into(),
            parent: parent.map(id),
            created_at: 5,
            updated_at: 6,
            extra: Extra::new(),
        }
    }

    fn vault_with_folder() -> VaultData {
        let mut data = VaultData::empty(1);
        let mut inside = entry(1);
        inside.folder = Some(id(11));
        inside.notes = "keep me".into();
        inside.tags = vec!["work".into()];
        data.entries = vec![inside, entry(2)];
        data.folders = vec![folder(11, "Work", None), folder(12, "Mail", Some(11))];
        data
    }

    fn written(data: &VaultData, options: ExportOptions) -> Vec<u8> {
        write_export(
            data,
            options,
            "export password",
            cheap(),
            &mut CountingRng(1),
        )
        .unwrap()
    }

    #[test]
    fn accounts_and_folders_come_back_as_they_went() {
        let data = vault_with_folder();
        let file = written(&data, ExportOptions { folders: true });
        let read = read_export("export password", &file).unwrap();
        assert_eq!(read.entries, data.entries);
        assert_eq!(read.folders, data.folders);
    }

    #[test]
    fn without_folders_every_account_is_outside_any_folder() {
        let data = vault_with_folder();
        let file = written(&data, ExportOptions { folders: false });
        let read = read_export("export password", &file).unwrap();
        assert_eq!(read.entries.len(), 2);
        assert!(read.entries.iter().all(|entry| entry.folder.is_none()));
        assert_eq!(read.folders, vec![]);
        assert_eq!(read.entries[0].notes, "keep me");
    }

    #[test]
    fn nothing_of_this_device_is_written() {
        let mut data = vault_with_folder();
        data.syncs.push(sync_state("somewhere"));
        data.placements.insert(id(1), Placement::Local);
        let file = written(&data, ExportOptions { folders: true });
        let (_, raw) = open("export password", &file).unwrap();
        assert_eq!(raw.syncs.len(), 0);
        assert!(raw.placements.is_empty());
        assert!(raw.history.is_empty());
        assert_eq!(raw.tombstones.len(), 0);
    }

    #[test]
    fn a_wrong_password_opens_nothing() {
        let file = written(&vault_with_folder(), ExportOptions { folders: true });
        assert_eq!(read_export("other", &file), Err(VaultError::UnwrapFailed));
    }

    #[test]
    fn a_vault_file_is_not_an_export() {
        let (_, vault) = create(
            "export password",
            &vault_with_folder(),
            cheap(),
            &mut CountingRng(1),
        )
        .unwrap();
        assert_eq!(
            read_export("export password", &vault),
            Err(VaultError::NotAnExport)
        );
    }

    #[test]
    fn a_damaged_file_is_refused() {
        let mut file = written(&vault_with_folder(), ExportOptions { folders: true });
        let last = file.len() - 1;
        file[last] ^= 1;
        assert!(read_export("export password", &file).is_err());
    }

    #[test]
    fn the_seed_is_not_readable_in_the_file() {
        let data = vault_with_folder();
        let file = written(&data, ExportOptions { folders: true });
        let seed = data.entries[0].secret.as_bytes();
        assert!(!file.windows(seed.len()).any(|window| window == seed));
    }
}
