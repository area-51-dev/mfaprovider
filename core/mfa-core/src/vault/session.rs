//! A vault that can be created, unlocked, edited and locked (ADR-0003, TASK-0006).

use std::time::Duration;

use thiserror::Error;
use zeroize::Zeroizing;

use super::clock::Clock;
use super::codes::EntryCode;
use super::container::{self, OpenedVault, VAULT_KEY_LENGTH};
use super::entries::{EntryChanges, EntryError, ImportOp, NewEntry};
use super::error::VaultError;
use super::export::{plan_export_folders, write_export, ExportOptions, PlannedFolder, SyncImport};
use super::folder_merge::FolderMergePlan;
use super::folders::{FolderChanges, NewFolder};
use super::history::EventKind;
use super::kdf::KdfParams;
use super::model::{EntryId, Folder, Placement, VaultData};
use super::rng::Rng;
use super::storage::{Storage, StorageError};
use crate::otp::OtpRegistry;
use crate::password_strength::password_strength;

#[cfg(test)]
mod history_tests;
mod sync_ops;

pub use sync_ops::{
    JoinPreview, PendingJoin, PendingMove, PendingSyncSetup, Renamed, SyncError, SyncStatus,
    SyncStep, Upload, MIN_SYNC_PASSWORD_CHARS,
};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SessionError {
    #[error("the vault is locked")]
    Locked,
    #[error("no vault exists yet")]
    NoVault,
    #[error("a vault already exists")]
    AlreadyExists,
    #[error("the new password is too easy to guess")]
    WeakPassword,
    #[error(transparent)]
    Entry(#[from] EntryError),
    #[error(transparent)]
    Vault(#[from] VaultError),
    #[error(transparent)]
    Storage(#[from] StorageError),
}

/// When the session locks itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LockPolicy {
    /// Lock after this much time without user activity; `None` never locks on idle.
    pub idle_timeout: Option<Duration>,
    pub on_background: bool,
    pub on_suspend: bool,
}

impl Default for LockPolicy {
    fn default() -> Self {
        Self {
            idle_timeout: Some(Duration::from_secs(300)),
            on_background: true,
            on_suspend: true,
        }
    }
}

/// Things the platform tells the session about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemEvent {
    Backgrounded,
    Suspended,
}

struct Unlocked {
    vault: OpenedVault,
    data: VaultData,
    last_activity_ms: u64,
    dirty: bool,
    /// How many changes the user has made since unlock; a sync's own changes are not counted.
    user_edits: u64,
}

/// The vault key and entries exist in memory only between `unlock`/`create` and `lock`.
pub struct VaultSession<S: Storage, C: Clock, R: Rng> {
    storage: S,
    clock: C,
    rng: R,
    policy: LockPolicy,
    unlocked: Option<Unlocked>,
}

impl<S: Storage, C: Clock, R: Rng> VaultSession<S, C, R> {
    pub fn new(storage: S, clock: C, rng: R, policy: LockPolicy) -> Self {
        Self {
            storage,
            clock,
            rng,
            policy,
            unlocked: None,
        }
    }

    pub fn set_policy(&mut self, policy: LockPolicy) {
        self.policy = policy;
    }

    /// # Errors
    /// If the storage cannot be read.
    pub fn vault_exists(&self) -> Result<bool, SessionError> {
        Ok(self.storage.read()?.is_some())
    }

    /// Creates the vault and leaves it unlocked. Never overwrites an existing vault.
    ///
    /// # Errors
    /// [`SessionError::AlreadyExists`] if storage already holds a vault;
    /// [`SessionError::WeakPassword`]; otherwise key derivation, encryption or storage errors. On error the session stays locked.
    pub fn create(&mut self, password: &str, kdf: KdfParams) -> Result<(), SessionError> {
        if self.vault_exists()? {
            return Err(SessionError::AlreadyExists);
        }
        check_strength(password)?;
        let data = VaultData::empty(self.clock.unix_ms());
        let (vault, file) = container::create(password, &data, kdf, &mut self.rng)?;
        self.storage.write(&file)?;
        self.unlocked = Some(Unlocked {
            vault,
            data,
            last_activity_ms: self.clock.monotonic_ms(),
            dirty: false,
            user_edits: 0,
        });
        Ok(())
    }

    /// Removes this device's vault for good, after the password is typed again. Sync files are
    /// not touched, so nothing is deleted on other devices (ADR-0063).
    ///
    /// # Errors
    /// [`SessionError::Locked`], a wrong password, or a storage failure; the session then stays
    /// unlocked.
    pub fn erase_vault(&mut self, password: &str) -> Result<(), SessionError> {
        self.verify_password(password)?;
        self.storage.erase()?;
        self.unlocked = None;
        Ok(())
    }

    /// # Errors
    /// [`SessionError::NoVault`] if nothing is stored; [`VaultError::UnwrapFailed`] for a wrong
    /// password (indistinguishable from a damaged header). On error the session stays locked.
    pub fn unlock(&mut self, password: &str) -> Result<(), SessionError> {
        let file = self.storage.read()?.ok_or(SessionError::NoVault)?;
        let (vault, data) = container::open(password, &file)?;
        self.unlocked = Some(Unlocked {
            vault,
            data,
            last_activity_ms: self.clock.monotonic_ms(),
            dirty: false,
            user_edits: 0,
        });
        Ok(())
    }

    /// Unlocks with the vault key itself (released by a biometric, ADR-0016).
    ///
    /// # Errors
    /// [`SessionError::NoVault`] if nothing is stored; [`VaultError::UnwrapFailed`] if the key
    /// is wrong. On error the session stays locked.
    pub fn unlock_with_key(&mut self, key: &[u8; VAULT_KEY_LENGTH]) -> Result<(), SessionError> {
        let file = self.storage.read()?.ok_or(SessionError::NoVault)?;
        let (vault, data) = container::open_with_key(key, &file)?;
        self.unlocked = Some(Unlocked {
            vault,
            data,
            last_activity_ms: self.clock.monotonic_ms(),
            dirty: false,
            user_edits: 0,
        });
        Ok(())
    }

    /// The vault key, to be wrapped by an OS-bound key. The password is checked again first,
    /// so an unlocked but unattended session cannot hand the key out.
    ///
    /// # Errors
    /// [`SessionError::Locked`]; [`VaultError::UnwrapFailed`] for a wrong password.
    pub fn export_key(
        &mut self,
        password: &str,
    ) -> Result<Zeroizing<[u8; VAULT_KEY_LENGTH]>, SessionError> {
        self.verify_password(password)?;
        let unlocked = self.unlocked.as_ref().ok_or(SessionError::Locked)?;
        Ok(unlocked.vault.key_copy())
    }

    /// Drops the vault key and all entries; they are wiped from memory as they are dropped.
    pub fn lock(&mut self) {
        self.unlocked = None;
    }

    pub fn is_unlocked(&mut self) -> bool {
        self.enforce_idle_timeout();
        self.unlocked.is_some()
    }

    /// Call periodically from a timer so an idle vault locks even if nobody touches it.
    pub fn tick(&mut self) {
        self.enforce_idle_timeout();
    }

    pub fn notify(&mut self, event: SystemEvent) {
        let locks = match event {
            SystemEvent::Backgrounded => self.policy.on_background,
            SystemEvent::Suspended => self.policy.on_suspend,
        };
        if locks {
            self.lock();
        }
    }

    /// Records user activity (a tap, a keypress), postponing the idle lock. Reading codes
    /// with [`VaultSession::data`] is *not* activity: the UI polls them every second.
    pub fn record_activity(&mut self) {
        self.enforce_idle_timeout();
        let now = self.clock.monotonic_ms();
        if let Some(unlocked) = &mut self.unlocked {
            unlocked.last_activity_ms = now;
        }
    }

    /// # Errors
    /// [`SessionError::Locked`] if the vault is locked.
    pub fn data(&mut self) -> Result<&VaultData, SessionError> {
        self.enforce_idle_timeout();
        self.unlocked
            .as_ref()
            .map(|unlocked| &unlocked.data)
            .ok_or(SessionError::Locked)
    }

    /// Applies `change`, stamps `updated_at` and saves atomically. Counts as user activity.
    ///
    /// If saving fails, the change stays in memory and [`VaultSession::is_dirty`] turns true
    /// until [`VaultSession::save`] succeeds; locking first discards it.
    ///
    /// # Errors
    /// [`SessionError::Locked`], or an encryption or storage error from saving.
    pub fn edit<T>(&mut self, change: impl FnOnce(&mut VaultData) -> T) -> Result<T, SessionError> {
        self.try_edit(|data| Ok(change(data)))
    }

    /// Like [`VaultSession::edit`] for a change that can be refused. If `change` returns an
    /// error nothing is stamped or saved and it does not count as activity, so it must not
    /// have modified the data (the [`VaultData`] entry operations all validate first).
    ///
    /// # Errors
    /// [`SessionError::Locked`], the change's own error, or an encryption or storage error.
    pub fn try_edit<T>(
        &mut self,
        change: impl FnOnce(&mut VaultData) -> Result<T, EntryError>,
    ) -> Result<T, SessionError> {
        self.try_edit_drawing(|data, _| change(data))
    }

    /// As [`VaultSession::try_edit`], for a change that draws random ids.
    fn try_edit_drawing<T>(
        &mut self,
        change: impl FnOnce(&mut VaultData, &mut R) -> Result<T, EntryError>,
    ) -> Result<T, SessionError> {
        self.enforce_idle_timeout();
        let (now_unix, now_monotonic) = (self.clock.unix_ms(), self.clock.monotonic_ms());
        let unlocked = self.unlocked.as_mut().ok_or(SessionError::Locked)?;
        let result = change(&mut unlocked.data, &mut self.rng)?;
        unlocked.data.updated_at = now_unix;
        unlocked.last_activity_ms = now_monotonic;
        unlocked.dirty = true;
        unlocked.user_edits += 1;
        Self::persist(unlocked, &mut self.storage, &mut self.rng)?;
        Ok(result)
    }

    /// Adds an account under a fresh random id and saves.
    ///
    /// # Errors
    /// As [`VaultData::add_entry`], plus those of [`VaultSession::edit`].
    pub fn add_entry(
        &mut self,
        new: NewEntry,
        registry: &OtpRegistry,
    ) -> Result<EntryId, SessionError> {
        let id = EntryId::random(&mut self.rng);
        let now = self.clock.unix_ms();
        self.try_edit(|data| {
            data.add_entry(id, new, registry, now)?;
            let label = data.account_label(id);
            data.note(now, EventKind::Account, format!("Added account {label}"));
            Ok(())
        })?;
        Ok(id)
    }

    /// A fresh random id for an entry about to be added by [`VaultSession::import`].
    pub fn new_entry_id(&mut self) -> EntryId {
        EntryId::random(&mut self.rng)
    }

    /// Applies every op of an import with a single save, or none of them if any is invalid.
    ///
    /// # Errors
    /// As [`VaultData::apply_import`], plus those of [`VaultSession::edit`].
    pub fn import(
        &mut self,
        ops: Vec<ImportOp>,
        registry: &OtpRegistry,
    ) -> Result<(), SessionError> {
        let now = self.clock.unix_ms();
        let added = ops
            .iter()
            .filter(|op| matches!(op, ImportOp::Add { .. }))
            .count();
        let replaced = ops.len() - added;
        self.try_edit(|data| {
            data.apply_import(ops, registry, now)?;
            data.note(
                now,
                EventKind::Account,
                format!("Imported accounts: {added} added, {replaced} replaced"),
            );
            Ok(())
        })
    }

    /// Plans where the folders of an export file land (ADR-0052): matched by name under the
    /// same parent, created when missing, and the file's ids are never reused.
    ///
    /// # Errors
    /// [`SessionError::Locked`], or the plan's own validation errors.
    pub fn plan_export_import(
        &mut self,
        file_folders: &[Folder],
    ) -> Result<Vec<PlannedFolder>, SessionError> {
        self.enforce_idle_timeout();
        let unlocked = self.unlocked.as_ref().ok_or(SessionError::Locked)?;
        Ok(plan_export_folders(file_folders, &unlocked.data, || {
            EntryId::random(&mut self.rng)
        })?)
    }

    /// Applies an export import (ADR-0052) as one change and one history entry: the folders to
    /// create, the account ops, the folders the added accounts land in, and the sync targets
    /// the file carries.
    ///
    /// # Errors
    /// As [`VaultData::import_export`], plus those of [`VaultSession::try_edit`].
    pub fn import_export(
        &mut self,
        creates: Vec<(EntryId, NewFolder)>,
        ops: Vec<ImportOp>,
        placements: Vec<(EntryId, EntryId)>,
        sync: SyncImport,
        registry: &OtpRegistry,
    ) -> Result<(), SessionError> {
        let now = self.clock.unix_ms();
        let folder_count = creates.len();
        let added = ops
            .iter()
            .filter(|op| matches!(op, ImportOp::Add { .. }))
            .count();
        let replaced = ops.len() - added;
        self.try_edit(|data| {
            let adopted = sync
                .syncs
                .iter()
                .filter(|state| {
                    !data.syncs.iter().any(|existing| existing.sync_id == state.sync_id)
                })
                .count();
            data.import_export(creates, ops, placements, sync, registry, now)?;
            let folders = if folder_count == 0 {
                String::new()
            } else {
                format!("{folder_count} folders, ")
            };
            let syncs = if adopted == 0 {
                String::new()
            } else {
                format!("; {adopted} sync targets adopted")
            };
            data.note(
                now,
                EventKind::Account,
                format!(
                    "Imported from an export file: {folders}{added} added, {replaced} replaced{syncs}"
                ),
            );
            Ok(())
        })
    }

    /// # Errors
    /// As [`VaultData::edit_entry`], plus those of [`VaultSession::edit`].
    pub fn edit_entry(
        &mut self,
        id: EntryId,
        changes: EntryChanges,
        registry: &OtpRegistry,
    ) -> Result<(), SessionError> {
        let now = self.clock.unix_ms();
        self.try_edit(|data| {
            data.edit_entry(id, changes, registry, now)?;
            let label = data.account_label(id);
            data.note(now, EventKind::Account, format!("Edited account {label}"));
            Ok(())
        })
    }

    /// # Errors
    /// As [`VaultData::delete_entry`], plus those of [`VaultSession::edit`].
    pub fn delete_entry(&mut self, id: EntryId) -> Result<(), SessionError> {
        let now = self.clock.unix_ms();
        self.try_edit(|data| {
            let label = data.account_label(id);
            data.delete_entry(id, now)?;
            data.note(now, EventKind::Account, format!("Deleted account {label}"));
            Ok(())
        })
    }

    /// Makes a folder under a fresh random id and saves.
    ///
    /// # Errors
    /// As [`VaultData::add_folder`], plus those of [`VaultSession::edit`].
    pub fn add_folder(&mut self, new: NewFolder) -> Result<EntryId, SessionError> {
        let id = EntryId::random(&mut self.rng);
        let now = self.clock.unix_ms();
        let name = new.name.clone();
        self.try_edit(|data| {
            data.add_folder(id, new, now)?;
            data.note(now, EventKind::Folder, format!("Added folder {name}"));
            Ok(())
        })?;
        Ok(id)
    }

    /// # Errors
    /// As [`VaultData::edit_folder`], plus those of [`VaultSession::edit`].
    pub fn edit_folder(&mut self, id: EntryId, changes: FolderChanges) -> Result<(), SessionError> {
        let now = self.clock.unix_ms();
        self.try_edit(|data| {
            let before = data.folder_label(id);
            data.edit_folder(id, changes, now)?;
            let after = data.folder_label(id);
            let text = if before == after {
                format!("Edited folder {after}")
            } else {
                format!("Renamed folder {before} to {after}")
            };
            data.note(now, EventKind::Folder, text);
            Ok(())
        })
    }

    /// # Errors
    /// As [`VaultData::delete_folder`], plus those of [`VaultSession::edit`].
    pub fn delete_folder(&mut self, id: EntryId) -> Result<(), SessionError> {
        let now = self.clock.unix_ms();
        self.try_edit(|data| {
            let name = data.folder_label(id);
            data.delete_folder(id, now)?;
            data.note(
                now,
                EventKind::Folder,
                format!("Deleted folder {name}; its accounts stay"),
            );
            Ok(())
        })
    }

    /// # Errors
    /// As [`VaultData::plan_folder_merge`]; or the vault is locked.
    pub fn plan_folder_merge(
        &mut self,
        sources: &[EntryId],
        into: EntryId,
    ) -> Result<FolderMergePlan, SessionError> {
        Ok(self.data()?.plan_folder_merge(sources, into)?)
    }

    /// # Errors
    /// As [`VaultData::merge_folders`], plus those of [`VaultSession::edit`].
    pub fn merge_folders(
        &mut self,
        sources: &[EntryId],
        into: EntryId,
        drop: &[EntryId],
    ) -> Result<(), SessionError> {
        let now = self.clock.unix_ms();
        self.try_edit_drawing(|data, rng| {
            if sources.is_empty() {
                return Ok(());
            }
            let to = data.folder_label(into);
            let note = if sources.len() == 1 {
                format!(
                    "Merged folder {} into {}",
                    data.folder_label(sources[0]),
                    to
                )
            } else {
                format!("Merged {} folders into {}", sources.len(), to)
            };
            data.merge_folders(sources, into, drop, now, rng)?;
            data.note(now, EventKind::Folder, note);
            Ok(())
        })
    }

    /// # Errors
    /// As [`VaultData::place_folder`], plus those of [`VaultSession::edit`].
    pub fn place_folder(&mut self, id: EntryId, to: Placement) -> Result<(), SessionError> {
        let now = self.clock.unix_ms();
        self.try_edit_drawing(|data, rng| {
            let name = data.folder_label(id);
            data.place_folder(id, to, now, rng)?;
            let place = match to {
                Placement::Local => "this device only".to_owned(),
                Placement::Target(target) => data
                    .syncs
                    .iter()
                    .find(|sync| sync.sync_id == target)
                    .map_or_else(|| "a sync".to_owned(), |sync| format!("sync {}", sync.name)),
            };
            data.note(
                now,
                EventKind::Folder,
                format!("Moved folder {name} to {place}"),
            );
            Ok(())
        })
    }

    /// # Errors
    /// As [`VaultData::refile_entry`], plus those of [`VaultSession::edit`].
    pub fn put_entry_in_folder(
        &mut self,
        id: EntryId,
        folder: Option<EntryId>,
    ) -> Result<(), SessionError> {
        let now = self.clock.unix_ms();
        self.try_edit_drawing(|data, rng| {
            let id = data.refile_entry(id, folder, now, rng)?;
            let label = data.account_label(id);
            let text = match folder {
                Some(folder) => {
                    format!(
                        "Moved account {label} into folder {}",
                        data.folder_label(folder)
                    )
                }
                None => format!("Moved account {label} out of its folder"),
            };
            data.note(now, EventKind::Account, text);
            Ok(())
        })
    }

    /// # Errors
    /// As [`VaultData::refile_entry`], plus those of [`VaultSession::edit`].
    pub fn move_entry(&mut self, id: EntryId, position: usize) -> Result<(), SessionError> {
        self.try_edit(|data| data.move_entry(id, position))
    }

    /// # Errors
    /// As [`VaultData::move_folder`], plus those of [`VaultSession::edit`].
    pub fn move_folder(&mut self, id: EntryId, position: usize) -> Result<(), SessionError> {
        self.try_edit(|data| data.move_folder(id, position))
    }

    /// Moves a counter-based entry to its next code and saves; returns the new counter.
    ///
    /// # Errors
    /// As [`VaultData::advance_counter`], plus those of [`VaultSession::edit`].
    pub fn advance_counter(
        &mut self,
        id: EntryId,
        registry: &OtpRegistry,
    ) -> Result<u64, SessionError> {
        let now = self.clock.unix_ms();
        self.try_edit(|data| data.advance_counter(id, registry, now))
    }

    /// The current code of every entry. Like [`VaultSession::data`], not user activity.
    ///
    /// # Errors
    /// [`SessionError::Locked`].
    pub fn codes(&mut self, registry: &OtpRegistry) -> Result<Vec<EntryCode>, SessionError> {
        let now = self.clock.unix_ms();
        Ok(self.data()?.codes(registry, now))
    }

    /// How many changes the user has made since unlock, or 0 while locked. Changes that a sync
    /// round makes are not counted, so a caller can tell "something new to send" from "a round
    /// just merged".
    #[must_use]
    pub fn user_edit_count(&self) -> u64 {
        self.unlocked
            .as_ref()
            .map_or(0, |unlocked| unlocked.user_edits)
    }

    /// True while the last change could not be saved.
    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.unlocked
            .as_ref()
            .is_some_and(|unlocked| unlocked.dirty)
    }

    /// Saves the current entries again, e.g. after a failed save.
    ///
    /// # Errors
    /// [`SessionError::Locked`], or an encryption or storage error.
    pub fn save(&mut self) -> Result<(), SessionError> {
        self.enforce_idle_timeout();
        let unlocked = self.unlocked.as_mut().ok_or(SessionError::Locked)?;
        Self::persist(unlocked, &mut self.storage, &mut self.rng)
    }

    /// Checks `password` against the stored vault without changing anything, for actions that
    /// need the user to prove presence again (such as revealing a seed). Success counts as
    /// user activity.
    ///
    /// # Errors
    /// [`SessionError::Locked`]; [`VaultError::UnwrapFailed`] for a wrong password.
    pub fn verify_password(&mut self, password: &str) -> Result<(), SessionError> {
        self.enforce_idle_timeout();
        if self.unlocked.is_none() {
            return Err(SessionError::Locked);
        }
        let file = self.storage.read()?.ok_or(SessionError::NoVault)?;
        container::open(password, &file)?;
        self.record_activity();
        Ok(())
    }

    /// Writes an export file (ADR-0052): the accounts of the vault, and with `options` the
    /// folders, sealed with `export_password`. The device password is asked again, so an
    /// unlocked but unattended session cannot hand out seeds. Nothing of this device (sync
    /// targets and keys, placements, history) is written, and the vault file itself is not
    /// touched.
    ///
    /// # Errors
    /// [`SessionError::Locked`]; [`SessionError::WeakPassword`] when `export_password` is too
    /// easy to guess; [`VaultError::UnwrapFailed`] when `device_password` is wrong (nothing is
    /// written); key derivation errors.
    pub fn export(
        &mut self,
        device_password: &str,
        export_password: &str,
        options: ExportOptions,
        params: KdfParams,
    ) -> Result<Vec<u8>, SessionError> {
        self.enforce_idle_timeout();
        if self.unlocked.is_none() {
            return Err(SessionError::Locked);
        }
        check_strength(export_password)?;
        let file = self.storage.read()?.ok_or(SessionError::NoVault)?;
        container::open(device_password, &file)?;
        let written = {
            let unlocked = self.unlocked.as_ref().ok_or(SessionError::Locked)?;
            write_export(
                &unlocked.data,
                options,
                export_password,
                params,
                &mut self.rng,
            )?
        };
        self.record_activity();
        Ok(written)
    }

    /// Changes the device password. The current password is checked again, so an unlocked
    /// but unattended session cannot silently change it. The vault gets a new key and
    /// everything is encrypted again, so an older copy and its password open nothing written
    /// from now on (ADR-0027). Wraps of the old key stop working.
    ///
    /// Returns whether old copies of the vault, which still open with the old password, could
    /// not be deleted. The password is changed either way.
    ///
    /// # Errors
    /// [`SessionError::Locked`]; [`SessionError::WeakPassword`];
    /// [`VaultError::UnwrapFailed`] if `current` is wrong (nothing is written); key derivation or storage errors.
    pub fn change_password(
        &mut self,
        current: &str,
        new: &str,
        kdf: KdfParams,
    ) -> Result<bool, SessionError> {
        self.enforce_idle_timeout();
        let now = self.clock.unix_ms();
        let unlocked = self.unlocked.as_mut().ok_or(SessionError::Locked)?;
        check_strength(new)?;
        let file = self.storage.read()?.ok_or(SessionError::NoVault)?;
        container::open(current, &file)?;
        unlocked
            .data
            .note(now, EventKind::Vault, "Changed the device password");
        let (vault, rekeyed) = container::create(new, &unlocked.data, kdf, &mut self.rng)?;
        Self::keep_old_copy(unlocked, &mut self.storage)?;
        self.storage.write(&rekeyed)?;
        unlocked.vault = vault;
        unlocked.dirty = false;
        Ok(self.storage.discard_copies().is_err())
    }

    /// Before the first save of a vault that was read in an older format, the old file is kept
    /// beside it. If that fails nothing is saved.
    fn keep_old_copy(unlocked: &mut Unlocked, storage: &mut S) -> Result<(), SessionError> {
        if let Some(version) = unlocked.vault.upgraded_from() {
            storage.keep_copy(&format!("v{version}"))?;
            unlocked.vault.forget_upgrade();
        }
        Ok(())
    }

    fn persist(unlocked: &mut Unlocked, storage: &mut S, rng: &mut R) -> Result<(), SessionError> {
        let file = unlocked.vault.save(&unlocked.data, rng)?;
        Self::keep_old_copy(unlocked, storage)?;
        storage.write(&file)?;
        unlocked.dirty = false;
        Ok(())
    }

    fn enforce_idle_timeout(&mut self) {
        let (Some(timeout), Some(unlocked)) = (self.policy.idle_timeout, &self.unlocked) else {
            return;
        };
        let idle_ms = self
            .clock
            .monotonic_ms()
            .saturating_sub(unlocked.last_activity_ms);
        if u128::from(idle_ms) >= timeout.as_millis() {
            self.unlocked = None;
        }
    }
}

