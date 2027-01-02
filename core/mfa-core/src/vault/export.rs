//! The export file (ADR-0052): a vault file made for carrying accounts, and optionally their
//! folders and sync information, to another copy of the app. It holds nothing else of the device
//! that wrote it.

use std::collections::BTreeMap;

use ciborium::Value;

use super::container::{create, open};
use super::entries::clean_icon_image;
use super::entries::{EntryError, ImportOp};
use super::error::VaultError;
use super::folders::{check_look, clean_name, NewFolder};
use super::kdf::KdfParams;
use super::model::{Entry, EntryId, Folder, Placement, VaultData};
use super::rng::Rng;
use super::sync_state::SyncState;
use crate::otp::OtpRegistry;
use crate::secret::Secret;

const MARKER_KEY: &str = "export";
const MARKER_VALUE: &str = "mfa-provider/1";

/// What the person chose to put in the file besides the accounts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportOptions {
    /// Folders, and which account sits in which. Without them every account is outside any folder.
    pub folders: bool,
    /// The sync targets as they are, and which record is kept in which target's file
    /// (ADR-0052). Off by default: with it the file holds the keys to the sync files.
    pub sync: bool,
}

/// Writes the accounts of `data`, and with `options` the folders and the sync information, into
/// a file that `password` opens. Nothing else of this device (history, the device password, the
/// biometric wrapping) is written.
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
    if options.sync {
        contents.syncs.clone_from(&data.syncs);
        // A placement only means something for a record the file carries.
        contents.placements = data
            .placements
            .iter()
            .filter(|(id, _)| carried(**id, &contents))
            .map(|(id, placement)| (*id, *placement))
            .collect();
    }
    contents
        .extra
        .insert(MARKER_KEY.to_owned(), Value::Text(MARKER_VALUE.to_owned()));
    let (_, file) = create(password, &contents, params, rng)?;
    Ok(file)
}

fn carried(id: EntryId, contents: &VaultData) -> bool {
    contents.entries.iter().any(|entry| entry.id == id)
        || contents.folders.iter().any(|folder| folder.id == id)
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
        website: entry.website.clone(),
        icon_image: entry.icon_image.clone(),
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
    /// The sync targets the file was written with, in the exporting device's order.
    pub syncs: Vec<SyncState>,
    /// Which record the file's writer kept in which target's file, by the file's ids.
    pub placements: BTreeMap<EntryId, Placement>,
}

/// Opens an export file. Only accounts, folders and the sync information come out, whatever else
/// the file carries.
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
        syncs: data.syncs,
        placements: data.placements,
    })
}

/// One folder of an export file and where it lands in the vault (ADR-0052).
#[derive(Debug, PartialEq, Eq)]
pub struct PlannedFolder {
    /// The folder's id in the export file.
    pub source: EntryId,
    /// The vault folder id the accounts use: an existing match, or the id of a folder about to
    /// be created — the file's own when the vault holds nothing under it, else a fresh one.
    pub target: EntryId,
    /// Set when the vault holds no folder of that name under that parent; `target` is the
    /// folder's id in the vault.
    pub create: Option<NewFolder>,
}

/// Plans where every folder of an export file lands: matched by name under the same parent,
/// created when missing (ADR-0052). Parents are planned before children; a parent the file does
/// not hold, or a loop, lands the folder at the root instead of failing the whole import.
///
/// # Errors
/// [`EntryError::BadFolderName`] or [`EntryError::BadFolderLook`] for a name or look the vault
/// would refuse, or [`EntryError::DuplicateId`] if a fresh id is already taken.
pub fn plan_export_folders(
    file_folders: &[Folder],
    vault: &VaultData,
    mut fresh_id: impl FnMut() -> EntryId,
) -> Result<Vec<PlannedFolder>, EntryError> {
    let mut planned: Vec<PlannedFolder> = Vec::new();
    let mut pending: Vec<usize> = (0..file_folders.len()).collect();
    while !pending.is_empty() {
        let mut deferred = Vec::new();
        for index in &pending {
            let folder = &file_folders[*index];
            let parent = match folder.parent {
                None => None,
                Some(parent_id) => match planned.iter().find(|plan| plan.source == parent_id) {
                    Some(plan) => Some(plan.target),
                    None if file_folders.iter().any(|other| other.id == parent_id) => {
                        deferred.push(*index);
                        continue;
                    }
                    // The file holds no such parent folder: the folder lands at the root.
                    None => None,
                },
            };
            planned.push(plan_one(folder, parent, vault, &planned, &mut fresh_id)?);
        }
        if deferred.len() == pending.len() {
            // Nothing could be planned: only loops are left, and they land at the root so a
            // crafted file cannot stall the import.
            for index in deferred {
                let folder = &file_folders[index];
                planned.push(plan_one(folder, None, vault, &planned, &mut fresh_id)?);
            }
            break;
        }
        pending = deferred;
    }
    Ok(planned)
}

