//! Sync operations of an unlocked vault (ADR-0018). They work on the bytes of the sync file;
//! reading and writing it is the caller's job (a storage provider).
//!
//! Anything that creates a sync file with new keys, or joins one, is split in two:
//! `prepare_…` changes nothing, `commit_…` stores the result in the vault.
//!
//! What changes or reveals the keys of an existing sync (new password, new master key,
//! repair, turning off, showing the secret) needs the device password again. Nothing else
//! counts as user activity, so syncing in the background never delays the idle lock.

use std::collections::HashSet;

use thiserror::Error;
use unicode_normalization::UnicodeNormalization;
use zeroize::Zeroizing;

use super::{SessionError, VaultSession};
use crate::password_strength::password_strength;
use crate::vault::clock::Clock;
use crate::vault::history::{Event, EventKind};
use crate::vault::kdf::KdfParams;
use crate::vault::merge::merge;
use crate::vault::model::{Entry, EntryId, VaultData};
use crate::vault::rng::{random_array, random_key, Rng};
use crate::vault::storage::Storage;
use crate::vault::sync_file::{
    is_valid_name, open_with_master_key, open_with_password, MasterKey, OpenedSyncFile,
    SyncFileError, SyncHeader, SyncId, SYNC_ID_LENGTH,
};
use crate::vault::sync_secret::SyncSecret;
use crate::vault::sync_state::{PasswordChange, ProviderConfig, SyncState, DEFAULT_SYNC_NAME};
use crate::vault::targets::LeaveRecords;

pub const MIN_SYNC_PASSWORD_CHARS: usize = 12;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SyncError {
    #[error("that sync is not turned on")]
    NotEnabled,
    #[error("this device has already joined that sync")]
    AlreadyEnabled,
    #[error("a sync name is 1 to 64 characters, without control characters")]
    BadName,
    #[error("another sync on this device already has that name")]
    NameTaken,
    #[error("the sync file can still be read, so there is nothing to repair")]
    NothingToRepair,
    #[error("a sync password needs at least {MIN_SYNC_PASSWORD_CHARS} characters")]
    PasswordTooShort,
    #[error("the sync password is too easy to guess")]
    PasswordTooWeak,
    #[error("a new master key needs a new place for the sync file")]
    SameLocation,
    #[error("that is where the sync file already is")]
    AlreadyThere,
    #[error("the sync file's revision number cannot grow any further")]
    RevisionExhausted,
    #[error(transparent)]
    File(#[from] SyncFileError),
    #[error(transparent)]
    Session(#[from] SessionError),
}

/// What may be shown about sync; holds no secret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncStatus {
    pub id: SyncId,
    /// What the user calls the target.
    pub name: String,
    /// The first target joined; what records without a place of their own follow.
    pub is_default: bool,
    pub provider_kind: String,
    pub highest_revision: u64,
}

/// Bytes to write over the version of the sync file that was read. Report success with
/// [`VaultSession::record_upload`].
#[derive(Debug, PartialEq, Eq)]
pub struct Upload {
    /// The sync target whose file this is.
    pub target: SyncId,
    pub file: Vec<u8>,
    pub revision: u64,
    password_change: Option<PasswordChange>,
    /// The name this file gives the sync, once it has been written (a rename).
    new_name: Option<String>,
}

/// Another device gave the sync a new name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Renamed {
    pub from: String,
    pub to: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct SyncStep {
    /// `None` when the file already holds everything this device knows.
    pub upload: Option<Upload>,
    pub local_changed: bool,
    /// The file is older than one this device has seen: an old read or a restored copy.
    pub older_than_seen: bool,
    /// The file has a password lock that this device has replaced: the old password opens
    /// it again. Changing the password once more puts that right.
    pub old_password_returned: bool,
    /// The file gave the sync another name, which this device has taken over.
    pub renamed: Option<Renamed>,
    /// The file's name is another sync's name on this device, so this device keeps its own.
    pub name_clash: Option<String>,
}

/// A sync file with new keys that is not yet in use: sync being turned on, or a new master
/// key. Create the file, let the user save the recovery sheet, then commit.
#[derive(Debug)]
pub struct PendingSyncSetup {
    state: SyncState,
    file: Vec<u8>,
    /// The target whose keys these replace, when it is a new master key.
    replaces: Option<SyncId>,
}

impl PendingSyncSetup {
    #[must_use]
    pub fn file(&self) -> &[u8] {
        &self.file
    }

    #[must_use]
    pub fn sync_secret(&self) -> &SyncSecret {
        &self.state.sync_secret
    }
}

/// A move of the sync file that the device password has allowed and that has not happened.
#[derive(Debug)]
pub struct PendingMove {
    target: SyncId,
    provider: ProviderConfig,
}

/// A sync file opened for joining; nothing has changed yet.
#[derive(Debug)]
pub struct PendingJoin {
    state: SyncState,
    header: SyncHeader,
    remote: VaultData,
}

/// What joining would do to this device's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JoinPreview {
    /// Accounts the list gains.
    pub added: usize,
    /// Accounts this device has that the file already holds in identical form.
    pub duplicates: usize,
    /// Accounts this device has that the file records as deleted since.
    pub removed: usize,
}