/// For passwords being chosen, never for ones already in use.
fn check_strength(password: &str) -> Result<(), SessionError> {
    if password_strength(password).is_acceptable() {
        Ok(())
    } else {
        Err(SessionError::WeakPassword)
    }
}

#[cfg(test)]
mod tests {
    use super::super::model::Extra;
    use super::super::storage::MemoryStorage;
    use super::super::test_support::{
        entry, fresh_password, id, new_password, password, CountingRng, FakeClock,
    };
    use super::*;

    type TestSession = VaultSession<MemoryStorage, FakeClock, CountingRng>;

    fn kdf() -> KdfParams {
        KdfParams::MINIMUM
    }

    fn session_over(storage: &MemoryStorage, clock: &FakeClock, policy: LockPolicy) -> TestSession {
        VaultSession::new(storage.clone(), clock.clone(), CountingRng(100), policy)
    }

    fn created(policy: LockPolicy) -> (TestSession, MemoryStorage, FakeClock) {
        let (storage, clock) = (MemoryStorage::new(), FakeClock::new());
        let mut session = session_over(&storage, &clock, policy);
        session.create(password(), kdf()).unwrap();
        (session, storage, clock)
    }

    fn entry_count(session: &mut TestSession) -> usize {
        session.data().unwrap().entries.len()
    }