fn plan_one(
    folder: &Folder,
    parent: Option<EntryId>,
    vault: &VaultData,
    planned: &[PlannedFolder],
    fresh_id: &mut impl FnMut() -> EntryId,
) -> Result<PlannedFolder, EntryError> {
    let name = clean_name(&folder.name)?;
    check_look(&folder.color, &folder.icon)?;
    if let Some(matched) = vault
        .folders
        .iter()
        .find(|existing| existing.name == name && existing.parent == parent)
    {
        return Ok(PlannedFolder {
            source: folder.id,
            target: matched.id,
            create: None,
        });
    }
    if let Some(earlier) = planned.iter().find(|plan| {
        plan.create
            .as_ref()
            .is_some_and(|new| new.name == name && new.parent == parent)
    }) {
        // Two folders of the file with the same name and parent: they land together.
        return Ok(PlannedFolder {
            source: folder.id,
            target: earlier.target,
            create: None,
        });
    }
    // The file's own id is reused wherever the vault holds nothing under it, so the first sync
    // round after a migration matches the records by id and converges instead of doubling them
    // (ADR-0052). A taken id gets a fresh one, as before.
    let mut target = folder.id;
    if id_taken(target, vault, planned) {
        target = fresh_id();
    }
    if id_taken(target, vault, planned) {
        return Err(EntryError::DuplicateId(target));
    }
    Ok(PlannedFolder {
        source: folder.id,
        target,
        create: Some(NewFolder {
            name,
            color: folder.color.clone(),
            icon: folder.icon.clone(),
            icon_image: folder.icon_image.clone(),
            parent,
        }),
    })
}

fn id_taken(id: EntryId, vault: &VaultData, planned: &[PlannedFolder]) -> bool {
    vault.folders.iter().any(|existing| existing.id == id)
        || vault.entries.iter().any(|entry| entry.id == id)
        || vault.tombstones.iter().any(|tombstone| tombstone.id == id)
        || planned.iter().any(|plan| plan.target == id)
}

/// The sync half of an export import (ADR-0052): the file's sync targets to adopt, and where
/// the records the import creates are kept, by their vault ids.
#[derive(Clone, Default)]
pub struct SyncImport {
    /// The file's sync targets, in the file's order. A target the vault already holds under the
    /// same id is kept as the vault has it; the others are adopted under a name no other target
    /// holds, numbered as when joining does.
    pub syncs: Vec<SyncState>,
    /// The sync placement of each record the import creates, by its vault id. A placement into
    /// a target the vault does not hold after the adoption is dropped, and the record follows
    /// the device's default, as one the file never made.
    pub placements: Vec<(EntryId, Placement)>,
}