impl<S: Storage, C: Clock, R: Rng> VaultSession<S, C, R> {
    /// # Errors
    /// Locked.
    pub fn sync_statuses(&mut self) -> Result<Vec<SyncStatus>, SyncError> {
        Ok(self
            .data()?
            .syncs
            .iter()
            .enumerate()
            .map(|(position, sync)| SyncStatus {
                id: sync.sync_id,
                name: sync.name.clone(),
                is_default: position == 0,
                provider_kind: sync.provider.kind().to_owned(),
                highest_revision: sync.highest_revision,
            })
            .collect())
    }

    /// The settings with which this device reaches its sync file. They may hold a password
    /// or token: for the storage provider only.
    ///
    /// # Errors
    /// [`SyncError::NotEnabled`] or locked.
    pub fn sync_provider(&mut self, target: SyncId) -> Result<ProviderConfig, SyncError> {
        Ok(self.sync_state(target)?.provider.clone())
    }

    /// Builds a sync file with new keys, for a new sync target. The first target holds
    /// everything on this device that has no place of its own; a later one starts empty.
    ///
    /// # Errors
    /// [`SyncError::BadName`], [`SyncError::NameTaken`], [`SyncError::PasswordTooShort`],
    /// [`SyncError::PasswordTooWeak`], locked, or a failure to derive a key or encrypt.
    pub fn prepare_new_sync(
        &mut self,
        name: &str,
        sync_password: &str,
        provider: ProviderConfig,
        kdf: KdfParams,
    ) -> Result<PendingSyncSetup, SyncError> {
        let name = checked_name(name)?;
        check_sync_password(sync_password)?;
        if self.data()?.name_taken(&name, None) {
            return Err(SyncError::NameTaken);
        }
        self.new_sync_file(name, sync_password, provider, kdf, None)
    }

    /// Replaces the master key and sync secret of `target`: a new sync file in a new place,
    /// which every other device has to join again.
    ///
    /// # Errors
    /// A wrong device password, [`SyncError::PasswordTooShort`], [`SyncError::PasswordTooWeak`],
    /// [`SyncError::NotEnabled`], [`SyncError::SameLocation`], locked, or a failure to
    /// derive a key or encrypt.
    pub fn prepare_new_master_key(
        &mut self,
        target: SyncId,
        device_password: &str,
        sync_password: &str,
        provider: ProviderConfig,
        kdf: KdfParams,
    ) -> Result<PendingSyncSetup, SyncError> {
        check_sync_password(sync_password)?;
        self.confirm_for_sync(target, device_password)?;
        if self.sync_state(target)?.provider == provider {
            return Err(SyncError::SameLocation);
        }
        let name = self.sync_state(target)?.name.clone();
        self.new_sync_file(name, sync_password, provider, kdf, Some(target))
    }

    fn new_sync_file(
        &mut self,
        name: String,
        sync_password: &str,
        provider: ProviderConfig,
        kdf: KdfParams,
        replaces: Option<SyncId>,
    ) -> Result<PendingSyncSetup, SyncError> {
        let sync_id = random_array::<SYNC_ID_LENGTH>(&mut self.rng);
        let state = SyncState {
            name,
            sync_id,
            master_key: random_key(&mut self.rng),
            sync_secret: SyncSecret::random(&mut self.rng),
            provider,
            highest_revision: 1,
            password_change: None,
        };
        let header = SyncHeader::lock(
            sync_password,
            &state.sync_secret,
            sync_id,
            &state.name,
            &state.master_key,
            kdf,
            &mut self.rng,
        )?;
        let file = self.seal_view(replaces.unwrap_or(sync_id), &header, &state.master_key, 1)?;
        Ok(PendingSyncSetup {
            state,
            file,
            replaces,
        })
    }

