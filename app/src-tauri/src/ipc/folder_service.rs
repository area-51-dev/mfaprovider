//! Folders as the page sees them (ADR-0030): a list, and making, changing and deleting them,
//! and putting an account in one. The screens offer one level, so no parent crosses this
//! border yet.

use mfa_core::vault::{
    Clock, EntryId, FolderChanges, NewFolder, Placement, Rng, Storage, VaultData,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::dto::{encode_icon, parse_entry_id, prepare_icon};
use super::error::IpcError;
use super::service::VaultService;
use super::sync_service::{encode_target, parse_target};

/// An account that a move would take to another sync; `None` is "this device only".
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct SyncMoveView {
    pub account: String,
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct FolderView {
    pub id: String,
    pub name: String,
    /// A name from the palette the screens know.
    pub color: String,
    /// A name from the icon set the screens know.
    pub icon: String,
    /// The prepared icon as base64 PNG text, shown beside the named icon; `None` when the
    /// folder has none.
    pub icon_image: Option<String>,
    /// How many accounts are in this folder.
    pub account_count: u32,
    /// The sync target whose file keeps this folder; none when it stays on this device only.
    pub sync_target: Option<String>,
}

/// What merging a folder into another would do (ADR-0039). Accounts are named by id only;
/// the page already has what it may show of them.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct FolderMergeView {
    pub accounts_moved: u32,
    /// Copies that the merge deletes because they equal a kept account in everything.
    pub identical: Vec<String>,
    /// Accounts with the same codes that look different; the first is the older one.
    pub similar: Vec<Vec<String>>,
}

/// One of several accounts that hold the same code: names only, never a secret.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct LookAlikeAccount {
    pub id: String,
    /// Issuer and account name as the list shows them.
    pub name: String,
    /// The folder it is in; none for an account outside any folder.
    pub folder: Option<String>,
    /// The name of the sync that keeps it; none when it stays on this device only.
    pub source: Option<String>,
    /// When it was last edited, in milliseconds since 1970.
    #[ts(type = "number")]
    pub edited_ms: i64,
    /// Something newer equals it in everything the person can see.
    pub older_copy: bool,
}