impl VaultData {
    /// Applies an export import (ADR-0052) as one change: the folders, then the accounts, then
    /// the placements of the added accounts, then the file's sync targets and their placements
    /// on the records the import creates. Everything is checked before anything is applied, so
    /// a refusal leaves the vault untouched.
    ///
    /// # Errors
    /// As [`VaultData::apply_import`] for the ops, [`EntryError::DuplicateId`],
    /// [`EntryError::BadFolderName`], [`EntryError::BadFolderLook`], [`EntryError::NoFolder`]
    /// for the folders, or [`EntryError::NotFound`] for a placement on a record no part of the
    /// import creates.
    pub fn import_export(
        &mut self,
        creates: Vec<(EntryId, NewFolder)>,
        ops: Vec<ImportOp>,
        placements: Vec<(EntryId, EntryId)>,
        sync: SyncImport,
        registry: &OtpRegistry,
        now_ms: i64,
    ) -> Result<(), EntryError> {
        self.check_import(&ops, registry)?;
        let mut claimed: Vec<EntryId> = Vec::new();
        for (id, new) in &creates {
            let taken = self.folders.iter().any(|folder| folder.id == *id)
                || self.entries.iter().any(|entry| entry.id == *id)
                || self.tombstones.iter().any(|tombstone| tombstone.id == *id)
                || claimed.contains(id);
            if taken {
                return Err(EntryError::DuplicateId(*id));
            }
            clean_name(&new.name)?;
            check_look(&new.color, &new.icon)?;
            clean_icon_image(new.icon_image.clone())?;
            if let Some(parent) = new.parent {
                let known = self.folders.iter().any(|folder| folder.id == parent)
                    || claimed.contains(&parent);
                if !known {
                    return Err(EntryError::NoFolder(parent));
                }
            }
            claimed.push(*id);
        }
        let added: Vec<EntryId> = ops
            .iter()
            .filter_map(|op| match op {
                ImportOp::Add { id, .. } => Some(*id),
                ImportOp::Replace { .. } => None,
            })
            .collect();
        for (entry, folder) in &placements {
            if !added.contains(entry) {
                return Err(EntryError::NotFound(*entry));
            }
            let known = self.folders.iter().any(|existing| existing.id == *folder)
                || claimed.contains(folder);
            if !known {
                return Err(EntryError::NoFolder(*folder));
            }
        }
        // The sync placements land on records this import creates: an account it adds or a
        // folder it makes. A record the vault already holds keeps its own placement.
        let made: Vec<EntryId> = added
            .iter()
            .chain(creates.iter().map(|(id, _)| id))
            .copied()
            .collect();
        for (id, _) in &sync.placements {
            if !made.contains(id) {
                return Err(EntryError::NotFound(*id));
            }
        }
        // Everything is checked, so applying cannot fail from here.
        for (id, new) in creates {
            self.add_folder(id, new, now_ms)?;
        }
        self.apply_import(ops, registry, now_ms)?;
        for (entry, folder) in placements {
            self.put_entry_in_folder(entry, Some(folder), now_ms)?;
        }
        for state in sync.syncs {
            // A target the vault already has under the same id is kept as the vault has it.
            if self.sync_state(state.sync_id).is_none() {
                self.add_target(state);
            }
        }
        for (id, placement) in sync.placements {
            let kept = match placement {
                Placement::Local => true,
                Placement::Target(target) => self.sync_state(target).is_some(),
            };
            if kept {
                self.placements.insert(id, placement);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::otp::Params;
    use crate::vault::model::Extra;
    use crate::vault::model::Placement;
    use crate::vault::model::Tombstone;
    use crate::vault::test_support::CountingRng;
    use crate::vault::test_support::{entry, id, sync_state};
    use crate::vault::{NewEntry, ProviderConfig, SyncSecret};
    use zeroize::Zeroizing;

    fn cheap() -> KdfParams {
        KdfParams::MINIMUM
    }

    fn folder(number: u8, name: &str, parent: Option<u8>) -> Folder {
        Folder {
            id: id(number),
            name: name.into(),
            color: "blue".into(),
            icon: "briefcase".into(),
            icon_image: None,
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
        let file = written(
            &data,
            ExportOptions {
                folders: true,
                sync: false,
            },
        );
        let read = read_export("export password", &file).unwrap();
        assert_eq!(read.entries, data.entries);
        assert_eq!(read.folders, data.folders);
    }

    #[test]
    fn without_folders_every_account_is_outside_any_folder() {
        let data = vault_with_folder();
        let file = written(
            &data,
            ExportOptions {
                folders: false,
                sync: false,
            },
        );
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
        let file = written(
            &data,
            ExportOptions {
                folders: true,
                sync: false,
            },
        );
        let (_, raw) = open("export password", &file).unwrap();
        assert_eq!(raw.syncs.len(), 0);
        assert!(raw.placements.is_empty());
        assert!(raw.history.is_empty());
        assert_eq!(raw.tombstones.len(), 0);
    }

    #[test]
    fn a_wrong_password_opens_nothing() {
        let file = written(
            &vault_with_folder(),
            ExportOptions {
                folders: true,
                sync: false,
            },
        );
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
        let mut file = written(
            &vault_with_folder(),
            ExportOptions {
                folders: true,
                sync: false,
            },
        );
        let last = file.len() - 1;
        file[last] ^= 1;
        assert!(read_export("export password", &file).is_err());
    }

    #[test]
    fn the_seed_is_not_readable_in_the_file() {
        let data = vault_with_folder();
        let file = written(
            &data,
            ExportOptions {
                folders: true,
                sync: false,
            },
        );
        let seed = data.entries[0].secret.as_bytes();
        assert!(!file.windows(seed.len()).any(|window| window == seed));
    }

    fn totp_new(account: &str) -> NewEntry {
        NewEntry {
            otp_type: "totp".into(),
            issuer: "Example".into(),
            account: account.into(),
            secret: Secret::new(b"12345678901234567890".to_vec()),
            params: Params::new().with("digits", "8"),
            icon: None,
            website: None,
            icon_image: None,
            tags: Vec::new(),
            notes: String::new(),
        }
    }

    fn plan_with(file: &[Folder], vault: &VaultData, from: u8) -> Vec<PlannedFolder> {
        let mut numbers = from..;
        plan_export_folders(file, vault, || id(numbers.next().unwrap())).unwrap()
    }

    #[test]
    fn a_folder_matches_by_name_under_the_same_parent_and_a_missing_one_is_created() {
        let vault = vault_with_folder();
        let file = vec![folder(21, "Work", None), folder(22, "New", Some(21))];
        let plan = plan_with(&file, &vault, 31);
        assert_eq!(
            plan[0],
            PlannedFolder {
                source: id(21),
                target: id(11),
                create: None,
            }
        );
        assert_eq!(plan[1].source, id(22));
        // The file's own id is free in the vault, so the created folder keeps it (ADR-0052).
        assert_eq!(plan[1].target, id(22));
        assert_eq!(
            plan[1].create,
            Some(NewFolder {
                name: "New".into(),
                color: "blue".into(),
                icon: "briefcase".into(),
                icon_image: None,
                parent: Some(id(11)),
            })
        );
    }

    #[test]
    fn nested_folders_keep_their_file_ids_and_are_planned_under_them() {
        let vault = VaultData::empty(0);
        let file = vec![
            folder(21, "Work", None),
            folder(22, "Mail", Some(21)),
            folder(23, "Gandi", Some(22)),
        ];
        let plan = plan_with(&file, &vault, 31);
        assert_eq!(plan[0].target, id(21));
        assert_eq!(plan[1].target, id(22));
        assert_eq!(plan[1].create.as_ref().unwrap().parent, Some(id(21)));
        assert_eq!(plan[2].target, id(23));
        assert_eq!(plan[2].create.as_ref().unwrap().parent, Some(id(22)));
    }

    #[test]
    fn a_file_id_the_vault_holds_gets_a_fresh_one() {
        // The vault holds an entry, a folder and a deletion marker under ids of its own; the
        // file's folders under those same ids get fresh ones instead.
        let mut vault = vault_with_folder();
        vault.tombstones.push(Tombstone {
            id: id(23),
            deleted_at: 3,
        });
        let file = vec![
            folder(1, "Elsewhere", None),
            folder(11, "Also elsewhere", None),
            folder(23, "Yet elsewhere", None),
        ];
        let plan = plan_with(&file, &vault, 31);
        assert_eq!(plan[0].target, id(31));
        assert_eq!(plan[1].target, id(32));
        assert_eq!(plan[2].target, id(33));
        assert!(plan.iter().all(|plan| plan.create.is_some()));
    }

    #[test]
    fn two_file_folders_with_the_same_name_and_parent_land_together() {
        let vault = VaultData::empty(0);
        let file = vec![folder(21, "Work", None), folder(22, "Work", None)];
        let plan = plan_with(&file, &vault, 31);
        assert_eq!(plan[0].target, id(21));
        assert_eq!(plan[1].target, id(21));
        assert_eq!(plan[1].create, None);
    }

    #[test]
    fn a_parent_the_file_does_not_hold_lands_the_folder_at_the_root() {
        let vault = VaultData::empty(0);
        let file = vec![folder(22, "Mail", Some(99))];
        let plan = plan_with(&file, &vault, 31);
        assert_eq!(plan[0].create.as_ref().unwrap().parent, None);
    }

    #[test]
    fn a_loop_lands_at_the_root_instead_of_stalling() {
        let vault = VaultData::empty(0);
        let file = vec![folder(21, "A", Some(22)), folder(22, "B", Some(21))];
        let plan = plan_with(&file, &vault, 31);
        assert_eq!(plan.len(), 2);
        assert!(plan
            .iter()
            .all(|plan| plan.create.as_ref().unwrap().parent.is_none()));
    }

    #[test]
    fn a_folder_the_vault_would_refuse_is_refused() {
        let vault = VaultData::empty(0);
        let file = vec![folder(21, " ", None)];
        assert_eq!(
            plan_export_folders(&file, &vault, || id(31)),
            Err(EntryError::BadFolderName)
        );
    }

    #[test]
    fn an_import_export_applies_folders_accounts_and_placements() {
        let mut data = VaultData::empty(0);
        let registry = OtpRegistry::with_builtins();
        data.import_export(
            vec![(
                id(31),
                NewFolder {
                    name: "Work".into(),
                    color: "blue".into(),
                    icon: "briefcase".into(),
                    icon_image: None,
                    parent: None,
                },
            )],
            vec![ImportOp::Add {
                id: id(41),
                new: totp_new("gandi"),
            }],
            vec![(id(41), id(31))],
            SyncImport::default(),
            &registry,
            5,
        )
        .unwrap();
        assert_eq!(data.folders.len(), 1);
        assert_eq!(data.entry(id(41)).unwrap().folder, Some(id(31)));
    }

    #[test]
    fn a_refused_import_export_changes_nothing() {
        let mut data = VaultData::empty(0);
        data.add_entry(id(41), totp_new("a"), &OtpRegistry::with_builtins(), 5)
            .unwrap();
        let result = data.import_export(
            vec![(
                id(31),
                NewFolder {
                    name: "Work".into(),
                    color: "blue".into(),
                    icon: "briefcase".into(),
                    icon_image: None,
                    parent: None,
                },
            )],
            vec![ImportOp::Add {
                id: id(41),
                new: totp_new("b"),
            }],
            vec![(id(41), id(31))],
            SyncImport {
                syncs: vec![target(1, "Work")],
                placements: vec![],
            },
            &OtpRegistry::with_builtins(),
            5,
        );
        assert_eq!(result, Err(EntryError::DuplicateId(id(41))));
        assert_eq!(data.folders.len(), 0);
        assert_eq!(data.entries.len(), 1);
        assert_eq!(data.entry(id(41)).unwrap().account, "a");
        assert_eq!(data.syncs.len(), 0);
    }

    fn target(number: u8, name: &str) -> SyncState {
        SyncState {
            name: name.into(),
            sync_id: [number; 16],
            master_key: Zeroizing::new([0x52; 32]),
            sync_secret: SyncSecret::from_bytes([0x53; 16]),
            provider: ProviderConfig::new("file", [("path", "/somewhere")]),
            highest_revision: 4,
            password_change: None,
        }
    }

    fn imported(data: &mut VaultData, sync: SyncImport) -> Result<(), EntryError> {
        data.import_export(
            vec![],
            vec![],
            vec![],
            sync,
            &OtpRegistry::with_builtins(),
            5,
        )
    }

    #[test]
    fn sync_information_comes_back_when_it_is_chosen() {
        let mut data = vault_with_folder();
        data.syncs.push(target(1, "Work"));
        data.syncs.push(target(2, "Private"));
        data.placements.insert(id(1), Placement::Target([1; 16]));
        data.placements.insert(id(11), Placement::Local);
        let file = written(
            &data,
            ExportOptions {
                folders: true,
                sync: true,
            },
        );
        let read = read_export("export password", &file).unwrap();
        assert_eq!(read.syncs, data.syncs);
        assert_eq!(
            read.placements.get(&id(1)),
            Some(&Placement::Target([1; 16]))
        );
        assert_eq!(read.placements.get(&id(11)), Some(&Placement::Local));
    }

    #[test]
    fn a_target_the_vault_already_has_is_kept_as_the_vault_has_it() {
        let mut data = VaultData::empty(0);
        data.syncs.push(target(9, "Work"));
        imported(
            &mut data,
            SyncImport {
                syncs: vec![target(9, "Renamed elsewhere")],
                placements: vec![],
            },
        )
        .unwrap();
        assert_eq!(data.syncs.len(), 1);
        assert_eq!(data.syncs[0].name, "Work");
    }

    #[test]
    fn adopted_targets_take_a_free_name_when_theirs_is_taken() {
        let mut data = VaultData::empty(0);
        data.syncs.push(target(9, "Work"));
        imported(
            &mut data,
            SyncImport {
                syncs: vec![target(1, "Work"), target(2, "Private")],
                placements: vec![],
            },
        )
        .unwrap();
        assert_eq!(data.syncs.len(), 3);
        assert_eq!(data.syncs[0].name, "Work");
        assert_eq!(data.syncs[1].sync_id, [1; 16]);
        assert_eq!(data.syncs[1].name, "Work 2");
        assert_eq!(data.syncs[2].name, "Private");
    }

    #[test]
    fn the_files_placements_land_on_the_records_the_import_creates() {
        let mut data = VaultData::empty(0);
        data.syncs.push(target(1, "Work"));
        data.import_export(
            vec![(
                id(31),
                NewFolder {
                    name: "Mail".into(),
                    color: "blue".into(),
                    icon: "briefcase".into(),
                    icon_image: None,
                    parent: None,
                },
            )],
            vec![ImportOp::Add {
                id: id(41),
                new: totp_new("gandi"),
            }],
            vec![],
            SyncImport {
                syncs: vec![],
                placements: vec![
                    (id(41), Placement::Target([1; 16])),
                    (id(31), Placement::Local),
                ],
            },
            &OtpRegistry::with_builtins(),
            5,
        )
        .unwrap();
        assert_eq!(
            data.placements.get(&id(41)),
            Some(&Placement::Target([1; 16]))
        );
        assert_eq!(data.placements.get(&id(31)), Some(&Placement::Local));
    }

    #[test]
    fn a_placement_into_a_target_the_vault_does_not_hold_is_dropped() {
        let mut data = VaultData::empty(0);
        data.import_export(
            vec![],
            vec![ImportOp::Add {
                id: id(41),
                new: totp_new("gandi"),
            }],
            vec![],
            SyncImport {
                syncs: vec![],
                placements: vec![(id(41), Placement::Target([7; 16]))],
            },
            &OtpRegistry::with_builtins(),
            5,
        )
        .unwrap();
        assert!(!data.placements.contains_key(&id(41)));
    }

    #[test]
    fn a_placement_on_a_record_the_import_does_not_create_is_refused() {
        let mut data = VaultData::empty(0);
        data.add_entry(id(41), totp_new("a"), &OtpRegistry::with_builtins(), 5)
            .unwrap();
        let result = imported(
            &mut data,
            SyncImport {
                syncs: vec![],
                placements: vec![(id(41), Placement::Local)],
            },
        );
        assert_eq!(result, Err(EntryError::NotFound(id(41))));
        assert!(!data.placements.contains_key(&id(41)));
    }
}