    /// Takes a prepared sync file into use, once it has been written.
    ///
    /// # Errors
    /// Locked, or the vault cannot be saved.
    pub fn commit_new_sync(&mut self, pending: PendingSyncSetup) -> Result<(), SyncError> {
        self.change_for_sync(|data| match pending.replaces {
            Some(old) => data.replace_target(old, pending.state),
            None => data.add_target(pending.state),
        })
    }

    /// Opens an existing sync file for this device to join; changes nothing.
    ///
    /// # Errors
    /// [`SyncFileError::UnwrapFailed`] for a wrong password or secret, any other
    /// [`SyncFileError`], or locked.
    pub fn prepare_join(
        &mut self,
        file: &[u8],
        secret: SyncSecret,
        sync_password: &str,
        provider: ProviderConfig,
    ) -> Result<PendingJoin, SyncError> {
        let data = self.data()?;
        let (master_key, opened) = open_with_password(sync_password, &secret, file)?;
        if data.sync_state(opened.header.sync_id()).is_some() {
            return Err(SyncError::AlreadyEnabled);
        }
        let name = match opened.header.name() {
            Some(name) if data.name_taken(name, None) => return Err(SyncError::NameTaken),
            Some(name) => name.to_owned(),
            None => DEFAULT_SYNC_NAME.to_owned(),
        };
        Ok(PendingJoin {
            state: SyncState {
                name,
                sync_id: opened.header.sync_id(),
                master_key,
                sync_secret: secret,
                provider,
                highest_revision: opened.revision,
                password_change: None,
            },
            header: opened.header,
            remote: opened.data,
        })
    }

    /// # Errors
    /// Locked.
    pub fn preview_join(&mut self, pending: &PendingJoin) -> Result<JoinPreview, SyncError> {
        let data = self.data()?;
        let default = data.default_target().or(Some(pending.state.sync_id));
        let mine = data.keys_of(pending.state.sync_id, default);
        Ok(preview(data, &mine, &pending.remote))
    }

    /// Combines the accounts this device keeps for the target with the file's, and adds the
    /// target. The first target joined holds everything not placed elsewhere; a later one
    /// holds only what the file brings. The device's own password and vault key stay as
    /// they are.
    ///
    /// # Errors
    /// Locked, the vault cannot be saved, or the upload cannot be built.
    pub fn commit_join(&mut self, pending: PendingJoin) -> Result<SyncStep, SyncError> {
        let PendingJoin {
            state,
            header,
            remote,
        } = pending;
        let (master_key, revision) = (state.master_key.clone(), state.highest_revision);
        let header_was_upgraded = header.name().is_none();
        let (mut local_changed, mut remote_changed) = (false, false);
        let target = state.sync_id;
        let now = self.clock.unix_ms();
        self.change_for_sync(|data| {
            let name = state.name.clone();
            data.add_target(state);
            let default = data.default_target();
            let (mut view, partition) = take(data).split_for(target, default);
            let dropped = drop_duplicates_of(&mut view, &remote);
            let merged = merge(view, remote);
            local_changed = merged.local_changed || dropped;
            remote_changed = merged.remote_changed;
            *data = partition.rejoin(merged.data);
            data.history.record(Event::sync_round(
                now,
                "Joined sync",
                &name,
                &merged.came_in,
                &merged.went_out,
                &[],
            ));
        })?;
        let name = self.sync_state(target)?.name.clone();
        let header = with_a_name(header, &name)?;
        let upload = if remote_changed || header_was_upgraded {
            Some(self.upload(target, &header, &master_key, revision)?)
        } else {
            None
        };
        Ok(SyncStep {
            upload,
            local_changed,
            older_than_seen: false,
            old_password_returned: false,
            renamed: None,
            name_clash: None,
        })
    }