    /// A file written by version 1 of the app (never changed; see `container` tests). Its
    /// password is the one the container tests use.
    const V1_FILE: &[u8] = include_bytes!("../../tests/golden/vault-v1.bin");
    const V1_PASSWORD: &str = "correct horse battery staple";

    fn over_a_v1_file() -> (TestSession, MemoryStorage) {
        let (mut storage, clock) = (MemoryStorage::new(), FakeClock::new());
        storage.write(V1_FILE).unwrap();
        let mut session = session_over(&storage, &clock, LockPolicy::default());
        session.unlock(V1_PASSWORD).unwrap();
        (session, storage)
    }

    #[test]
    fn opening_a_version_1_vault_changes_nothing_on_disk() {
        let (_, storage) = over_a_v1_file();
        assert_eq!(storage.bytes(), Some(V1_FILE.to_vec()));
        assert_eq!(storage.copies(), vec![]);
    }

    #[test]
    fn the_first_save_of_a_version_1_vault_keeps_the_old_file_once() {
        let (mut session, storage) = over_a_v1_file();

        session.edit(|data| data.updated_at += 1).unwrap();
        session.edit(|data| data.updated_at += 1).unwrap();

        assert_ne!(storage.bytes(), Some(V1_FILE.to_vec()));
        assert_eq!(storage.copies(), vec![("v1".to_owned(), V1_FILE.to_vec())]);
    }