/// One of several folders with the same name.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct LookAlikeFolder {
    pub id: String,
    pub name: String,
    pub account_count: u32,
    /// The name of the sync that keeps it; none when it stays on this device only.
    pub source: Option<String>,
    /// When it was last edited, in milliseconds since 1970.
    #[ts(type = "number")]
    pub edited_ms: i64,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct LookAlikesView {
    /// Groups of accounts that produce the same codes.
    pub accounts: Vec<Vec<LookAlikeAccount>>,
    /// Groups of folders with one name under one parent.
    pub folders: Vec<Vec<LookAlikeFolder>>,
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct NewFolderRequest {
    pub name: String,
    pub color: String,
    pub icon: String,
    /// The uploaded icon image as base64 text; it goes through the icon pipeline.
    pub icon_image_base64: Option<String>,
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct FolderChangesRequest {
    pub name: Option<String>,
    pub color: Option<String>,
    pub icon: Option<String>,
    /// The prepared icon as base64 PNG text; removed with `clear_icon_image`.
    pub icon_image_base64: Option<String>,
    pub clear_icon_image: bool,
}

fn folder_views(data: &VaultData) -> Vec<FolderView> {
    data.folders
        .iter()
        .map(|folder| {
            let inside = data
                .entries
                .iter()
                .filter(|entry| entry.folder == Some(folder.id))
                .count();
            FolderView {
                id: folder.id.to_string(),
                name: folder.name.clone(),
                color: folder.color.clone(),
                icon: folder.icon.clone(),
                icon_image: encode_icon(folder.icon_image.as_deref()),
                account_count: u32::try_from(inside).unwrap_or(u32::MAX),
                sync_target: data.target_of_folder(folder.id).map(encode_target),
            }
        })
        .collect()
}

impl<S: Storage, C: Clock + Clone, R: Rng> VaultService<S, C, R> {
    pub fn list_folders(&mut self) -> Result<Vec<FolderView>, IpcError> {
        self.require_unlocked()?;
        Ok(folder_views(self.session.data()?))
    }

    pub fn add_folder(&mut self, request: NewFolderRequest) -> Result<String, IpcError> {
        let icon_image = match request.icon_image_base64 {
            None => None,
            Some(text) => Some(prepare_icon(&text)?),
        };
        let new = NewFolder {
            name: request.name,
            color: request.color,
            icon: request.icon,
            icon_image,
            parent: None,
        };
        Ok(self.session.add_folder(new)?.to_string())
    }

    pub fn edit_folder(&mut self, id: &str, request: FolderChangesRequest) -> Result<(), IpcError> {
        let icon_image = if request.clear_icon_image {
            Some(None)
        } else {
            match request.icon_image_base64 {
                None => None,
                Some(text) => Some(Some(prepare_icon(&text)?)),
            }
        };
        let changes = FolderChanges {
            name: request.name,
            color: request.color,
            icon: request.icon,
            icon_image,
            parent: None,
        };
        Ok(self.session.edit_folder(parse_entry_id(id)?, changes)?)
    }

    /// Never deletes an account: what was inside is left outside any folder.
    pub fn delete_folder(&mut self, id: &str) -> Result<(), IpcError> {
        Ok(self.session.delete_folder(parse_entry_id(id)?)?)
    }

    pub fn preview_folder_merge(
        &mut self,
        sources: &[String],
        into: &str,
    ) -> Result<FolderMergeView, IpcError> {
        let sources = sources
            .iter()
            .map(|id| parse_entry_id(id))
            .collect::<Result<Vec<_>, _>>()?;
        let plan = self
            .session
            .plan_folder_merge(&sources, parse_entry_id(into)?)?;
        let texts = |ids: &[EntryId]| ids.iter().map(EntryId::to_string).collect();
        Ok(FolderMergeView {
            accounts_moved: u32::try_from(plan.accounts_moved).unwrap_or(u32::MAX),
            identical: texts(&plan.identical),
            similar: plan.similar.iter().map(|group| texts(group)).collect(),
        })
    }

    /// What the vault holds twice, so the list can warn about it (TASK-0051).
    pub fn look_alikes(&mut self) -> Result<LookAlikesView, IpcError> {
        self.require_unlocked()?;
        let data = self.session.data()?;
        let found = data.look_alikes(&self.registry);
        let older_copies = data.older_exact_copies(&self.registry);
        let folder_name = |id: EntryId| {
            data.folders
                .iter()
                .find(|folder| folder.id == id)
                .map(|folder| folder.name.clone())
        };
        let source_name = |target: Option<mfa_core::vault::SyncId>| {
            let target = target?;
            data.syncs
                .iter()
                .find(|sync| sync.sync_id == target)
                .map(|sync| sync.name.clone())
        };
        let account = |id: &EntryId| {
            data.entry(*id).map(|entry| LookAlikeAccount {
                id: id.to_string(),
                name: entry.label(),
                folder: entry.folder.and_then(folder_name),
                source: source_name(data.target_of_entry(entry)),
                edited_ms: entry.updated_at,
                older_copy: older_copies.contains(id),
            })
        };
        let folder = |id: &EntryId| {
            data.folders
                .iter()
                .find(|folder| folder.id == *id)
                .map(|folder| LookAlikeFolder {
                    id: id.to_string(),
                    name: folder.name.clone(),
                    account_count: u32::try_from(
                        data.entries
                            .iter()
                            .filter(|entry| entry.folder == Some(*id))
                            .count(),
                    )
                    .unwrap_or(u32::MAX),
                    source: source_name(data.target_of_folder(*id)),
                    edited_ms: folder.updated_at,
                })
        };
        Ok(LookAlikesView {
            accounts: found
                .accounts
                .iter()
                .map(|ids| ids.iter().filter_map(account).collect())
                .collect(),
            folders: found
                .folders
                .iter()
                .map(|ids| ids.iter().filter_map(folder).collect())
                .collect(),
        })
    }

    /// Merges `sources` into `into`; `drop` names the look-alikes the person chose to delete.
    pub fn merge_folders(
        &mut self,
        sources: &[String],
        into: &str,
        drop: &[String],
    ) -> Result<(), IpcError> {
        let sources = sources
            .iter()
            .map(|id| parse_entry_id(id))
            .collect::<Result<Vec<_>, _>>()?;
        let drop = drop
            .iter()
            .map(|id| parse_entry_id(id))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(self
            .session
            .merge_folders(&sources, parse_entry_id(into)?, &drop)?)
    }

    /// Keeps a folder, with everything in it, in the file of a sync target, or on this device
    /// only with `None`. A folder that has been synced leaves its old file and is recreated
    /// under new ids, so the page lists folders and accounts again afterwards.
    pub fn place_folder(&mut self, id: &str, target: Option<&str>) -> Result<(), IpcError> {
        self.require_unlocked()?;
        let placement = match target {
            Some(target) => Placement::Target(parse_target(target)?),
            None => Placement::Local,
        };
        Ok(self.session.place_folder(parse_entry_id(id)?, placement)?)
    }

    /// Which of `entry_ids` would change sync if put in the folder (ADR-0059), so that the
    /// user can be asked first.
    pub fn sync_moves(
        &mut self,
        entry_ids: &[String],
        folder_id: Option<&str>,
    ) -> Result<Vec<SyncMoveView>, IpcError> {
        self.require_unlocked()?;
        let folder = folder_id.map(parse_entry_id).transpose()?;
        let ids = entry_ids
            .iter()
            .map(|id| parse_entry_id(id))
            .collect::<Result<Vec<_>, _>>()?;
        let data = self.session.data()?;
        let name = |target| data.sync_state(target).map(|sync| sync.name.clone());
        Ok(data
            .entries
            .iter()
            .filter(|entry| ids.contains(&entry.id))
            .filter_map(|entry| {
                let from = data.target_of_entry(entry);
                let to = data.target_after_refile(entry, folder);
                (from != to).then(|| SyncMoveView {
                    account: format!("{} · {}", entry.issuer, entry.account),
                    from: from.and_then(name),
                    to: to.and_then(name),
                })
            })
            .collect())
    }

    /// Puts an account in a folder, or takes it out with `None`.
    pub fn put_entry_in_folder(
        &mut self,
        entry_id: &str,
        folder_id: Option<&str>,
    ) -> Result<(), IpcError> {
        let folder = folder_id.map(parse_entry_id).transpose()?;
        Ok(self
            .session
            .put_entry_in_folder(parse_entry_id(entry_id)?, folder)?)
    }
}

#[cfg(test)]
mod tests {
    use super::super::error::IpcErrorCode;
    use super::super::service::test_support::{totp_request, unlocked};
    use super::*;

    fn work() -> NewFolderRequest {
        NewFolderRequest {
            name: "Work".into(),
            color: "blue".into(),
            icon: "briefcase".into(),
            icon_image_base64: None,
        }
    }

    #[test]
    fn a_new_folder_is_listed_empty() {
        let (mut service, _, _) = unlocked();
        let id = service.add_folder(work()).unwrap();

        let folders = service.list_folders().unwrap();

        assert_eq!(folders.len(), 1);
        assert_eq!(folders[0].id, id);
        assert_eq!(folders[0].name, "Work");
        assert_eq!(folders[0].account_count, 0);
    }

    #[test]
    fn a_new_folder_can_carry_an_uploaded_icon_image() {
        use base64::{Engine, engine::general_purpose::STANDARD};
        let mut png = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut png, 8, 8);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&vec![0_u8; 8 * 8 * 4])
                .unwrap();
        }
        let (mut service, _, _) = unlocked();
        let id = service
            .add_folder(NewFolderRequest {
                icon_image_base64: Some(STANDARD.encode(png)),
                ..work()
            })
            .unwrap();
        let folders = service.list_folders().unwrap();
        assert_eq!(folders.len(), 1);
        assert_eq!(folders[0].id, id);
        assert!(folders[0].icon_image.is_some());

        let refused = service
            .add_folder(NewFolderRequest {
                icon_image_base64: Some("not an image".into()),
                ..work()
            })
            .unwrap_err();
        assert_eq!(refused.code, IpcErrorCode::InvalidInput);
        assert_eq!(service.list_folders().unwrap().len(), 1);
    }

    #[test]
    fn an_account_in_a_folder_is_counted_and_shown_with_its_folder() {
        let (mut service, _, _) = unlocked();
        let folder = service.add_folder(work()).unwrap();
        let account = service.add_entry(totp_request("a")).unwrap();
        service.add_entry(totp_request("b")).unwrap();

        service
            .put_entry_in_folder(&account, Some(&folder))
            .unwrap();

        assert_eq!(service.list_folders().unwrap()[0].account_count, 1);
        let entries = service.list_entries().unwrap();
        assert_eq!(entries[0].folder_id.as_deref(), Some(folder.as_str()));
        assert_eq!(entries[1].folder_id, None);
    }

    #[test]
    fn doubled_accounts_and_folders_are_reported_by_name_without_secrets() {
        let (mut service, _, _) = unlocked();
        service.add_folder(work()).unwrap();
        service.add_folder(work()).unwrap();
        service.add_entry(totp_request("a")).unwrap();
        service.add_entry(totp_request("b")).unwrap();

        let found = service.look_alikes().unwrap();

        assert_eq!(found.folders.len(), 1);
        assert_eq!(found.folders[0].len(), 2);
        assert_eq!(found.accounts.len(), 1);
        assert_eq!(found.accounts[0].len(), 2);
        assert_eq!(found.accounts[0][0].name, "Example · a");
        assert_eq!(found.accounts[0][0].folder, None);
        assert_eq!(found.accounts[0][0].source, None);
    }

    #[test]
    fn a_doubled_account_says_which_folder_it_is_in_and_a_doubled_folder_how_full_it_is() {
        let (mut service, _, _) = unlocked();
        let first = service.add_folder(work()).unwrap();
        service.add_folder(work()).unwrap();
        let account = service.add_entry(totp_request("a")).unwrap();
        service.add_entry(totp_request("b")).unwrap();
        service.put_entry_in_folder(&account, Some(&first)).unwrap();

        let found = service.look_alikes().unwrap();

        let in_folder = found.accounts[0].iter().find(|a| a.id == account).unwrap();
        assert_eq!(in_folder.folder.as_deref(), Some("Work"));
        let counts: Vec<u32> = found.folders[0].iter().map(|f| f.account_count).collect();
        assert_eq!(counts, [1, 0]);
    }

    #[test]
    fn a_double_says_when_it_was_last_edited() {
        let (mut service, _, clock) = unlocked();
        service.add_entry(totp_request("a")).unwrap();
        clock.advance_secs(60);
        service.add_entry(totp_request("b")).unwrap();
        service.add_folder(work()).unwrap();
        clock.advance_secs(60);
        service.add_folder(work()).unwrap();

        let found = service.look_alikes().unwrap();

        let accounts: Vec<i64> = found.accounts[0].iter().map(|a| a.edited_ms).collect();
        assert_eq!(accounts, [1_700_000_000_000, 1_700_000_060_000]);
        let folders: Vec<i64> = found.folders[0].iter().map(|f| f.edited_ms).collect();
        assert_eq!(folders, [1_700_000_060_000, 1_700_000_120_000]);
    }

    #[test]
    fn only_the_older_of_two_identical_accounts_is_marked_as_an_older_copy() {
        let (mut service, _, clock) = unlocked();
        let older = service.add_entry(totp_request("a")).unwrap();
        clock.advance_secs(60);
        let newer = service.add_entry(totp_request("a")).unwrap();

        let found = service.look_alikes().unwrap();

        let marked = |id: &str| {
            found.accounts[0]
                .iter()
                .find(|a| a.id == id)
                .unwrap()
                .older_copy
        };
        assert!(marked(&older));
        assert!(!marked(&newer));
    }

    #[test]
    fn accounts_with_different_names_are_never_marked_as_older_copies() {
        let (mut service, _, _) = unlocked();
        service.add_entry(totp_request("a")).unwrap();
        service.add_entry(totp_request("b")).unwrap();

        let found = service.look_alikes().unwrap();

        assert!(found.accounts[0].iter().all(|a| !a.older_copy));
    }

    #[test]
    fn a_vault_without_doubles_reports_none() {
        let (mut service, _, _) = unlocked();
        service.add_folder(work()).unwrap();
        service.add_entry(totp_request("a")).unwrap();

        let found = service.look_alikes().unwrap();

        assert!(found.accounts.is_empty() && found.folders.is_empty());
    }

    #[test]
    fn merging_folders_moves_the_accounts_and_drops_the_chosen_look_alike() {
        let (mut service, _, _) = unlocked();
        let (stays, goes) = (
            service.add_folder(work()).unwrap(),
            service.add_folder(work()).unwrap(),
        );
        let kept = service.add_entry(totp_request("a")).unwrap();
        let other_name = service.add_entry(totp_request("b")).unwrap();
        service.put_entry_in_folder(&kept, Some(&stays)).unwrap();
        service
            .put_entry_in_folder(&other_name, Some(&goes))
            .unwrap();

        let plan = service
            .preview_folder_merge(std::slice::from_ref(&goes), &stays)
            .unwrap();
        assert_eq!(plan.accounts_moved, 1);
        assert_eq!(plan.similar.len(), 1);
        service
            .merge_folders(
                std::slice::from_ref(&goes),
                &stays,
                std::slice::from_ref(&other_name),
            )
            .unwrap();

        assert_eq!(service.list_folders().unwrap().len(), 1);
        let entries = service.list_entries().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, kept);
    }

    #[test]
    fn a_folder_is_not_merged_into_itself() {
        let (mut service, _, _) = unlocked();
        let folder = service.add_folder(work()).unwrap();

        let refused = service.preview_folder_merge(std::slice::from_ref(&folder), &folder);

        assert_eq!(refused.unwrap_err().code, IpcErrorCode::InvalidInput);
    }

    #[test]
    fn a_group_of_folders_merges_into_one_in_a_single_call() {
        let (mut service, _, _) = unlocked();
        let (stays, goes, also) = (
            service.add_folder(work()).unwrap(),
            service.add_folder(work()).unwrap(),
            service.add_folder(work()).unwrap(),
        );
        let kept = service.add_entry(totp_request("a")).unwrap();
        service.put_entry_in_folder(&kept, Some(&stays)).unwrap();

        let plan = service
            .preview_folder_merge(&[goes.clone(), also.clone()], &stays)
            .unwrap();
        assert_eq!(plan.accounts_moved, 0);
        service.merge_folders(&[goes, also], &stays, &[]).unwrap();

        assert_eq!(service.list_folders().unwrap().len(), 1);
        assert_eq!(service.list_entries().unwrap().len(), 1);
    }

    #[test]
    fn deleting_a_folder_keeps_its_accounts() {
        let (mut service, _, _) = unlocked();
        let folder = service.add_folder(work()).unwrap();
        let account = service.add_entry(totp_request("a")).unwrap();
        service
            .put_entry_in_folder(&account, Some(&folder))
            .unwrap();

        service.delete_folder(&folder).unwrap();

        assert_eq!(service.list_folders().unwrap().len(), 0);
        let entries = service.list_entries().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].folder_id, None);
    }

    #[test]
    fn a_folder_can_be_renamed_and_its_look_changed() {
        let (mut service, _, _) = unlocked();
        let folder = service.add_folder(work()).unwrap();

        service
            .edit_folder(
                &folder,
                FolderChangesRequest {
                    name: Some("Job".into()),
                    color: Some("green".into()),
                    icon: None,
                    icon_image_base64: None,
                    clear_icon_image: false,
                },
            )
            .unwrap();

        let shown = &service.list_folders().unwrap()[0];
        assert_eq!(
            (shown.name.as_str(), shown.color.as_str()),
            ("Job", "green")
        );
        assert_eq!(shown.icon, "briefcase");
    }

    #[test]
    fn bad_input_is_refused_with_a_reason_and_a_missing_folder_is_not_found() {
        let (mut service, _, _) = unlocked();
        let blank = NewFolderRequest {
            name: "  ".into(),
            ..work()
        };
        assert_eq!(
            service.add_folder(blank).unwrap_err().code,
            IpcErrorCode::InvalidInput
        );
        let missing = "00000000-0000-4000-8000-000000000000";
        assert_eq!(
            service.delete_folder(missing).unwrap_err().code,
            IpcErrorCode::NotFound
        );
        assert_eq!(
            service.put_entry_in_folder("nope", None).unwrap_err().code,
            IpcErrorCode::InvalidInput
        );
    }

    #[test]
    fn nothing_works_while_locked() {
        let (mut service, _, _) = unlocked();
        service.lock();
        assert_eq!(
            service.list_folders().unwrap_err().code,
            IpcErrorCode::Locked
        );
        assert_eq!(
            service.add_folder(work()).unwrap_err().code,
            IpcErrorCode::Locked
        );
    }
}