    /// Whether the file holds a revision that this device has not merged: another device
    /// wrote it. Nothing is merged, saved or written (ADR-0037).
    ///
    /// # Errors
    /// [`SyncError::NotEnabled`]; [`SyncFileError::OtherMasterKey`] or
    /// [`SyncFileError::Damaged`]; or the vault is locked.
    pub fn has_unmerged_changes(&mut self, target: SyncId, file: &[u8]) -> Result<bool, SyncError> {
        let state = self.sync_state(target)?;
        let highest = state.highest_revision;
        let opened = open_with_master_key(&state.sync_id, &state.master_key, file)?;
        Ok(opened.revision > highest)
    }

    /// Notes in the history that a round for `target` failed. `reason` is a fixed sentence,
    /// never anything read from a file. The same failure again only renews the time, and only a
    /// new line is saved.
    ///
    /// # Errors
    /// [`SyncError::NotEnabled`], locked, or the vault cannot be saved.
    pub fn note_sync_failure(&mut self, target: SyncId, reason: &str) -> Result<(), SyncError> {
        let name = self.sync_state(target)?.name.clone();
        let now = self.clock.unix_ms();
        let event = Event::new(now, EventKind::Sync, format!("Sync {name} failed"))
            .with_lines(vec![reason.to_owned()]);
        let unlocked = self.unlocked.as_mut().ok_or(SessionError::Locked)?;
        if unlocked.data.history.record_refreshing(event) {
            self.save_now()?;
        }
        Ok(())
    }

    /// One sync round: merges what was read into the vault, saves it, and says what to write.
    ///
    /// # Errors
    /// [`SyncError::NotEnabled`]; [`SyncFileError::OtherMasterKey`] or
    /// [`SyncFileError::Damaged`] (nothing changes, and the file must not be overwritten);
    /// locked; or the vault cannot be saved.
    pub fn sync(&mut self, target: SyncId, file: &[u8]) -> Result<SyncStep, SyncError> {
        let round = self.absorb(target, file)?;
        let upload = if round.file_lacks_something {
            Some(self.upload(target, &round.header, &round.master_key, round.seen)?)
        } else {
            None
        };
        Ok(SyncStep {
            upload,
            ..round.report
        })
    }

    /// Gives the sync another name, in the file, so that every device takes it over. Like a
    /// sync, but the upload carries the new name and is returned even if nothing else changed.
    /// The name changes here once the upload has been recorded. The password slot is not
    /// touched, so no password is needed.
    ///
    /// # Errors
    /// [`SyncError::BadName`], [`SyncError::NameTaken`], or as [`VaultSession::sync`].
    pub fn rename_sync(
        &mut self,
        target: SyncId,
        file: &[u8],
        name: &str,
    ) -> Result<SyncStep, SyncError> {
        let name = checked_name(name)?;
        if self.data()?.name_taken(&name, Some(target)) {
            return Err(SyncError::NameTaken);
        }
        let round = self.absorb(target, file)?;
        let header = round.header.named(&name)?;
        let mut upload = self.upload(target, &header, &round.master_key, round.seen)?;
        upload.new_name = Some(name);
        Ok(SyncStep {
            upload: Some(upload),
            ..round.report
        })
    }

    /// Like [`VaultSession::sync`], but the upload locks the same master key and sync secret
    /// with a new password, and is returned even if nothing else changed.
    ///
    /// # Errors
    /// A wrong device password, [`SyncError::PasswordTooShort`], [`SyncError::PasswordTooWeak`], or as
    /// [`VaultSession::sync`].
    pub fn change_sync_password(
        &mut self,
        target: SyncId,
        device_password: &str,
        file: &[u8],
        new_password: &str,
        kdf: KdfParams,
    ) -> Result<SyncStep, SyncError> {
        check_sync_password(new_password)?;
        self.confirm_for_sync(target, device_password)?;
        let round = self.absorb(target, file)?;
        let name = written_name(&round.header, &self.sync_state(target)?.name);
        let header = self.new_header(target, &name, new_password, kdf)?;
        let mut upload = self.upload(target, &header, &round.master_key, round.seen)?;
        upload.password_change = Some(
            self.sync_state(target)?
                .change_of_lock(round.header.lock_id(), header.lock_id()),
        );
        Ok(SyncStep {
            upload: Some(upload),
            ..round.report
        })
    }