    #[test]
    fn a_vault_already_in_the_current_format_keeps_no_copy() {
        let (mut session, storage, _) = created(LockPolicy::default());
        session.edit(|data| data.updated_at += 1).unwrap();
        assert_eq!(storage.copies(), vec![]);
    }

    #[test]
    fn erasing_needs_the_password_and_leaves_no_vault() {
        let (mut session, storage, _clock) = created(LockPolicy::default());

        assert!(session.erase_vault(&fresh_password()).is_err());
        assert!(storage.bytes().is_some());

        session.erase_vault(password()).unwrap();

        assert_eq!(storage.bytes(), None);
        assert_eq!(storage.copies(), vec![]);
        assert!(!session.is_unlocked());
        assert!(!session.vault_exists().unwrap());
    }

    #[test]
    fn a_password_change_that_was_written_succeeds_even_if_old_copies_stay() {
        let (mut session, storage, _clock) = created(LockPolicy::default());
        storage.stick_copies();
        let new_password = fresh_password();

        let left = session.change_password(password(), &new_password, kdf());

        assert!(left.unwrap());
        session.lock();
        session.unlock(&new_password).unwrap();
    }

    #[test]
    fn changing_the_password_removes_the_old_file_that_still_opens_with_the_old_password() {
        let (mut session, storage) = over_a_v1_file();
        session.edit(|data| data.updated_at += 1).unwrap();
        assert_eq!(storage.copies().len(), 1);

        session
            .change_password(V1_PASSWORD, "a much longer new password 123", kdf())
            .unwrap();

        assert_eq!(storage.copies(), vec![]);
    }