    /// A fresh file from this device's vault with the same master key and sync secret, to
    /// replace a damaged or missing one when the user asks for it. `found` is what is there
    /// now, `None` if nothing is. There is nothing to check the sync password against, so it
    /// simply becomes the sync password.
    ///
    /// # Errors
    /// A wrong device password, [`SyncError::PasswordTooShort`], [`SyncError::PasswordTooWeak`], [`SyncError::NotEnabled`],
    /// [`SyncError::NothingToRepair`] if `found` opens, [`SyncFileError::OtherMasterKey`] or
    /// [`SyncFileError::Unsupported`] if it is a sync file this device must leave alone,
    /// locked, or a failure to derive a key or encrypt.
    pub fn replacement_sync_file(
        &mut self,
        target: SyncId,
        device_password: &str,
        sync_password: &str,
        found: Option<&[u8]>,
        kdf: KdfParams,
    ) -> Result<Upload, SyncError> {
        check_sync_password(sync_password)?;
        self.confirm_for_sync(target, device_password)?;
        if let Some(file) = found {
            self.check_damaged(target, file)?;
        }
        let state = self.sync_state(target)?;
        let (master_key, highest) = (state.master_key.clone(), state.highest_revision);
        let name = self.sync_state(target)?.name.clone();
        let header = self.new_header(target, &name, sync_password, kdf)?;
        self.upload(target, &header, &master_key, highest)
    }

    /// Call once an [`Upload`] has been written.
    ///
    /// # Errors
    /// [`SyncError::NotEnabled`], locked, or the vault cannot be saved.
    pub fn record_upload(&mut self, upload: &Upload) -> Result<(), SyncError> {
        let seen = self.sync_state(upload.target)?.highest_revision;
        if seen >= upload.revision && upload.password_change.is_none() && upload.new_name.is_none()
        {
            return Ok(());
        }
        let now = self.clock.unix_ms();
        self.change_for_sync(|data| {
            let Some(sync) = data.sync_state_mut(upload.target) else {
                return;
            };
            sync.highest_revision = seen.max(upload.revision);
            let mut notes = Vec::new();
            if let Some(change) = &upload.password_change {
                sync.password_change = Some(change.clone());
                notes.push(format!("Changed the sync password of {}", sync.name));
            }
            if let Some(new_name) = &upload.new_name {
                let old = std::mem::replace(&mut sync.name, new_name.clone());
                notes.push(format!("Renamed the sync {old} to {new_name}"));
            }
            for note in notes {
                data.note(now, EventKind::Sync, note);
            }
        })
    }

    /// Allows the sync file to move. Ask this before anything is written to the new place.
    ///
    /// # Errors
    /// A wrong device password, [`SyncError::NotEnabled`], [`SyncError::AlreadyThere`], or
    /// locked.
    pub fn prepare_move(
        &mut self,
        target: SyncId,
        device_password: &str,
        provider: ProviderConfig,
    ) -> Result<PendingMove, SyncError> {
        self.confirm_for_sync(target, device_password)?;
        if self.sync_state(target)?.provider == provider {
            return Err(SyncError::AlreadyThere);
        }
        Ok(PendingMove { target, provider })
    }

    /// Points this device at the new place. `found` is what is there now: it must open with
    /// this device's keys, whether this device copied it there or another one did.
    ///
    /// # Errors
    /// Any [`SyncFileError`] if `found` does not open (the device stays where it was),
    /// [`SyncError::NotEnabled`], locked, or the vault cannot be saved.
    pub fn commit_move(&mut self, pending: PendingMove, found: &[u8]) -> Result<(), SyncError> {
        let state = self.sync_state(pending.target)?;
        open_with_master_key(&state.sync_id, &state.master_key, found)?;
        self.change_for_sync(|data| {
            if let Some(sync) = data.sync_state_mut(pending.target) {
                sync.provider = pending.provider;
            }
        })
    }

    /// Points this device at a file the person chose, for a target whose file was lost
    /// (deleted, renamed, or the access to it gone). Unlike a move, the file may be at the
    /// place the device already uses, and nothing is copied. `found` must open with this
    /// target's keys: another sync's file, or no sync file, is refused.
    ///
    /// # Errors
    /// A wrong device password, any [`SyncFileError`] if `found` does not open (the device
    /// stays where it was), [`SyncError::NotEnabled`], locked, or the vault cannot be saved.
    pub fn reconnect(
        &mut self,
        target: SyncId,
        device_password: &str,
        provider: ProviderConfig,
        found: &[u8],
    ) -> Result<(), SyncError> {
        self.confirm_for_sync(target, device_password)?;
        let state = self.sync_state(target)?;
        open_with_master_key(&state.sync_id, &state.master_key, found)?;
        let now = self.clock.unix_ms();
        self.change_for_sync(|data| {
            let Some(sync) = data.sync_state_mut(target) else {
                return;
            };
            sync.provider = provider;
            let name = sync.name.clone();
            data.note(
                now,
                EventKind::Sync,
                format!("Reconnected {name} to a sync file"),
            );
        })
    }

    /// Forgets the sync target; the sync file stays where it is. Its records on this device
    /// stay (kept here only) or are removed, as asked.
    ///
    /// # Errors
    /// A wrong device password, [`SyncError::NotEnabled`], locked, or the vault cannot be
    /// saved.
    pub fn disable_sync(
        &mut self,
        target: SyncId,
        device_password: &str,
        records: LeaveRecords,
    ) -> Result<(), SyncError> {
        self.confirm_for_sync(target, device_password)?;
        self.change_for_sync(|data| data.leave_target(target, records))
    }

    /// Makes `target` what records without a place of their own follow. Nothing moves.
    ///
    /// # Errors
    /// [`SyncError::NotEnabled`], locked, or the vault cannot be saved.
    pub fn set_default_sync(&mut self, target: SyncId) -> Result<(), SyncError> {
        self.sync_state(target)?;
        self.change_for_sync(|data| {
            let _ = data.set_default_target(target);
        })
    }

    /// The sync secret, for adding a device or printing the recovery sheet.
    ///
    /// # Errors
    /// A wrong device password, [`SyncError::NotEnabled`], or locked.
    pub fn reveal_sync_secret(
        &mut self,
        target: SyncId,
        device_password: &str,
    ) -> Result<SyncSecret, SyncError> {
        self.confirm_for_sync(target, device_password)?;
        Ok(self.sync_state(target)?.sync_secret.clone())
    }

    fn confirm_for_sync(&mut self, target: SyncId, device_password: &str) -> Result<(), SyncError> {
        self.sync_state(target)?;
        Ok(self.verify_password(device_password)?)
    }

    /// Only a file that is broken may be replaced: not one that opens, belongs to another
    /// master key or was written by a newer version.
    fn check_damaged(&mut self, target: SyncId, file: &[u8]) -> Result<(), SyncError> {
        let state = self.sync_state(target)?;
        match open_with_master_key(&state.sync_id, &state.master_key, file) {
            Ok(_) => Err(SyncError::NothingToRepair),
            Err(
                SyncFileError::Damaged | SyncFileError::InvalidHeader | SyncFileError::NotASyncFile,
            ) => Ok(()),
            Err(other) => Err(other.into()),
        }
    }

    fn sync_state(&mut self, target: SyncId) -> Result<&SyncState, SyncError> {
        self.data()?.sync_state(target).ok_or(SyncError::NotEnabled)
    }

    /// Merges the file into the vault and notes the revision seen; saves only if something
    /// changed.
    fn absorb(&mut self, target: SyncId, file: &[u8]) -> Result<Round, SyncError> {
        let state = self.sync_state(target)?;
        let (master_key, highest) = (state.master_key.clone(), state.highest_revision);
        let OpenedSyncFile {
            header,
            revision,
            data: remote,
        } = open_with_master_key(&state.sync_id, &master_key, file)?;
        let seen = revision.max(highest);
        let header_was_upgraded = header.name().is_none();
        let header = with_a_name(header, &state.name)?;

        let now = self.clock.unix_ms();
        let unlocked = self.unlocked.as_mut().ok_or(SessionError::Locked)?;
        let default = unlocked.data.default_target();
        let (view, partition) = take(&mut unlocked.data).split_for(target, default);
        let merged = merge(view, remote);
        let (came_in, to_send) = (merged.came_in, merged.went_out);
        unlocked.data = partition.rejoin(merged.data);
        let mut must_save = merged.local_changed || unlocked.dirty;
        let mut old_password_returned = false;
        if let Some(sync) = unlocked.data.sync_state_mut(target) {
            must_save |= sync.highest_revision != seen;
            sync.highest_revision = seen;
            let watched = sync.password_change.is_some();
            old_password_returned = sync.check_lock(&header.lock_id());
            must_save |= watched && !old_password_returned;
        }
        let older_than_seen = revision < highest;
        let (renamed, name_clash) = take_over_name(&mut unlocked.data, target, &header);
        must_save |= renamed.is_some();
        let mut notices = Vec::new();
        if older_than_seen {
            notices.push("The file is older than one seen before.".to_owned());
        }
        if old_password_returned {
            notices.push("The old sync password opens the file again.".to_owned());
        }
        if let Some(Renamed { from, to }) = &renamed {
            notices.push(format!("Renamed from {from} to {to} on another device."));
        }
        let event = Event::sync_round(
            now,
            "Synced",
            &unlocked
                .data
                .sync_state(target)
                .map_or_default(|sync| sync.name.clone()),
            &came_in,
            &to_send,
            &notices.iter().map(String::as_str).collect::<Vec<_>>(),
        );
        must_save |= !event.lines.is_empty();
        unlocked.data.history.record_refreshing(event);
        if must_save {
            self.save_now()?;
        }
        Ok(Round {
            master_key,
            seen,
            file_lacks_something: merged.remote_changed || header_was_upgraded,
            header,
            report: SyncStep {
                upload: None,
                local_changed: merged.local_changed,
                older_than_seen,
                old_password_returned,
                renamed,
                name_clash,
            },
        })
    }