    #[test]
    fn a_password_change_that_cannot_write_keeps_the_old_file_and_the_old_copy() {
        let (mut session, storage) = over_a_v1_file();
        storage.set_failing(true);

        let result = session.change_password(V1_PASSWORD, "a much longer new password 123", kdf());

        assert!(result.is_err());
        storage.set_failing(false);
        assert_eq!(storage.bytes(), Some(V1_FILE.to_vec()));
    }

    #[test]
    fn if_the_old_file_cannot_be_kept_nothing_is_saved() {
        let (mut session, storage) = over_a_v1_file();
        storage.set_failing(true);

        assert!(session.edit(|data| data.updated_at += 1).is_err());

        storage.set_failing(false);
        assert_eq!(storage.bytes(), Some(V1_FILE.to_vec()));
    }

    #[test]
    fn creating_a_vault_leaves_it_unlocked_and_stores_it() {
        let (mut session, storage, _) = created(LockPolicy::default());
        assert!(session.is_unlocked());
        assert!(storage.bytes().is_some());
        let data = session.data().unwrap();
        assert_eq!(data.entries.len(), 0);
        assert_eq!(
            data.created_at,
            i64::try_from(FakeClock::START_UNIX_MS).unwrap()
        );
    }

    #[test]
    fn a_weak_password_creates_no_vault() {
        let (storage, clock) = (MemoryStorage::new(), FakeClock::new());
        let mut session = session_over(&storage, &clock, LockPolicy::default());
        assert_eq!(
            session.create("Password1!", kdf()),
            Err(SessionError::WeakPassword)
        );
        assert_eq!(storage.bytes(), None);
        assert!(!session.is_unlocked());
    }

    #[test]
    fn the_password_cannot_be_changed_to_a_weak_one() {
        let (mut session, storage, _) = created(LockPolicy::default());
        let before = storage.bytes();
        assert_eq!(
            session.change_password(password(), &fresh_password()[..5], kdf()),
            Err(SessionError::WeakPassword)
        );
        assert_eq!(storage.bytes(), before);
    }

    #[test]
    fn an_existing_vault_is_never_overwritten() {
        let (_, storage, clock) = created(LockPolicy::default());
        let before = storage.bytes();
        let mut second = session_over(&storage, &clock, LockPolicy::default());
        assert_eq!(
            second.create("other", kdf()),
            Err(SessionError::AlreadyExists)
        );
        assert_eq!(storage.bytes(), before);
        assert!(!second.is_unlocked());
    }

    #[test]
    fn a_failed_create_leaves_the_session_locked_and_nothing_stored() {
        let (storage, clock) = (MemoryStorage::new(), FakeClock::new());
        storage.set_failing(true);
        let mut session = session_over(&storage, &clock, LockPolicy::default());
        assert!(matches!(
            session.create(password(), kdf()),
            Err(SessionError::Storage(_))
        ));
        assert!(!session.is_unlocked());
        assert_eq!(storage.bytes(), None);
    }

    #[test]
    fn unlocking_requires_the_right_password() {
        let (_, storage, clock) = created(LockPolicy::default());
        let mut session = session_over(&storage, &clock, LockPolicy::default());
        assert_eq!(
            session.unlock("wrong"),
            Err(SessionError::Vault(VaultError::UnwrapFailed))
        );
        assert!(!session.is_unlocked());
        assert_eq!(session.data().err(), Some(SessionError::Locked));
        session.unlock(password()).unwrap();
        assert!(session.is_unlocked());
    }

    #[test]
    fn unlocking_without_a_vault_says_so() {
        let mut session = session_over(
            &MemoryStorage::new(),
            &FakeClock::new(),
            LockPolicy::default(),
        );
        assert_eq!(session.unlock(password()), Err(SessionError::NoVault));
        assert_eq!(session.vault_exists(), Ok(false));
    }

    #[test]
    fn failed_unlock_attempts_do_not_touch_the_stored_vault() {
        let (_, storage, clock) = created(LockPolicy::default());
        let before = storage.bytes();
        let mut session = session_over(&storage, &clock, LockPolicy::default());
        for guess in ["a", "b", "c"] {
            assert!(session.unlock(guess).is_err());
        }
        assert_eq!(storage.bytes(), before);
    }

    #[test]
    fn locking_drops_access_to_everything() {
        let (mut session, _, _) = created(LockPolicy::default());
        session.edit(|data| data.entries.push(entry(1))).unwrap();
        session.lock();
        assert!(!session.is_unlocked());
        assert_eq!(session.data().err(), Some(SessionError::Locked));
        assert_eq!(session.edit(|_| ()), Err(SessionError::Locked));
        assert_eq!(session.save(), Err(SessionError::Locked));
        assert_eq!(
            session.change_password(password(), &fresh_password()[..5], kdf()),
            Err(SessionError::Locked)
        );
        session.lock();
    }

    #[test]
    fn edits_are_saved_and_survive_a_restart() {
        let (mut session, storage, clock) = created(LockPolicy::default());
        clock.advance_secs(10);
        session.edit(|data| data.entries.push(entry(7))).unwrap();
        assert!(!session.is_dirty());

        let mut restarted = session_over(&storage, &clock, LockPolicy::default());
        restarted.unlock(password()).unwrap();
        let data = restarted.data().unwrap();
        assert_eq!(data.entries.len(), 1);
        assert_eq!(data.entries[0].account, "user7@example.com");
        assert_eq!(
            data.updated_at,
            i64::try_from(FakeClock::START_UNIX_MS + 10_000).unwrap()
        );
    }