    fn change_for_sync(&mut self, change: impl FnOnce(&mut VaultData)) -> Result<(), SyncError> {
        self.enforce_idle_timeout();
        let unlocked = self.unlocked.as_mut().ok_or(SessionError::Locked)?;
        change(&mut unlocked.data);
        self.save_now()
    }

    fn save_now(&mut self) -> Result<(), SyncError> {
        let unlocked = self.unlocked.as_mut().ok_or(SessionError::Locked)?;
        unlocked.dirty = true;
        Ok(Self::persist(unlocked, &mut self.storage, &mut self.rng)?)
    }

    /// A new password slot for the current master key and sync secret.
    fn new_header(
        &mut self,
        target: SyncId,
        name: &str,
        password: &str,
        kdf: KdfParams,
    ) -> Result<SyncHeader, SyncError> {
        let state = self.sync_state(target)?;
        let (sync_id, master_key, secret) = (
            state.sync_id,
            state.master_key.clone(),
            state.sync_secret.clone(),
        );
        Ok(SyncHeader::lock(
            password,
            &secret,
            sync_id,
            name,
            &master_key,
            kdf,
            &mut self.rng,
        )?)
    }

    /// What the target keeps, under the revision after `seen`.
    fn upload(
        &mut self,
        target: SyncId,
        header: &SyncHeader,
        master_key: &MasterKey,
        seen: u64,
    ) -> Result<Upload, SyncError> {
        let revision = seen.checked_add(1).ok_or(SyncError::RevisionExhausted)?;
        Ok(Upload {
            target,
            file: self.seal_view(target, header, master_key, revision)?,
            revision,
            password_change: None,
            new_name: None,
        })
    }

    /// The shared data of the records that belong to `target`. A target not yet in the
    /// list is the default if there is none.
    fn seal_view(
        &mut self,
        target: SyncId,
        header: &SyncHeader,
        master_key: &MasterKey,
        revision: u64,
    ) -> Result<Vec<u8>, SyncError> {
        let unlocked = self.unlocked.as_mut().ok_or(SessionError::Locked)?;
        let default = unlocked.data.default_target().or(Some(target));
        let (view, partition) = take(&mut unlocked.data).split_for(target, default);
        let sealed = header.seal(master_key, revision, &view, &mut self.rng);
        unlocked.data = partition.rejoin(view);
        Ok(sealed?)
    }
}

/// A file that has no name yet (version 1) gets the one this device has, the next time it is
/// written; one that has a name keeps it.
fn with_a_name(header: SyncHeader, local_name: &str) -> Result<SyncHeader, SyncFileError> {
    if header.name().is_some() {
        Ok(header)
    } else {
        header.named(local_name)
    }
}

fn written_name(header: &SyncHeader, local_name: &str) -> String {
    header.name().unwrap_or(local_name).to_owned()
}

fn checked_name(name: &str) -> Result<String, SyncError> {
    let name = name.trim();
    if is_valid_name(name) {
        Ok(name.to_owned())
    } else {
        Err(SyncError::BadName)
    }
}