    #[test]
    fn edit_returns_what_the_closure_returns() {
        let (mut session, _, _) = created(LockPolicy::default());
        let count = session
            .edit(|data| {
                data.entries.push(entry(1));
                data.entries.len()
            })
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn only_the_users_edits_are_counted() {
        let (mut session, _storage, _clock) = created(LockPolicy::default());
        assert_eq!(session.user_edit_count(), 0);
        session.edit(|data| data.entries.push(entry(1))).unwrap();
        session.save().unwrap();
        assert_eq!(session.user_edit_count(), 1);
        session.lock();
        assert_eq!(session.user_edit_count(), 0);
    }

    #[test]
    fn a_failed_save_keeps_the_edit_in_memory_marks_it_dirty_and_can_be_retried() {
        let (mut session, storage, clock) = created(LockPolicy::default());
        let before = storage.bytes();
        storage.set_failing(true);
        assert!(matches!(
            session.edit(|data| data.entries.push(entry(1))),
            Err(SessionError::Storage(_))
        ));
        assert!(session.is_dirty());
        assert_eq!(entry_count(&mut session), 1);
        assert_eq!(
            storage.bytes(),
            before,
            "the stored vault must be untouched"
        );

        storage.set_failing(false);
        session.save().unwrap();
        assert!(!session.is_dirty());
        let mut restarted = session_over(&storage, &clock, LockPolicy::default());
        restarted.unlock(password()).unwrap();
        assert_eq!(entry_count(&mut restarted), 1);
    }

    #[test]
    fn locking_discards_unsaved_edits() {
        let (mut session, storage, _) = created(LockPolicy::default());
        storage.set_failing(true);
        let _ = session.edit(|data| data.entries.push(entry(1)));
        session.lock();
        assert!(!session.is_dirty());
        storage.set_failing(false);
        session.unlock(password()).unwrap();
        assert_eq!(entry_count(&mut session), 0);
    }

    fn short_idle() -> LockPolicy {
        LockPolicy {
            idle_timeout: Some(Duration::from_secs(60)),
            on_background: false,
            on_suspend: false,
        }
    }

    #[test]
    fn the_vault_locks_after_the_idle_timeout() {
        let (mut session, _, clock) = created(short_idle());
        clock.advance_secs(59);
        session.tick();
        assert!(session.is_unlocked());
        clock.advance_secs(1);
        session.tick();
        assert!(!session.is_unlocked());
    }

    #[test]
    fn operations_enforce_the_timeout_even_without_a_tick() {
        let (mut session, _, clock) = created(short_idle());
        clock.advance_secs(61);
        assert_eq!(session.data().err(), Some(SessionError::Locked));
    }

    #[test]
    fn reading_codes_does_not_postpone_the_idle_lock() {
        let (mut session, _, clock) = created(short_idle());
        for _ in 0..59 {
            clock.advance_secs(1);
            assert!(session.data().is_ok());
        }
        clock.advance_secs(1);
        assert_eq!(session.data().err(), Some(SessionError::Locked));
    }

    #[test]
    fn user_activity_and_edits_postpone_the_idle_lock() {
        let (mut session, _, clock) = created(short_idle());
        clock.advance_secs(50);
        session.record_activity();
        clock.advance_secs(50);
        assert!(session.is_unlocked());
        session.edit(|data| data.entries.push(entry(1))).unwrap();
        clock.advance_secs(50);
        assert!(session.is_unlocked());
        clock.advance_secs(10);
        assert!(!session.is_unlocked());
    }

    #[test]
    fn activity_cannot_revive_an_already_expired_session() {
        let (mut session, _, clock) = created(short_idle());
        clock.advance_secs(90);
        session.record_activity();
        assert!(!session.is_unlocked());
    }

    #[test]
    fn without_an_idle_timeout_the_vault_stays_unlocked() {
        let policy = LockPolicy {
            idle_timeout: None,
            ..short_idle()
        };
        let (mut session, _, clock) = created(policy);
        clock.advance_secs(10_000_000);
        assert!(session.is_unlocked());
    }

    #[test]
    fn backgrounding_and_suspending_lock_only_when_the_policy_says_so() {
        let lock_on_both = LockPolicy {
            idle_timeout: None,
            on_background: true,
            on_suspend: true,
        };
        for event in [SystemEvent::Backgrounded, SystemEvent::Suspended] {
            let (mut session, _, _) = created(lock_on_both);
            session.notify(event);
            assert!(!session.is_unlocked(), "{event:?}");
        }
        let background_only = LockPolicy {
            on_suspend: false,
            ..lock_on_both
        };
        let (mut session, _, _) = created(background_only);
        session.notify(SystemEvent::Suspended);
        assert!(session.is_unlocked());
        session.notify(SystemEvent::Backgrounded);
        assert!(!session.is_unlocked());
    }

    fn new_totp(account: &str) -> NewEntry {
        NewEntry {
            otp_type: "totp".into(),
            issuer: "Example".into(),
            account: account.into(),
            secret: crate::secret::Secret::new(b"12345678901234567890".to_vec()),
            params: crate::otp::Params::new().with("digits", "8"),
            icon: None,
            website: None,
            icon_image: None,
            tags: Vec::new(),
            notes: String::new(),
        }
    }

    fn registry() -> OtpRegistry {
        OtpRegistry::with_builtins()
    }

    const EXPORT_PASSWORD: &str = "an export password 123";

    fn exported(session: &mut TestSession) -> Vec<u8> {
        session
            .export(
                password(),
                EXPORT_PASSWORD,
                ExportOptions {
                    folders: true,
                    sync: false,
                },
                kdf(),
            )
            .unwrap()
    }

    #[test]
    fn an_export_is_a_file_the_export_password_opens() {
        use super::super::export::read_export;
        let (mut session, _, _) = created(LockPolicy::default());
        session.add_entry(new_totp("a"), &registry()).unwrap();
        let read = read_export(EXPORT_PASSWORD, &exported(&mut session)).unwrap();
        assert_eq!(read.entries.len(), 1);
        assert_eq!(read.entries[0].account, "a");
    }

    #[test]
    fn an_export_asks_the_device_password_again() {
        let (mut session, _, _) = created(LockPolicy::default());
        assert_eq!(
            session.export(
                "wrong device password",
                EXPORT_PASSWORD,
                ExportOptions {
                    folders: true,
                    sync: false,
                },
                kdf()
            ),
            Err(SessionError::Vault(VaultError::UnwrapFailed))
        );
    }

    #[test]
    fn a_weak_export_password_is_refused() {
        let (mut session, _, _) = created(LockPolicy::default());
        assert_eq!(
            session.export(
                password(),
                "short",
                ExportOptions {
                    folders: true,
                    sync: false,
                },
                kdf()
            ),
            Err(SessionError::WeakPassword)
        );
    }

    #[test]
    fn a_locked_session_exports_nothing() {
        let (mut session, _, _) = created(LockPolicy::default());
        session.lock();
        assert_eq!(
            session.export(
                password(),
                EXPORT_PASSWORD,
                ExportOptions {
                    folders: true,
                    sync: false,
                },
                kdf()
            ),
            Err(SessionError::Locked)
        );
    }

    #[test]
    fn exporting_writes_nothing_to_the_vault_file() {
        let (mut session, storage, _) = created(LockPolicy::default());
        session.add_entry(new_totp("a"), &registry()).unwrap();
        session.save().unwrap();
        let before = storage.bytes();
        exported(&mut session);
        assert!(!session.is_dirty());
        assert_eq!(storage.bytes(), before);
    }

    fn file_folder(id_number: u8, name: &str, parent: Option<u8>) -> Folder {
        Folder {
            id: id(id_number),
            name: name.into(),
            color: "blue".into(),
            icon: "briefcase".into(),
            icon_image: None,
            parent: parent.map(id),
            created_at: 0,
            updated_at: 0,
            extra: Extra::new(),
        }
    }

    #[test]
    fn the_folder_plan_matches_the_files_folders_against_the_vault() {
        let (mut session, _, _) = created(LockPolicy::default());
        session
            .add_folder(NewFolder {
                name: "Work".into(),
                color: "blue".into(),
                icon: "briefcase".into(),
                icon_image: None,
                parent: None,
            })
            .unwrap();
        let vault_work = session.data().unwrap().folders[0].id;
        let file = vec![
            file_folder(21, "Work", None),
            file_folder(22, "New", Some(21)),
        ];
        let plan = session.plan_export_import(&file).unwrap();
        assert_eq!(plan[0].target, vault_work);
        assert_eq!(plan[0].create, None);
        assert_eq!(plan[1].create.as_ref().unwrap().parent, Some(vault_work));
        // The file's own id is reused where the vault holds nothing under it (ADR-0052).
        assert_eq!(plan[1].target, id(22));
    }

    #[test]
    fn the_folder_plan_needs_an_unlocked_vault() {
        let (mut session, _, _) = created(LockPolicy::default());
        session.lock();
        assert_eq!(session.plan_export_import(&[]), Err(SessionError::Locked));
    }

    #[test]
    fn an_export_import_applies_folders_and_accounts_as_one_change() {
        let (mut session, _, _) = created(LockPolicy::default());
        session
            .import_export(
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
                    new: new_totp("a"),
                }],
                vec![(id(41), id(31))],
                SyncImport::default(),
                &registry(),
            )
            .unwrap();
        let data = session.data().unwrap();
        assert_eq!(data.folders.len(), 1);
        assert_eq!(data.entry(id(41)).unwrap().folder, Some(id(31)));
        let event = data.history.newest_first().next().unwrap();
        assert_eq!(
            event.text,
            "Imported from an export file: 1 folders, 1 added, 0 replaced"
        );
    }

    #[test]
    fn an_export_import_that_adopts_a_target_notes_it() {
        use crate::vault::test_support::sync_state;
        let (mut session, _, _) = created(LockPolicy::default());
        session
            .import_export(
                vec![],
                vec![ImportOp::Add {
                    id: id(41),
                    new: new_totp("a"),
                }],
                vec![],
                SyncImport {
                    syncs: vec![sync_state("somewhere")],
                    placements: vec![],
                },
                &registry(),
            )
            .unwrap();
        let data = session.data().unwrap();
        assert_eq!(data.syncs.len(), 1);
        let event = data.history.newest_first().next().unwrap();
        assert_eq!(
            event.text,
            "Imported from an export file: 1 added, 0 replaced; 1 sync targets adopted"
        );
    }

    #[test]
    fn a_refused_export_import_changes_nothing_and_notes_nothing() {
        let (mut session, _, _) = created(LockPolicy::default());
        session.add_entry(new_totp("a"), &registry()).unwrap();
        let history_before = session.data().unwrap().history.len();
        let existing = session.data().unwrap().entries[0].id;
        let result = session.import_export(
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
            // The id of the account that is already there: refused before anything is applied.
            vec![ImportOp::Add {
                id: existing,
                new: new_totp("b"),
            }],
            vec![],
            SyncImport::default(),
            &registry(),
        );
        assert!(result.is_err());
        let data = session.data().unwrap();
        assert_eq!(data.folders.len(), 0);
        assert_eq!(data.entries.len(), 1);
        assert_eq!(data.history.len(), history_before);
    }

    #[test]
    fn entry_operations_are_saved_and_survive_a_restart() {
        let (mut session, storage, clock) = created(LockPolicy::default());
        let first = session.add_entry(new_totp("a"), &registry()).unwrap();
        let second = session.add_entry(new_totp("b"), &registry()).unwrap();
        assert_ne!(first, second);
        session.move_entry(second, 0).unwrap();
        let rename = EntryChanges {
            account: Some("renamed".into()),
            ..EntryChanges::default()
        };
        session.edit_entry(first, rename, &registry()).unwrap();
        session.delete_entry(second).unwrap();

        let mut restarted = session_over(&storage, &clock, LockPolicy::default());
        restarted.unlock(password()).unwrap();
        let data = restarted.data().unwrap();
        assert_eq!(data.entries.len(), 1);
        assert_eq!(data.entries[0].account, "renamed");
        assert_eq!(data.tombstones.len(), 1);
        assert_eq!(data.tombstones[0].id, second);
    }

    #[test]
    fn a_refused_operation_writes_nothing_and_is_not_activity() {
        let (mut session, storage, clock) = created(short_idle());
        let before = storage.bytes();
        clock.advance_secs(50);
        let mut bad = new_totp("a");
        bad.otp_type = "vendor-x".into();
        assert_eq!(
            session.add_entry(bad, &registry()),
            Err(SessionError::Entry(EntryError::UnknownType(
                "vendor-x".into()
            )))
        );
        assert_eq!(storage.bytes(), before);
        assert!(!session.is_dirty());
        clock.advance_secs(10);
        assert!(
            !session.is_unlocked(),
            "a refused operation must not postpone the lock"
        );
    }

    #[test]
    fn entry_operations_need_an_unlocked_vault() {
        let (mut session, _, _) = created(LockPolicy::default());
        let id = session.add_entry(new_totp("a"), &registry()).unwrap();
        session.lock();
        assert_eq!(
            session.add_entry(new_totp("b"), &registry()),
            Err(SessionError::Locked)
        );
        assert_eq!(session.delete_entry(id), Err(SessionError::Locked));
        assert_eq!(session.move_entry(id, 0), Err(SessionError::Locked));
        assert_eq!(
            session.advance_counter(id, &registry()),
            Err(SessionError::Locked)
        );
        assert_eq!(session.codes(&registry()).err(), Some(SessionError::Locked));
    }

    #[test]
    fn codes_follow_the_clock_and_do_not_count_as_activity() {
        let (mut session, _, clock) = created(short_idle());
        session.add_entry(new_totp("a"), &registry()).unwrap();
        let shown =
            |session: &mut TestSession| match &session.codes(&registry()).unwrap()[0].outcome {
                crate::vault::CodeOutcome::Ready(live) => live.clone(),
                other => panic!("unexpected {other:?}"),
            };
        let first = shown(&mut session);
        clock.advance_secs(30);
        let second = shown(&mut session);
        assert_ne!(first.code, second.code);
        assert_eq!(first.validity.map(|v| v.period_seconds), Some(30));
        clock.advance_secs(30);
        assert_eq!(session.codes(&registry()).err(), Some(SessionError::Locked));
    }

    #[test]
    fn an_import_is_one_atomic_saved_change() {
        let (mut session, storage, clock) = created(LockPolicy::default());
        let existing = session.add_entry(new_totp("old"), &registry()).unwrap();
        let (first, second) = (session.new_entry_id(), session.new_entry_id());
        assert_ne!(first, second);
        session
            .import(
                vec![
                    ImportOp::Add {
                        id: first,
                        new: new_totp("one"),
                    },
                    ImportOp::Replace {
                        id: existing,
                        with: new_totp("replaced"),
                    },
                    ImportOp::Add {
                        id: second,
                        new: new_totp("two"),
                    },
                ],
                &registry(),
            )
            .unwrap();
        let mut restarted = session_over(&storage, &clock, LockPolicy::default());
        restarted.unlock(password()).unwrap();
        let accounts: Vec<_> = restarted
            .data()
            .unwrap()
            .entries
            .iter()
            .map(|e| e.account.clone())
            .collect();
        assert_eq!(accounts, ["replaced", "one", "two"]);
    }

    #[test]
    fn a_refused_import_writes_nothing() {
        let (mut session, storage, _) = created(short_idle());
        let before = storage.bytes();
        let mut bad = new_totp("bad");
        bad.otp_type = "vendor-x".into();
        let id = session.new_entry_id();
        assert!(matches!(
            session.import(vec![ImportOp::Add { id, new: bad }], &registry()),
            Err(SessionError::Entry(EntryError::UnknownType(_)))
        ));
        assert_eq!(storage.bytes(), before);
        assert_eq!(entry_count(&mut session), 0);
    }

    #[test]
    fn importing_needs_an_unlocked_vault() {
        let (mut session, _, _) = created(LockPolicy::default());
        session.lock();
        assert_eq!(
            session.import(Vec::new(), &registry()),
            Err(SessionError::Locked)
        );
    }

    #[test]
    fn advancing_a_hotp_counter_is_saved() {
        let (mut session, storage, clock) = created(LockPolicy::default());
        let mut new = new_totp("a");
        new.otp_type = "hotp".into();
        let id = session.add_entry(new, &registry()).unwrap();
        assert_eq!(session.advance_counter(id, &registry()), Ok(1));
        let mut restarted = session_over(&storage, &clock, LockPolicy::default());
        restarted.unlock(password()).unwrap();
        let counter = restarted
            .data()
            .unwrap()
            .entry(id)
            .unwrap()
            .params
            .get("counter");
        assert_eq!(counter, Some("1"));
    }

    #[test]
    fn verifying_the_password_checks_it_without_writing_and_counts_as_activity() {
        let (mut session, storage, clock) = created(short_idle());
        let before = storage.bytes();
        assert_eq!(
            session.verify_password("wrong"),
            Err(SessionError::Vault(VaultError::UnwrapFailed))
        );
        clock.advance_secs(50);
        session.verify_password(password()).unwrap();
        clock.advance_secs(50);
        assert!(session.is_unlocked(), "a successful check is activity");
        assert_eq!(storage.bytes(), before);
        session.lock();
        assert_eq!(
            session.verify_password(password()),
            Err(SessionError::Locked)
        );
    }

    #[test]
    fn the_default_policy_locks_after_five_minutes_and_on_background_and_suspend() {
        let policy = LockPolicy::default();
        assert_eq!(policy.idle_timeout, Some(Duration::from_secs(300)));
        assert!(policy.on_background && policy.on_suspend);
    }

    #[test]
    fn changing_the_password_encrypts_every_entry_again_under_a_new_key() {
        let (mut session, storage, clock) = created(LockPolicy::default());
        session.edit(|data| data.entries.push(entry(1))).unwrap();
        let old_key = session.export_key(password()).unwrap();

        session
            .change_password(password(), new_password(), kdf())
            .unwrap();

        let new_key = session.export_key(new_password()).unwrap();
        assert_ne!(*new_key, *old_key);
        let mut restarted = session_over(&storage, &clock, LockPolicy::default());
        assert!(restarted.unlock(password()).is_err());
        assert_eq!(
            restarted.unlock_with_key(&old_key),
            Err(SessionError::Vault(VaultError::UnwrapFailed))
        );
        restarted.unlock(new_password()).unwrap();
        assert_eq!(entry_count(&mut restarted), 1);
    }

    #[test]
    fn a_password_change_saves_a_change_that_could_not_be_saved_before() {
        let (mut session, storage, clock) = created(LockPolicy::default());
        storage.set_failing(true);
        assert!(session.edit(|data| data.entries.push(entry(1))).is_err());
        storage.set_failing(false);

        session
            .change_password(password(), new_password(), kdf())
            .unwrap();

        assert!(!session.is_dirty());
        let mut restarted = session_over(&storage, &clock, LockPolicy::default());
        restarted.unlock(new_password()).unwrap();
        assert_eq!(entry_count(&mut restarted), 1);
    }

    #[test]
    fn the_session_keeps_working_after_a_password_change() {
        let (mut session, storage, clock) = created(LockPolicy::default());
        session
            .change_password(password(), new_password(), kdf())
            .unwrap();
        session.edit(|data| data.entries.push(entry(2))).unwrap();
        let mut restarted = session_over(&storage, &clock, LockPolicy::default());
        restarted.unlock(new_password()).unwrap();
        assert_eq!(entry_count(&mut restarted), 1);
    }

    #[test]
    fn changing_the_password_needs_the_current_one_and_writes_nothing_otherwise() {
        let (mut session, storage, _) = created(LockPolicy::default());
        let before = storage.bytes();
        assert_eq!(
            session.change_password("not the password", new_password(), kdf()),
            Err(SessionError::Vault(VaultError::UnwrapFailed))
        );
        assert_eq!(storage.bytes(), before);
    }

    #[test]
    fn a_failed_password_change_leaves_the_old_password_working() {
        let (mut session, storage, clock) = created(LockPolicy::default());
        let before = storage.bytes();
        storage.set_failing(true);
        assert!(matches!(
            session.change_password(password(), new_password(), kdf()),
            Err(SessionError::Storage(_))
        ));
        storage.set_failing(false);
        assert_eq!(storage.bytes(), before);
        session.edit(|data| data.entries.push(entry(1))).unwrap();
        session.lock();
        let mut restarted = session_over(&storage, &clock, LockPolicy::default());
        restarted.unlock(password()).unwrap();
        assert_eq!(entry_count(&mut restarted), 1);
    }

    mod key_unlock {
        use super::*;

        #[test]
        fn exporting_the_key_needs_the_password_again() {
            let (mut session, _, _) = created(LockPolicy::default());
            assert_eq!(
                session.export_key("wrong").unwrap_err(),
                SessionError::Vault(VaultError::UnwrapFailed)
            );
            assert!(session.export_key(password()).is_ok());
        }

        #[test]
        fn a_locked_session_hands_out_no_key() {
            let (mut session, _, _) = created(LockPolicy::default());
            session.lock();
            assert_eq!(
                session.export_key(password()).unwrap_err(),
                SessionError::Locked
            );
        }

        #[test]
        fn the_exported_key_unlocks_a_locked_session_with_all_entries() {
            let (mut session, storage, clock) = created(LockPolicy::default());
            session.add_entry(new_totp("alice"), &registry()).unwrap();
            let key = session.export_key(password()).unwrap();
            let mut fresh = session_over(&storage, &clock, LockPolicy::default());
            assert!(!fresh.is_unlocked());
            fresh.unlock_with_key(&key).unwrap();
            assert_eq!(entry_count(&mut fresh), 1);
        }

        #[test]
        fn a_wrong_key_leaves_the_session_locked() {
            let (_, storage, clock) = created(LockPolicy::default());
            let mut fresh = session_over(&storage, &clock, LockPolicy::default());
            assert_eq!(
                fresh
                    .unlock_with_key(&[1_u8; VAULT_KEY_LENGTH])
                    .unwrap_err(),
                SessionError::Vault(VaultError::UnwrapFailed)
            );
            assert!(!fresh.is_unlocked());
        }

        #[test]
        fn unlocking_with_a_key_without_a_vault_says_so() {
            let (storage, clock) = (MemoryStorage::new(), FakeClock::new());
            let mut session = session_over(&storage, &clock, LockPolicy::default());
            assert_eq!(
                session
                    .unlock_with_key(&[0_u8; VAULT_KEY_LENGTH])
                    .unwrap_err(),
                SessionError::NoVault
            );
        }

        #[test]
        fn using_the_key_does_not_touch_the_stored_vault() {
            let (mut session, storage, clock) = created(LockPolicy::default());
            let key = session.export_key(password()).unwrap();
            let before = storage.bytes();
            let mut fresh = session_over(&storage, &clock, LockPolicy::default());
            fresh.unlock_with_key(&key).unwrap();
            assert_eq!(storage.bytes(), before);
        }
    }
}