/// Takes over the name the file gives, unless another sync here has it.
fn take_over_name(
    data: &mut VaultData,
    target: SyncId,
    header: &SyncHeader,
) -> (Option<Renamed>, Option<String>) {
    let Some(file_name) = header.name() else {
        return (None, None);
    };
    let local = data.sync_state(target).map(|sync| sync.name.clone());
    if local.as_deref().is_none_or(|local| local == file_name) {
        return (None, None);
    }
    if data.name_taken(file_name, Some(target)) {
        return (None, Some(file_name.to_owned()));
    }
    let from = local.unwrap_or_default();
    if let Some(sync) = data.sync_state_mut(target) {
        file_name.clone_into(&mut sync.name);
    }
    (
        Some(Renamed {
            from,
            to: file_name.to_owned(),
        }),
        None,
    )
}

/// What reading the file taught this device.
struct Round {
    header: SyncHeader,
    master_key: MasterKey,
    seen: u64,
    file_lacks_something: bool,
    /// What the caller is told, still without an upload.
    report: SyncStep,
}

/// Counted after Unicode normalisation, the form the key is derived from.
fn check_sync_password(password: &str) -> Result<(), SyncError> {
    let normalised: Zeroizing<String> = Zeroizing::new(password.nfkc().collect());
    if normalised.chars().count() < MIN_SYNC_PASSWORD_CHARS {
        return Err(SyncError::PasswordTooShort);
    }
    if !password_strength(&normalised).is_acceptable() {
        return Err(SyncError::PasswordTooWeak);
    }
    Ok(())
}

fn take(data: &mut VaultData) -> VaultData {
    std::mem::replace(data, VaultData::empty(0))
}

fn same_account(a: &Entry, b: &Entry) -> bool {
    a.otp_type == b.otp_type
        && a.issuer == b.issuer
        && a.account == b.account
        && a.secret.as_bytes() == b.secret.as_bytes()
        && a.params == b.params
}

/// Local accounts that are identical to one in the file under another id. Each account in the
/// file stands in for at most one of them, and none that this device already has by id.
fn duplicate_ids(
    local: &VaultData,
    mine: &HashSet<EntryId>,
    remote: &VaultData,
) -> HashSet<EntryId> {
    let known_to_the_file =
        |id: EntryId| remote.entry(id).is_some() || remote.tombstones.iter().any(|t| t.id == id);
    let mut stood_in = HashSet::new();
    let mut duplicates = HashSet::new();
    let candidates = local
        .entries
        .iter()
        .filter(|e| mine.contains(&e.id) && !known_to_the_file(e.id));
    for entry in candidates {
        let twin = remote.entries.iter().find(|candidate| {
            local.entry(candidate.id).is_none()
                && !stood_in.contains(&candidate.id)
                && same_account(entry, candidate)
        });
        if let Some(twin) = twin {
            stood_in.insert(twin.id);
            duplicates.insert(entry.id);
        }
    }
    duplicates
}

/// Removes them without a deletion marker: their ids were never in this file. Returns
/// whether there were any.
fn drop_duplicates_of(local: &mut VaultData, remote: &VaultData) -> bool {
    let mine = local.entries.iter().map(|entry| entry.id).collect();
    let duplicates = duplicate_ids(local, &mine, remote);
    local
        .entries
        .retain(|entry| !duplicates.contains(&entry.id));
    !duplicates.is_empty()
}

fn preview(local: &VaultData, mine: &HashSet<EntryId>, remote: &VaultData) -> JoinPreview {
    let duplicates = duplicate_ids(local, mine, remote).len();
    let deleted_in = |entry: &Entry, copy: &VaultData| {
        copy.tombstones
            .iter()
            .any(|t| t.id == entry.id && t.deleted_at >= entry.updated_at)
    };
    let new_here = remote
        .entries
        .iter()
        .filter(|entry| local.entry(entry.id).is_none() && !deleted_in(entry, local))
        .count();
    JoinPreview {
        // The twin of a dropped duplicate takes its place, so the list does not grow by it.
        added: new_here.saturating_sub(duplicates),
        duplicates,
        removed: local
            .entries
            .iter()
            .filter(|entry| mine.contains(&entry.id) && deleted_in(entry, remote))
            .count(),
    }
}

#[cfg(test)]
#[path = "sync_ops_tests.rs"]
mod tests;
