//! What each IPC command does, independent of Tauri so it can be tested directly.

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use mfa_core::biometric::NoBiometrics;
use mfa_core::otp::OtpRegistry;
use mfa_core::vault::{
    Clock, Entry, EntryChanges, EntryId, ExportOptions, Folder, ImportOp, KdfParams, LockPolicy,
    NewEntry, NewFolder, Placement, ProviderConfig, Rng, Storage, SyncId, SyncImport, SyncSecret,
    SyncState, SystemEvent, VaultError, VaultSession, open_with_master_key, read_export,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use mfa_sync::ProviderRegistry;
use zeroize::Zeroizing;

use mfa_formats::archive::{is_zip, read_single_file};
use mfa_formats::import::{MAX_IMPORT_BYTES, all_importers, importer};
use mfa_formats::merge::{Decision, MergeStatus, PlannedItem, build_ops, plan_merge};
use mfa_formats::migration::{is_migration_link, parse_migration_link};
use mfa_formats::otpauth::parse_otpauth;
use mfa_formats::qr::{MAX_FILE_BYTES, decode_qr_image};

use super::auto_sync::{Schedule, SyncHealth};
use super::biometric_service::SharedBiometrics;
use super::device_settings::{MemorySettings, SettingsStore};
use super::dto::{
    DraftEditsRequest, DraftView, DuplicateKind, DuplicateView, EntryChangesRequest, EntryView,
    ImportChoice, ImportDecision, ImportFolderView, ImportFormatView, ImportItemView,
    ImportPreview, ImportResult, ImportStatus, ImportSyncChoice, ImportSyncView, NewEntryRequest,
    OtpTypeView, PasswordChangeView, RevealedSecret, SkippedItemView, VaultStatus, apply_edits,
    draft_views, entry_views, otp_type_views, parse_entry_id,
};
use super::error::{IpcError, IpcErrorCode};
use super::picker_excuse::{Now, PickerExcuse};
use super::sync_file::{NoDocuments, SyncFile, builtin_registry};
use super::sync_service::{PendingSync, encode_target, parse_target};

pub struct VaultService<S: Storage, C: Clock, R: Rng> {
    pub(super) session: VaultSession<S, C, R>,
    pub(super) clock: C,
    pub(super) biometrics: SharedBiometrics,
    pub(super) device: Box<dyn SettingsStore>,
    pub(super) registry: OtpRegistry,
    /// Accounts read from links or QR codes, awaiting confirmation. Dropped when the vault locks.
    drafts: Vec<NewEntry>,
    /// A file read for import, awaiting the user's choices. Dropped when the vault locks.
    pending_import: Option<PendingImport>,
    /// Sync being set up, and the file chosen for it. Dropped when the vault locks.
    pub(super) pending_sync: Option<PendingSync>,
    pub(super) chosen_sync_file: Option<ProviderConfig>,
    /// For an import of an export file: the file chosen in the dialog for a sync target whose
    /// own place cannot be reached here, by the file's target id (ADR-0052). Only ever set from
    /// the dialog, never from a path the page supplied. Dropped when the vault locks.
    import_sync_files: BTreeMap<SyncId, ProviderConfig>,
    /// Shared, so a round can open a provider and use it after letting go of the service.
    pub(super) providers: Arc<ProviderRegistry>,
    picker_excuse: PickerExcuse,
    pub(super) schedule: Schedule,
    pub(super) health: SyncHealth,
}

struct PendingImport {
    definitions: Vec<NewEntry>,
    /// Set when the file is an export file (ADR-0052).
    export: Option<ExportImport>,
}

/// The halves of a previewed export file (ADR-0052): the file's folders and the folder each
/// account sits in, by the file's folder ids, and the file's sync targets with their placements.
/// The folder plan is made against the vault when the file is applied, not when it is previewed.
#[derive(Clone)]
struct ExportImport {
    folders: Vec<Folder>,
    /// Parallel to the previewed definitions: the file's folder id per account, `None` for an
    /// account the file holds outside any folder.
    placements: Vec<Option<EntryId>>,
    /// The file's sync targets, in the file's order.
    syncs: Vec<SyncState>,
    /// The file's entry ids, parallel to the previewed definitions, so a sync placement can be
    /// found for each account.
    entry_ids: Vec<EntryId>,
    /// The file's placements, by the file's record ids.
    record_placements: BTreeMap<EntryId, Placement>,
}

impl<S: Storage, C: Clock + Clone, R: Rng> VaultService<S, C, R> {
    pub fn new(storage: S, clock: C, rng: R) -> Self {
        Self {
            session: VaultSession::new(storage, clock.clone(), rng, LockPolicy::default()),
            clock,
            biometrics: SharedBiometrics::new(Box::new(NoBiometrics)),
            device: Box::new(MemorySettings::default()),
            registry: OtpRegistry::with_builtins(),
            drafts: Vec::new(),
            pending_import: None,
            pending_sync: None,
            chosen_sync_file: None,
            import_sync_files: BTreeMap::new(),
            providers: builtin_registry(Box::new(NoDocuments)),
            picker_excuse: PickerExcuse::default(),
            schedule: Schedule::default(),
            health: SyncHealth::default(),
        }
    }

    pub fn status(&mut self) -> Result<VaultStatus, IpcError> {
        Ok(VaultStatus {
            exists: self.session.vault_exists()?,
            unlocked: self.session.is_unlocked(),
        })
    }

    pub fn create_vault(&mut self, password: &str, kdf: KdfParams) -> Result<(), IpcError> {
        if password.is_empty() {
            return Err(IpcError::invalid_input("the password is empty"));
        }
        self.session.create(password, kdf)?;
        self.note_password_typed();
        Ok(())
    }

    pub fn unlock(&mut self, password: &str) -> Result<(), IpcError> {
        self.session.unlock(password)?;
        self.note_password_typed();
        Ok(())
    }

    /// The OTP types a form can offer; needs no unlocked vault.
    pub fn otp_types(&self) -> Vec<OtpTypeView> {
        otp_type_views(&self.registry)
    }

    /// Sets how long the vault may sit idle before it locks; `None` turns the idle lock off.
    /// Locking on background and suspend stays as the default policy says.
    pub fn set_idle_lock(&mut self, seconds: Option<u32>) -> Result<(), IpcError> {
        if seconds == Some(0) {
            return Err(IpcError::invalid_input(
                "the idle time must be at least one second",
            ));
        }
        self.session.set_policy(LockPolicy {
            idle_timeout: seconds.map(|s| Duration::from_secs(u64::from(s))),
            ..LockPolicy::default()
        });
        Ok(())
    }

    pub fn lock(&mut self) {
        self.session.lock();
        self.drop_pending();
    }

    pub fn notify(&mut self, event: SystemEvent) {
        let now = self.now();
        if event == SystemEvent::Backgrounded && self.picker_excuse.covers_leaving(now) {
            return;
        }
        self.session.notify(event);
        self.drop_pending_if_locked();
    }

    /// The user is about to leave for a system screen: the file picker (ADR-0017) or a password manager (ADR-0028).
    pub fn expect_system_screen(&mut self) {
        if self.session.is_unlocked() {
            let now = self.now();
            self.picker_excuse.grant(now);
        }
    }

    /// The app is on the screen again; an excuse never outlasts its trip by more than the short follow-up.
    pub fn return_to_foreground(&mut self) {
        self.lock_if_picker_overstayed();
        let now = self.now();
        self.picker_excuse.returned(now);
        self.schedule.foregrounded(now.monotonic_ms);
    }

    fn lock_if_picker_overstayed(&mut self) {
        if self.picker_excuse.is_overstayed(self.now()) {
            self.picker_excuse.clear();
            self.notify(SystemEvent::Backgrounded);
        }
    }

    pub(super) fn now(&self) -> Now {
        Now {
            monotonic_ms: self.clock.monotonic_ms(),
            unix_ms: self.clock.unix_ms(),
        }
    }

    pub fn tick(&mut self) {
        self.lock_if_picker_overstayed();
        self.session.tick();
        self.drop_pending_if_locked();
    }

    fn drop_pending_if_locked(&mut self) {
        if !self.session.is_unlocked() {
            self.drop_pending();
        }
    }

    fn drop_pending(&mut self) {
        self.drafts.clear();
        self.pending_import = None;
        self.pending_sync = None;
        self.chosen_sync_file = None;
        self.import_sync_files.clear();
    }

    pub(super) fn require_unlocked(&mut self) -> Result<(), IpcError> {
        self.drop_pending_if_locked();
        if self.session.is_unlocked() {
            Ok(())
        } else {
            Err(IpcError::new(IpcErrorCode::Locked))
        }
    }

    /// Reads an `otpauth://` link, or a Google Authenticator `otpauth-migration://` link
    /// (which may hold several accounts), into drafts, replacing any earlier drafts.
    pub fn draft_from_link(&mut self, text: &str) -> Result<Vec<DraftView>, IpcError> {
        self.require_unlocked()?;
        self.drafts = drafts_from_link(text, &self.registry)?;
        Ok(draft_views(&self.drafts))
    }

    /// Reads every authenticator QR code in a PNG or JPEG image (given as base64) into drafts,
    /// replacing any earlier drafts. Other QR codes in the image are ignored.
    pub fn draft_from_image(&mut self, image_base64: &str) -> Result<Vec<DraftView>, IpcError> {
        self.require_unlocked()?;
        let bytes = decode_base64_image(image_base64)?;
        let texts = decode_qr_image(&bytes)?;
        let mut drafts = Vec::new();
        let mut first_problem = None;
        for text in texts {
            match drafts_from_link(&text, &self.registry) {
                Ok(found) => drafts.extend(found),
                Err(error) => {
                    first_problem.get_or_insert(error);
                }
            }
        }
        if drafts.is_empty() {
            return Err(first_problem.unwrap_or_else(|| {
                IpcError::invalid_input("the QR code is not an authenticator link")
            }));
        }
        self.drafts = drafts;
        Ok(draft_views(&self.drafts))
    }

    /// Reads a sync secret from its QR code in an image (given as base64), as the text a
    /// person would type. Other QR codes in the image are ignored.
    pub fn sync_secret_from_image(&mut self, image_base64: &str) -> Result<String, IpcError> {
        self.require_unlocked()?;
        let bytes = decode_base64_image(image_base64)?;
        decode_qr_image(&bytes)?
            .iter()
            .find_map(|text| SyncSecret::parse(text).ok())
            .map(|secret| secret.to_text().as_str().to_owned())
            .ok_or_else(|| IpcError::invalid_input("the QR code is not a sync secret"))
    }

    /// Adds a draft with the user's edits; on success all drafts are dropped.
    pub fn add_draft(
        &mut self,
        draft_id: u32,
        edits: DraftEditsRequest,
    ) -> Result<String, IpcError> {
        self.require_unlocked()?;
        let draft = usize::try_from(draft_id)
            .ok()
            .and_then(|index| self.drafts.get(index))
            .ok_or(IpcError::new(IpcErrorCode::NotFound))?;
        let new = apply_edits(draft, edits);
        let id = self.session.add_entry(new, &self.registry)?.to_string();
        self.drafts.clear();
        Ok(id)
    }

    /// Whether the account about to be added is already in the vault.
    pub fn check_duplicate(
        &mut self,
        request: NewEntryRequest,
    ) -> Result<Option<DuplicateView>, IpcError> {
        let candidate = NewEntry::try_from(request)?;
        self.duplicate_of(&candidate)
    }

    /// The same for a draft with the edits applied.
    pub fn check_draft_duplicate(
        &mut self,
        draft_id: u32,
        edits: DraftEditsRequest,
    ) -> Result<Option<DuplicateView>, IpcError> {
        self.require_unlocked()?;
        let candidate = {
            let draft = usize::try_from(draft_id)
                .ok()
                .and_then(|index| self.drafts.get(index))
                .ok_or(IpcError::new(IpcErrorCode::NotFound))?;
            apply_edits(draft, edits)
        };
        self.duplicate_of(&candidate)
    }

    fn duplicate_of(&mut self, candidate: &NewEntry) -> Result<Option<DuplicateView>, IpcError> {
        let data = self.session.data()?;
        let Some(status) = plan_merge(data, std::slice::from_ref(candidate))
            .into_iter()
            .next()
        else {
            return Ok(None);
        };
        let view = |kind, id| {
            data.entry(id).map(|entry| DuplicateView {
                kind,
                matches: format!("{} · {}", entry.issuer, entry.account),
            })
        };
        Ok(match status {
            MergeStatus::DuplicateOfVault(id) => view(DuplicateKind::SameAccount, id),
            MergeStatus::ConflictWithVault(id) => view(DuplicateKind::SameNameOtherKey, id),
            MergeStatus::SameSecretUnderOtherName(id) => view(DuplicateKind::SameKeyOtherName, id),
            MergeStatus::New | MergeStatus::DuplicateOfEarlierItem(_) => None,
        })
    }

    pub fn discard_drafts(&mut self) {
        self.drafts.clear();
    }

    /// The file formats the import screen can offer; needs no unlocked vault.
    pub fn import_formats(&self) -> Vec<ImportFormatView> {
        all_importers()
            .iter()
            .map(|format| ImportFormatView {
                id: format.id().to_owned(),
                label: format.label().to_owned(),
            })
            .collect()
    }

    /// Reads a file's text with the chosen format and says what importing it would do. Nothing
    /// in the vault changes; the file's accounts wait here (replacing any earlier import).
    pub fn import_preview(
        &mut self,
        format: &str,
        file: &[u8],
        password: &str,
    ) -> Result<ImportPreview, IpcError> {
        self.require_unlocked()?;
        let format =
            importer(format).ok_or_else(|| IpcError::invalid_input("unknown file format"))?;
        let content = file_content(file, password)?;
        let batch = format
            .parse(&content, &self.registry)
            .map_err(|error| IpcError::invalid_input(error.to_string()))?;
        let skipped = batch
            .skipped
            .iter()
            .map(|item| SkippedItemView {
                position: saturating_position(item.position),
                reason: item.reason.clone(),
            })
            .collect();
        let (positions, definitions): (Vec<_>, Vec<_>) = batch
            .entries
            .into_iter()
            .map(|entry| (entry.position, entry.definition))
            .unzip();
        let items = self.item_views(&definitions, &positions)?;
        self.pending_import = Some(PendingImport {
            definitions,
            export: None,
        });
        Ok(ImportPreview {
            items,
            skipped,
            folders: Vec::new(),
            syncs: Vec::new(),
        })
    }

    /// Reads an export file (ADR-0052) and says what importing it would do: its accounts
    /// through the same checks as any import, its folders planned by name and shown with the
    /// accounts that sit in them. Nothing in the vault changes; the file's accounts and folders
    /// wait here (replacing any earlier import).
    ///
    /// # Errors
    /// [`IpcErrorCode::Locked`], [`IpcErrorCode::WrongPassword`] for the wrong export password,
    /// [`IpcErrorCode::InvalidInput`] for a file that is not an export, or
    /// [`IpcErrorCode::CorruptVault`] for a damaged one.
    pub fn import_export_preview(
        &mut self,
        file: &[u8],
        password: &str,
    ) -> Result<ImportPreview, IpcError> {
        self.require_unlocked()?;
        let contents = read_export(password, file).map_err(export_read_error)?;
        let positions: Vec<usize> = (1..=contents.entries.len()).collect();
        let placements: Vec<Option<EntryId>> =
            contents.entries.iter().map(|entry| entry.folder).collect();
        let entry_ids: Vec<EntryId> = contents.entries.iter().map(|entry| entry.id).collect();
        let definitions: Vec<NewEntry> = contents.entries.iter().map(entry_definition).collect();
        // The folder plan is made again when the file is applied; making one now refuses a file
        // whose folders the vault would refuse, before any of its accounts are offered.
        self.session.plan_export_import(&contents.folders)?;
        let mut items = self.item_views(&definitions, &positions)?;
        // The preview shows the file's folders and what sits in them (ADR-0052): every account
        // carries the index of the folder it sits in. A parent the file does not carry reads as
        // the root, as the plan does.
        let folder_positions: BTreeMap<EntryId, u32> = contents
            .folders
            .iter()
            .enumerate()
            .map(|(index, folder)| (folder.id, index as u32))
            .collect();
        let folders: Vec<ImportFolderView> = contents
            .folders
            .iter()
            .map(|folder| ImportFolderView {
                name: folder.name.clone(),
                color: folder.color.clone(),
                icon: folder.icon.clone(),
                parent: folder
                    .parent
                    .and_then(|parent| folder_positions.get(&parent).copied()),
            })
            .collect();
        for (item, placement) in items.iter_mut().zip(&placements) {
            item.folder = placement.and_then(|folder| folder_positions.get(&folder).copied());
        }
        // The preview shows the file's sync targets and says, for each, whether this device can
        // reach the file's own place (ADR-0052), so a person can adopt or skip and pick a new
        // place where it cannot. The held check is made against the vault as it is now.
        let held_ids: BTreeSet<SyncId> = self
            .session
            .data()?
            .syncs
            .iter()
            .map(|state| state.sync_id)
            .collect();
        let syncs: Vec<ImportSyncView> = contents
            .syncs
            .iter()
            .map(|state| {
                let reachable = match self.providers.open(&state.provider) {
                    Ok(mut provider) => provider
                        .read()
                        .map(|snapshot| snapshot.is_some())
                        .unwrap_or(false),
                    Err(_) => false,
                };
                let location = if reachable {
                    self.providers.location(&state.provider).unwrap_or_default()
                } else {
                    String::new()
                };
                ImportSyncView {
                    sync_id: encode_target(state.sync_id),
                    name: state.name.clone(),
                    location,
                    reachable,
                    held: held_ids.contains(&state.sync_id),
                }
            })
            .collect();
        self.pending_import = Some(PendingImport {
            definitions,
            export: Some(ExportImport {
                folders: contents.folders,
                placements,
                syncs: contents.syncs,
                entry_ids,
                record_placements: contents.placements,
            }),
        });
        Ok(ImportPreview {
            items,
            skipped: Vec::new(),
            folders,
            syncs,
        })
    }

    fn item_views(
        &mut self,
        definitions: &[NewEntry],
        positions: &[usize],
    ) -> Result<Vec<ImportItemView>, IpcError> {
        let data = self.session.data()?;
        let statuses = plan_merge(data, definitions);
        let name_of = |id| {
            data.entry(id)
                .map(|entry| format!("{} · {}", entry.issuer, entry.account))
        };
        Ok(definitions
            .iter()
            .zip(positions)
            .zip(&statuses)
            .enumerate()
            .map(|(index, ((definition, position), status))| {
                let (view_status, matches, can_replace) = match *status {
                    MergeStatus::New => (ImportStatus::New, None, false),
                    MergeStatus::DuplicateOfVault(id) => {
                        (ImportStatus::DuplicateInVault, name_of(id), true)
                    }
                    MergeStatus::ConflictWithVault(id) => {
                        (ImportStatus::Conflict, name_of(id), true)
                    }
                    MergeStatus::SameSecretUnderOtherName(id) => {
                        (ImportStatus::AlreadyUnderOtherName, name_of(id), true)
                    }
                    MergeStatus::DuplicateOfEarlierItem(earlier) => (
                        ImportStatus::DuplicateInFile,
                        Some(format!("line {}", positions[earlier])),
                        false,
                    ),
                };
                ImportItemView {
                    item_id: saturating_position(index),
                    position: saturating_position(*position),
                    otp_type: definition.otp_type.clone(),
                    issuer: definition.issuer.clone(),
                    account: definition.account.clone(),
                    status: view_status,
                    matches,
                    can_replace,
                    default_decision: decision_to_view(Decision::default_for(*status)),
                    folder: None,
                }
            })
            .collect())
    }

    /// Applies the user's choices to the previewed file as one saved change. Items without a
    /// choice are skipped, and a sync target without a choice is adopted, as the preview starts
    /// from. The comparison with the vault is redone first, so a vault that changed since the
    /// preview is respected. On success the pending file is dropped.
    pub fn import_apply(
        &mut self,
        choices: Vec<ImportChoice>,
        syncs: Vec<ImportSyncChoice>,
    ) -> Result<ImportResult, IpcError> {
        self.require_unlocked()?;
        let pending = self
            .pending_import
            .as_ref()
            .ok_or(IpcError::new(IpcErrorCode::NotFound))?;
        let decisions = decisions_by_item(&choices, pending.definitions.len())?;
        let export = pending.export.clone();
        let statuses = plan_merge(self.session.data()?, &pending.definitions);
        let items: Vec<PlannedItem> = pending
            .definitions
            .iter()
            .zip(statuses)
            .zip(&decisions)
            .map(|((definition, status), decision)| PlannedItem {
                definition: copy_definition(definition),
                status,
                decision: *decision,
            })
            .collect();
        match export {
            Some(export) => self.apply_export(decisions, items, export, syncs),
            None => self.apply_previewed(items),
        }
    }

    /// Applies the choices to a previewed file that is not an export file: the ops go in as one
    /// saved change.
    fn apply_previewed(&mut self, items: Vec<PlannedItem>) -> Result<ImportResult, IpcError> {
        let total = items.len();
        let session = &mut self.session;
        let ops = build_ops(items, || session.new_entry_id())
            .map_err(|error| IpcError::invalid_input(error.to_string()))?;
        let replaced = count_replaced(&ops);
        let added = ops.len() - replaced;
        let outcome = self.session.import(ops, &self.registry);
        self.forget_pending_if_applied(outcome.is_ok());
        outcome?;
        Ok(import_result(total, added, replaced))
    }

    /// Applies the choices to a previewed export file (ADR-0052): the folder plan is made
    /// against the vault as it is now, the folders and accounts go in as one change, the added
    /// accounts land in the folder the file put them in, and the file's sync targets are adopted
    /// — the ones the person skipped stay out, and an adopted one whose place cannot be reached
    /// here is pointed at the file the dialog chose — with their placements on the records the
    /// import creates.
    fn apply_export(
        &mut self,
        decisions: Vec<Decision>,
        items: Vec<PlannedItem>,
        export: ExportImport,
        sync_choices: Vec<ImportSyncChoice>,
    ) -> Result<ImportResult, IpcError> {
        let total = items.len();
        let plan = self.session.plan_export_import(&export.folders)?;
        let creates: Vec<(EntryId, NewFolder)> = plan
            .iter()
            .filter_map(|folder| {
                folder
                    .create
                    .as_ref()
                    .map(|create| (folder.target, create.clone()))
            })
            .collect();
        // The file's sync targets: a skipped one stays out, and an adopted one whose place cannot
        // be reached here is pointed at the file the dialog chose, checked to open with this sync's
        // keys so another sync's file cannot take its place (ADR-0052). The session is not held
        // while the chosen file is read.
        let skipped: BTreeSet<SyncId> = sync_choices
            .iter()
            .filter(|choice| !choice.adopt)
            .map(|choice| parse_target(&choice.sync_id))
            .collect::<Result<_, _>>()?;
        let mut adopted: Vec<SyncState> = Vec::new();
        for mut state in export.syncs {
            if skipped.contains(&state.sync_id) {
                continue;
            }
            if let Some(config) = self.import_sync_files.get(&state.sync_id).cloned() {
                let found = self
                    .providers
                    .open(&config)?
                    .read()?
                    .ok_or_else(|| IpcError::new(IpcErrorCode::SyncFileMissing))?;
                open_with_master_key(&state.sync_id, &state.master_key, &found.bytes)?;
                state.provider = config;
            }
            adopted.push(state);
        }
        // The file's own ids are reused wherever the vault holds nothing under them, so the
        // first sync round after a migration matches the records by id and converges instead
        // of doubling them (ADR-0052). One id per Add, in the order of the items; a taken id
        // gets a fresh one.
        let known: BTreeSet<EntryId> = {
            let data = self.session.data()?;
            data.entries
                .iter()
                .map(|entry| entry.id)
                .chain(data.folders.iter().map(|folder| folder.id))
                .chain(data.tombstones.iter().map(|tombstone| tombstone.id))
                .collect()
        };
        let mut handed: BTreeSet<EntryId> = BTreeSet::new();
        let mut ids_for_adds: Vec<EntryId> = Vec::new();
        let session = &mut self.session;
        for (index, item) in items.iter().enumerate() {
            if !matches!(item.decision, Decision::Add) {
                continue;
            }
            let from_file = export
                .entry_ids
                .get(index)
                .copied()
                .filter(|id| !known.contains(id) && handed.insert(*id));
            let id = match from_file {
                Some(id) => id,
                None => {
                    let fresh = session.new_entry_id();
                    handed.insert(fresh);
                    fresh
                }
            };
            ids_for_adds.push(id);
        }
        let mut queue = ids_for_adds.iter().copied();
        let ops = build_ops(items, || {
            queue.next().unwrap_or_else(|| session.new_entry_id())
        })
        .map_err(|error| IpcError::invalid_input(error.to_string()))?;
        // build_ops asked for one id per Add, in the order of the items.
        let mut placements: Vec<(EntryId, EntryId)> = Vec::new();
        let mut record_placements: Vec<(EntryId, Placement)> = Vec::new();
        let mut fresh = ids_for_adds.iter().copied();
        for (index, decision) in decisions.iter().enumerate() {
            if !matches!(decision, Decision::Add) {
                continue;
            }
            let Some(id) = fresh.next() else {
                continue;
            };
            if let Some(folder) = export
                .placements
                .get(index)
                .copied()
                .flatten()
                .and_then(|source| plan.iter().find(|planned| planned.source == source))
            {
                placements.push((id, folder.target));
            }
            if let Some(source) = export.entry_ids.get(index).copied()
                && let Some(placement) = export.record_placements.get(&source).copied()
            {
                record_placements.push((id, placement));
            }
        }
        // A folder the import creates at the root keeps the file's placement; one it matches
        // keeps the placement the vault has (ADR-0052).
        for planned in &plan {
            let created_at_root = planned
                .create
                .as_ref()
                .is_some_and(|new| new.parent.is_none());
            if created_at_root
                && let Some(placement) = export.record_placements.get(&planned.source).copied()
            {
                record_placements.push((planned.target, placement));
            }
        }
        // A target the person skipped keeps no record: the file's placements into it do not land.
        record_placements.retain(|(_, placement)| match placement {
            Placement::Target(id) => !skipped.contains(id),
            Placement::Local => true,
        });
        let replaced = count_replaced(&ops);
        let added = ops.len() - replaced;
        let outcome = self.session.import_export(
            creates,
            ops,
            placements,
            SyncImport {
                syncs: adopted,
                placements: record_placements,
            },
            &self.registry,
        );
        self.forget_pending_if_applied(outcome.is_ok());
        outcome?;
        Ok(import_result(total, added, replaced))
    }

    /// A file that was applied — saved, or in memory awaiting a save — is never offered again.
    fn forget_pending_if_applied(&mut self, applied: bool) {
        if applied || self.session.is_dirty() {
            self.pending_import = None;
            self.import_sync_files.clear();
        }
    }

    pub fn import_discard(&mut self) {
        self.pending_import = None;
        self.import_sync_files.clear();
    }

    /// Keeps, for an import of an export file, the file the dialog chose for a sync target whose
    /// own place cannot be reached here (ADR-0052). Only the dialog's file is taken, never a path
    /// the page supplied; the target it points at is checked when the import is applied. Returns
    /// where the file is, in words a person can use, for the screen.
    ///
    /// # Errors
    /// [`IpcErrorCode::Locked`], an id that is not a sync target, or a path that cannot be stored.
    pub fn import_sync_file_chosen(
        &mut self,
        sync_id: &str,
        file: impl Into<SyncFile>,
    ) -> Result<String, IpcError> {
        self.require_unlocked()?;
        let id = parse_target(sync_id)?;
        let config = file.into().config()?;
        let shown = self.providers.location(&config)?;
        self.import_sync_files.insert(id, config);
        Ok(shown)
    }

    /// Writes an export file (ADR-0052) and hands its bytes to the command, which lets the
    /// person choose where they go; the page never sees them. The device password is asked
    /// again inside the session, and the export password is checked for strength.
    ///
    /// # Errors
    /// [`IpcErrorCode::Locked`], [`IpcErrorCode::NoVault`], [`IpcErrorCode::WrongPassword`],
    /// [`IpcErrorCode::WeakPassword`] or [`IpcErrorCode::CorruptVault`].
    pub fn export_vault(
        &mut self,
        device_password: &str,
        export_password: &str,
        folders: bool,
        sync: bool,
        kdf: KdfParams,
    ) -> Result<Vec<u8>, IpcError> {
        self.require_unlocked()?;
        Ok(self.session.export(
            device_password,
            export_password,
            ExportOptions { folders, sync },
            kdf,
        )?)
    }

    pub fn record_activity(&mut self) {
        self.session.record_activity();
    }

    pub fn list_entries(&mut self) -> Result<Vec<EntryView>, IpcError> {
        let codes = self.session.codes(&self.registry)?;
        Ok(entry_views(self.session.data()?, codes))
    }

    pub fn add_entry(&mut self, request: NewEntryRequest) -> Result<String, IpcError> {
        let new = NewEntry::try_from(request)?;
        Ok(self.session.add_entry(new, &self.registry)?.to_string())
    }

    pub fn edit_entry(&mut self, id: &str, request: EntryChangesRequest) -> Result<(), IpcError> {
        let id = parse_entry_id(id)?;
        let changes = EntryChanges::try_from(request)?;
        Ok(self.session.edit_entry(id, changes, &self.registry)?)
    }

    /// The website of an account the fetch may ask for (ADR-0057): one that has a website
    /// and no icon yet.
    pub fn website_for_fetch(&mut self, id: &str) -> Result<String, IpcError> {
        self.require_unlocked()?;
        let entry_id = parse_entry_id(id)?;
        let (website, has_icon) = {
            let data = self.session.data()?;
            let entry = data
                .entries
                .iter()
                .find(|entry| entry.id == entry_id)
                .ok_or(IpcError::new(IpcErrorCode::NotFound))?;
            (entry.website.clone(), entry.icon_image.is_some())
        };
        let website = website
            .filter(|website| !website.trim().is_empty())
            .ok_or_else(|| IpcError::invalid_input("the account has no website"))?;
        if has_icon {
            return Err(IpcError::invalid_input("the account already has an icon"));
        }
        Ok(website)
    }

    /// Stores an icon image the fetch pipeline prepared (ADR-0057).
    pub fn store_icon_image(&mut self, id: &str, image: Vec<u8>) -> Result<(), IpcError> {
        let changes = EntryChanges {
            icon_image: Some(Some(image)),
            ..EntryChanges::default()
        };
        Ok(self
            .session
            .edit_entry(parse_entry_id(id)?, changes, &self.registry)?)
    }

    pub fn delete_entry(&mut self, id: &str) -> Result<(), IpcError> {
        Ok(self.session.delete_entry(parse_entry_id(id)?)?)
    }

    pub fn move_folder(&mut self, id: &str, position: usize) -> Result<(), IpcError> {
        Ok(self.session.move_folder(parse_entry_id(id)?, position)?)
    }

    pub fn move_entry(&mut self, id: &str, position: usize) -> Result<(), IpcError> {
        Ok(self.session.move_entry(parse_entry_id(id)?, position)?)
    }

    pub fn advance_counter(&mut self, id: &str) -> Result<(), IpcError> {
        let id = parse_entry_id(id)?;
        self.session.advance_counter(id, &self.registry)?;
        Ok(())
    }

    /// The seed of one entry, only after the device password is entered again.
    pub fn reveal_secret(&mut self, id: &str, password: &str) -> Result<RevealedSecret, IpcError> {
        let id = parse_entry_id(id)?;
        self.session.verify_password(password)?;
        let entry = self
            .session
            .data()?
            .entry(id)
            .ok_or(IpcError::new(IpcErrorCode::NotFound))?;
        Ok(RevealedSecret::of(entry))
    }

    pub fn change_password(
        &mut self,
        current: &str,
        new: &str,
        kdf: KdfParams,
    ) -> Result<PasswordChangeView, IpcError> {
        if new.is_empty() {
            return Err(IpcError::invalid_input("the new password is empty"));
        }
        let old_copies_left = self.session.change_password(current, new, kdf)?;
        Ok(PasswordChangeView {
            old_copies_left,
            biometric_turned_off: self.drop_biometric_wrap(),
        })
    }
}

fn saturating_position(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn decision_to_view(decision: Decision) -> ImportDecision {
    match decision {
        Decision::Skip => ImportDecision::Skip,
        Decision::Add => ImportDecision::Add,
        Decision::Replace => ImportDecision::Replace,
    }
}

fn decision_from_view(decision: ImportDecision) -> Decision {
    match decision {
        ImportDecision::Skip => Decision::Skip,
        ImportDecision::Add => Decision::Add,
        ImportDecision::Replace => Decision::Replace,
    }
}

/// One decision per item; items without a choice are skipped. Unknown or repeated item ids are
/// refused rather than guessed at.
fn decisions_by_item(choices: &[ImportChoice], count: usize) -> Result<Vec<Decision>, IpcError> {
    let mut decisions = vec![Decision::Skip; count];
    let mut seen = vec![false; count];
    for choice in choices {
        let index = usize::try_from(choice.item_id)
            .ok()
            .filter(|index| *index < count)
            .ok_or_else(|| {
                IpcError::invalid_input("the choice names an item that is not in the file")
            })?;
        if std::mem::replace(&mut seen[index], true) {
            return Err(IpcError::invalid_input("an item has more than one choice"));
        }
        decisions[index] = decision_from_view(choice.decision);
    }
    Ok(decisions)
}

/// A copy whose secret is wiped when it drops, so a refused import does not lose the file.
fn copy_definition(definition: &NewEntry) -> NewEntry {
    NewEntry {
        otp_type: definition.otp_type.clone(),
        issuer: definition.issuer.clone(),
        account: definition.account.clone(),
        secret: mfa_core::secret::Secret::new(definition.secret.as_bytes().to_vec()),
        params: definition.params.clone(),
        icon: definition.icon.clone(),
        website: definition.website.clone(),
        icon_image: definition.icon_image.clone(),
        tags: definition.tags.clone(),
        notes: definition.notes.clone(),
    }
}

/// One account of an export file as the definition the import pipeline works with. The file's
/// own id, folder and extra do not carry over: the account gets a fresh id when it is applied,
/// and its folder is placed from the folder plan.
fn entry_definition(entry: &Entry) -> NewEntry {
    NewEntry {
        otp_type: entry.otp_type.clone(),
        issuer: entry.issuer.clone(),
        account: entry.account.clone(),
        secret: mfa_core::secret::Secret::new(entry.secret.as_bytes().to_vec()),
        params: entry.params.clone(),
        icon: entry.icon.clone(),
        website: entry.website.clone(),
        icon_image: entry.icon_image.clone(),
        tags: entry.tags.clone(),
        notes: entry.notes.clone(),
    }
}

fn export_read_error(error: VaultError) -> IpcError {
    match error {
        VaultError::UnwrapFailed => IpcError::new(IpcErrorCode::WrongPassword),
        VaultError::NotAnExport => {
            IpcError::invalid_input("this file is not an export of this app")
        }
        _ => IpcError::new(IpcErrorCode::CorruptVault),
    }
}

fn count_replaced(ops: &[ImportOp]) -> usize {
    ops.iter()
        .filter(|op| matches!(op, ImportOp::Replace { .. }))
        .count()
}

fn import_result(total: usize, added: usize, replaced: usize) -> ImportResult {
    ImportResult {
        added: saturating_position(added),
        replaced: saturating_position(replaced),
        skipped: saturating_position(total - added - replaced),
    }
}

fn drafts_from_link(text: &str, registry: &OtpRegistry) -> Result<Vec<NewEntry>, IpcError> {
    if !is_migration_link(text) {
        return Ok(vec![parse_otpauth(text, registry)?]);
    }
    let batch = parse_migration_link(text, registry)
        .map_err(|error| IpcError::invalid_input(error.to_string()))?;
    if batch.entries.is_empty() {
        let reason = batch
            .skipped
            .into_iter()
            .next()
            .unwrap_or_else(|| "the link holds no accounts".to_owned());
        return Err(IpcError::invalid_input(reason));
    }
    Ok(batch.entries)
}

/// The bytes an importer reads: the file itself, or the one file inside a ZIP archive (opened
/// with `password`, which is used here and nowhere else). Archives are recognised by content.
fn file_content(file: &[u8], password: &str) -> Result<Zeroizing<Vec<u8>>, IpcError> {
    if is_zip(file) {
        Ok(read_single_file(file, password.as_bytes())?)
    } else {
        Ok(Zeroizing::new(file.to_vec()))
    }
}

/// Base64 text is about a third longer than the bytes it carries; anything that could not
/// hold an image within the decoder's file-size limit is refused before decoding.
fn decode_base64_image(text: &str) -> Result<Vec<u8>, IpcError> {
    decode_base64_within(
        text,
        MAX_FILE_BYTES,
        (
            "the file is larger than 10 MiB",
            "the image could not be read",
        ),
    )
}

/// An import file (a text export or a ZIP archive) sent as base64.
pub(super) fn decode_base64_file(text: &str) -> Result<Vec<u8>, IpcError> {
    decode_base64_within(
        text,
        MAX_IMPORT_BYTES,
        (
            "the file is larger than 5 MiB",
            "the file could not be read",
        ),
    )
}

fn decode_base64_within(
    text: &str,
    max_bytes: usize,
    (too_large, unreadable): (&'static str, &'static str),
) -> Result<Vec<u8>, IpcError> {
    if text.len() > max_bytes / 3 * 4 + 8 {
        return Err(IpcError::invalid_input(too_large));
    }
    STANDARD
        .decode(text.trim())
        .map_err(|_| IpcError::invalid_input(unreadable))
}

#[cfg(test)]
pub(super) mod test_support {
    use std::cell::Cell;
    use std::collections::hash_map::RandomState;
    use std::hash::BuildHasher;
    use std::rc::Rc;
    use std::sync::OnceLock;
    use std::time::Instant;

    use mfa_core::vault::MemoryStorage;

    use super::*;

    /// A strong password made while the test runs, new at every call.
    pub fn fresh_password() -> String {
        let random = || RandomState::new().hash_one(Instant::now());
        format!("{:016x}-{:016x}", random(), random())
    }

    /// What a test changes the password to, the same for the whole run.
    pub fn new_password() -> &'static str {
        static NEW: OnceLock<String> = OnceLock::new();
        NEW.get_or_init(fresh_password)
    }

    /// The password of the test vaults, the same for the whole run.
    pub fn password() -> &'static str {
        static PASSWORD: OnceLock<String> = OnceLock::new();
        PASSWORD.get_or_init(fresh_password)
    }

    #[derive(Clone)]
    pub struct TestClock(pub Rc<Cell<u64>>);

    impl TestClock {
        pub fn advance_secs(&self, seconds: u64) {
            self.0.set(self.0.get() + seconds * 1000);
        }
    }

    impl Clock for TestClock {
        fn unix_ms(&self) -> i64 {
            i64::try_from(1_700_000_000_000 + self.0.get()).unwrap()
        }

        fn monotonic_ms(&self) -> u64 {
            self.0.get()
        }
    }

    /// Deterministic pseudo-random bytes that do not repeat within a test (a plain counter
    /// wraps after 256 bytes, which made generated entry ids collide).
    pub struct CountingRng(pub u64);

    impl Rng for CountingRng {
        fn fill_bytes(&mut self, destination: &mut [u8]) {
            for byte in destination {
                self.0 = self
                    .0
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                *byte = self.0.to_be_bytes()[0];
            }
        }
    }

    pub type TestService = VaultService<MemoryStorage, TestClock, CountingRng>;

    pub fn service() -> (TestService, MemoryStorage, TestClock) {
        let (storage, clock) = (MemoryStorage::new(), TestClock(Rc::new(Cell::new(0))));
        let service = VaultService::new(storage.clone(), clock.clone(), CountingRng(1));
        (service, storage, clock)
    }

    pub fn unlocked() -> (TestService, MemoryStorage, TestClock) {
        let (mut service, storage, clock) = service();
        service
            .create_vault(password(), KdfParams::MINIMUM)
            .unwrap();
        (service, storage, clock)
    }

    /// [`unlocked`] with a chosen rng seed, so two services in one test do not generate
    /// the same ids and keys.
    pub fn unlocked_seeded(seed: u64) -> (TestService, MemoryStorage, TestClock) {
        let (storage, clock) = (MemoryStorage::new(), TestClock(Rc::new(Cell::new(0))));
        let mut service = VaultService::new(storage.clone(), clock.clone(), CountingRng(seed));
        service
            .create_vault(password(), KdfParams::MINIMUM)
            .unwrap();
        (service, storage, clock)
    }

    pub fn totp_request(account: &str) -> NewEntryRequest {
        NewEntryRequest {
            otp_type: "totp".into(),
            issuer: "Example".into(),
            account: account.into(),
            secret_base32: "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ".into(),
            params: [("digits".to_owned(), "8".to_owned())].into(),
            icon: None,
            website: None,
            icon_image_base64: None,
            tags: vec![],
            notes: String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use mfa_core::vault::MemoryStorage;

    use super::test_support::*;
    use super::*;

    impl<S: Storage, C: Clock + Clone, R: Rng> VaultService<S, C, R> {
        fn preview_text(&mut self, format: &str, text: &str) -> Result<ImportPreview, IpcError> {
            self.import_preview(format, text.as_bytes(), "")
        }
    }
    use crate::ipc::dto::CodeState;
    use crate::ipc::folder_service::NewFolderRequest;

    fn no_changes() -> EntryChangesRequest {
        EntryChangesRequest {
            issuer: None,
            account: None,
            secret_base32: None,
            params: None,
            icon: None,
            clear_icon: false,
            website: None,
            clear_website: false,
            icon_image_base64: None,
            clear_icon_image: false,
            tags: None,
            notes: None,
        }
    }

    #[test]
    fn status_follows_the_vault_lifecycle() {
        let (mut service, _, _) = service();
        assert_eq!(
            service.status().unwrap(),
            VaultStatus {
                exists: false,
                unlocked: false
            }
        );
        service
            .create_vault(password(), KdfParams::MINIMUM)
            .unwrap();
        assert_eq!(
            service.status().unwrap(),
            VaultStatus {
                exists: true,
                unlocked: true
            }
        );
        service.lock();
        assert_eq!(
            service.status().unwrap(),
            VaultStatus {
                exists: true,
                unlocked: false
            }
        );
    }

    #[test]
    fn otp_types_are_available_even_while_locked() {
        let (service, _, _) = service();
        assert_eq!(service.otp_types().len(), 3);
    }

    #[test]
    fn an_empty_password_cannot_create_a_vault() {
        let (mut service, storage, _) = service();
        assert_eq!(
            service
                .create_vault("", KdfParams::MINIMUM)
                .unwrap_err()
                .code,
            IpcErrorCode::InvalidInput
        );
        assert_eq!(storage.bytes(), None);
    }

    #[test]
    fn a_wrong_password_is_reported_as_such() {
        let (mut service, _, _) = unlocked();
        service.lock();
        assert_eq!(
            service.unlock("wrong").unwrap_err().code,
            IpcErrorCode::WrongPassword
        );
        service.unlock(password()).unwrap();
    }

    #[test]
    fn added_entries_are_listed_with_codes_in_order() {
        let (mut service, _, _) = unlocked();
        let first = service.add_entry(totp_request("a")).unwrap();
        service.add_entry(totp_request("b")).unwrap();
        let views = service.list_entries().unwrap();
        assert_eq!(views.len(), 2);
        assert_eq!(
            (views[0].id.as_str(), views[0].account.as_str()),
            (first.as_str(), "a")
        );
        assert!(matches!(&views[1].code, CodeState::Ready { text, .. } if text.len() == 8));
    }

    #[test]
    fn listing_codes_follows_the_clock() {
        let (mut service, _, clock) = unlocked();
        service.add_entry(totp_request("a")).unwrap();
        let text = |service: &mut TestService| match &service.list_entries().unwrap()[0].code {
            CodeState::Ready { text, .. } => text.clone(),
            other => panic!("unexpected {other:?}"),
        };
        let first = text(&mut service);
        clock.advance_secs(30);
        assert_ne!(first, text(&mut service));
    }

    #[test]
    fn edit_move_and_delete_work_through_string_ids() {
        let (mut service, _, _) = unlocked();
        let first = service.add_entry(totp_request("a")).unwrap();
        let second = service.add_entry(totp_request("b")).unwrap();
        service.move_entry(&second, 0).unwrap();
        service
            .edit_entry(
                &first,
                EntryChangesRequest {
                    account: Some("renamed".into()),
                    ..no_changes()
                },
            )
            .unwrap();
        service.delete_entry(&second).unwrap();
        let views = service.list_entries().unwrap();
        assert_eq!(views.len(), 1);
        assert_eq!(views[0].account, "renamed");
    }

    #[test]
    fn bad_ids_secrets_and_unknown_entries_are_input_errors() {
        let (mut service, _, _) = unlocked();
        assert_eq!(
            service.delete_entry("not-an-id").unwrap_err().code,
            IpcErrorCode::InvalidInput
        );
        let missing = "00000000-0000-0000-0000-000000000000";
        assert_eq!(
            service.delete_entry(missing).unwrap_err().code,
            IpcErrorCode::NotFound
        );
        let bad = NewEntryRequest {
            secret_base32: "!!".into(),
            ..totp_request("a")
        };
        assert_eq!(
            service.add_entry(bad).unwrap_err().code,
            IpcErrorCode::InvalidInput
        );
        let unknown = NewEntryRequest {
            otp_type: "vendor-x".into(),
            ..totp_request("a")
        };
        assert_eq!(
            service.add_entry(unknown).unwrap_err().code,
            IpcErrorCode::Unsupported
        );
    }

    #[test]
    fn everything_but_status_needs_an_unlocked_vault() {
        let (mut service, _, _) = unlocked();
        let id = service.add_entry(totp_request("a")).unwrap();
        service.lock();
        let locked = IpcErrorCode::Locked;
        assert_eq!(service.list_entries().unwrap_err().code, locked);
        assert_eq!(
            service.add_entry(totp_request("b")).unwrap_err().code,
            locked
        );
        assert_eq!(
            service.edit_entry(&id, no_changes()).unwrap_err().code,
            locked
        );
        assert_eq!(service.delete_entry(&id).unwrap_err().code, locked);
        assert_eq!(service.move_entry(&id, 0).unwrap_err().code, locked);
        assert_eq!(service.advance_counter(&id).unwrap_err().code, locked);
        assert_eq!(
            service.reveal_secret(&id, password()).err().unwrap().code,
            locked
        );
    }

    #[test]
    fn revealing_a_seed_needs_the_password_again() {
        let (mut service, _, _) = unlocked();
        let id = service.add_entry(totp_request("a")).unwrap();
        assert_eq!(
            service.reveal_secret(&id, "wrong").err().unwrap().code,
            IpcErrorCode::WrongPassword
        );
        let revealed = service.reveal_secret(&id, password()).unwrap();
        assert_eq!(revealed.secret_base32, "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
    }

    #[test]
    fn revealing_an_unknown_entry_is_not_found_after_the_password_check() {
        let (mut service, _, _) = unlocked();
        let missing = "00000000-0000-0000-0000-000000000000";
        assert_eq!(
            service
                .reveal_secret(missing, password())
                .err()
                .unwrap()
                .code,
            IpcErrorCode::NotFound
        );
    }

    #[test]
    fn hotp_entries_advance_on_request() {
        let (mut service, _, _) = unlocked();
        let request = NewEntryRequest {
            otp_type: "hotp".into(),
            ..totp_request("a")
        };
        let id = service.add_entry(request).unwrap();
        let before = service.list_entries().unwrap();
        service.advance_counter(&id).unwrap();
        let after = service.list_entries().unwrap();
        let text = |views: &[EntryView]| match &views[0].code {
            CodeState::Ready {
                text,
                period_seconds,
                ..
            } => {
                assert_eq!(*period_seconds, None);
                text.clone()
            }
            other => panic!("unexpected {other:?}"),
        };
        assert_ne!(text(&before), text(&after));
    }

    #[test]
    fn the_fetch_offers_a_website_only_while_the_account_has_no_icon() {
        let (mut service, _, _) = unlocked();
        let bare = service.add_entry(totp_request("a")).unwrap();
        let with_site = {
            let mut request = totp_request("b");
            request.website = Some("https://example.com".into());
            service.add_entry(request).unwrap()
        };
        assert_eq!(
            service.website_for_fetch(&bare).unwrap_err().code,
            IpcErrorCode::InvalidInput
        );
        assert_eq!(
            service.website_for_fetch(&with_site).unwrap(),
            "https://example.com"
        );
        assert_eq!(
            service
                .website_for_fetch("00000000-0000-0000-0000-000000000000")
                .unwrap_err()
                .code,
            IpcErrorCode::NotFound
        );

        service.store_icon_image(&with_site, vec![9, 8, 7]).unwrap();
        assert_eq!(
            service.website_for_fetch(&with_site).unwrap_err().code,
            IpcErrorCode::InvalidInput
        );
        let views = service.list_entries().unwrap();
        let stored = views.iter().find(|view| view.id == with_site).unwrap();
        assert!(stored.icon_image.is_some());
    }

    #[test]
    fn the_idle_lock_time_can_be_changed_or_switched_off() {
        let (mut service, _, clock) = unlocked();
        service.set_idle_lock(Some(60)).unwrap();
        clock.advance_secs(59);
        assert!(service.status().unwrap().unlocked);
        clock.advance_secs(2);
        assert!(!service.status().unwrap().unlocked);

        let (mut service, _, clock) = unlocked();
        service.set_idle_lock(None).unwrap();
        clock.advance_secs(1_000_000);
        assert!(service.status().unwrap().unlocked);
    }

    #[test]
    fn a_zero_idle_time_is_refused_and_changes_nothing() {
        let (mut service, _, clock) = unlocked();
        assert_eq!(
            service.set_idle_lock(Some(0)).unwrap_err().code,
            IpcErrorCode::InvalidInput
        );
        clock.advance_secs(200);
        assert!(
            service.status().unwrap().unlocked,
            "the default five minutes still applies"
        );
    }

    #[test]
    fn changing_the_idle_time_keeps_locking_on_background() {
        let (mut service, _, _) = unlocked();
        service.set_idle_lock(None).unwrap();
        service.notify(SystemEvent::Backgrounded);
        assert!(!service.status().unwrap().unlocked);
    }

    #[test]
    fn idle_locking_and_activity_come_from_the_session() {
        let (mut service, _, clock) = unlocked();
        clock.advance_secs(200);
        service.record_activity();
        clock.advance_secs(200);
        assert!(service.status().unwrap().unlocked);
        clock.advance_secs(100);
        service.tick();
        assert!(!service.status().unwrap().unlocked);
    }

    #[test]
    fn backgrounding_locks_by_default() {
        let (mut service, _, _) = unlocked();
        service.notify(SystemEvent::Backgrounded);
        assert!(!service.status().unwrap().unlocked);
    }

    #[test]
    fn the_trip_to_the_file_picker_does_not_lock() {
        let (mut service, _, clock) = unlocked();
        service.expect_system_screen();
        service.notify(SystemEvent::Backgrounded);
        clock.advance_secs(60);
        service.tick();
        service.return_to_foreground();
        assert!(service.status().unwrap().unlocked);
    }

    #[test]
    fn a_screen_that_opens_another_straight_after_does_not_lock() {
        let (mut service, _, clock) = unlocked();
        service.expect_system_screen();
        service.notify(SystemEvent::Backgrounded);
        service.return_to_foreground();
        clock.advance_secs(2);
        service.notify(SystemEvent::Backgrounded);
        service.return_to_foreground();
        assert!(service.status().unwrap().unlocked);
    }

    #[test]
    fn only_one_follow_up_trip_is_excused() {
        let (mut service, _, _) = unlocked();
        service.expect_system_screen();
        service.notify(SystemEvent::Backgrounded);
        service.return_to_foreground();
        service.notify(SystemEvent::Backgrounded);
        service.return_to_foreground();
        service.notify(SystemEvent::Backgrounded);
        assert!(!service.status().unwrap().unlocked);
    }

    #[test]
    fn a_departure_long_after_the_trip_locks() {
        let (mut service, _, clock) = unlocked();
        service.expect_system_screen();
        service.notify(SystemEvent::Backgrounded);
        service.return_to_foreground();
        clock.advance_secs(6);
        service.notify(SystemEvent::Backgrounded);
        assert!(!service.status().unwrap().unlocked);
    }

    #[test]
    fn a_second_departure_during_the_trip_locks() {
        let (mut service, _, _) = unlocked();
        service.expect_system_screen();
        service.notify(SystemEvent::Backgrounded);
        service.notify(SystemEvent::Backgrounded);
        assert!(!service.status().unwrap().unlocked);
    }

    #[test]
    fn staying_away_too_long_locks_without_the_app_coming_back() {
        let (mut service, _, clock) = unlocked();
        service.expect_system_screen();
        service.notify(SystemEvent::Backgrounded);
        clock.advance_secs(121);
        service.tick();
        assert!(!service.status().unwrap().unlocked);
    }

    #[test]
    fn coming_back_too_late_locks() {
        let (mut service, _, clock) = unlocked();
        service.expect_system_screen();
        service.notify(SystemEvent::Backgrounded);
        clock.advance_secs(121);
        service.return_to_foreground();
        assert!(!service.status().unwrap().unlocked);
    }

    #[test]
    fn an_old_excuse_covers_nothing() {
        let (mut service, _, clock) = unlocked();
        service.expect_system_screen();
        clock.advance_secs(121);
        service.notify(SystemEvent::Backgrounded);
        assert!(!service.status().unwrap().unlocked);
    }

    #[test]
    fn the_excuse_does_not_cover_suspending() {
        let (mut service, _, _) = unlocked();
        service.expect_system_screen();
        service.notify(SystemEvent::Suspended);
        assert!(!service.status().unwrap().unlocked);
    }

    #[test]
    fn a_storage_failure_surfaces_as_a_storage_error() {
        let (mut service, storage, _) = unlocked();
        storage.set_failing(true);
        assert_eq!(
            service.add_entry(totp_request("a")).unwrap_err().code,
            IpcErrorCode::StorageFailed
        );
    }

    #[test]
    fn changing_the_password_needs_the_current_one() {
        let (mut service, _, _) = unlocked();
        assert_eq!(
            service
                .change_password("wrong", new_password(), KdfParams::MINIMUM)
                .unwrap_err()
                .code,
            IpcErrorCode::WrongPassword
        );
        assert_eq!(
            service
                .change_password(password(), <&str>::default(), KdfParams::MINIMUM)
                .unwrap_err()
                .code,
            IpcErrorCode::InvalidInput
        );
        service
            .change_password(password(), new_password(), KdfParams::MINIMUM)
            .unwrap();
        service.lock();
        service.unlock(new_password()).unwrap();
    }

    const LINK_SECRET: &str = "JBSWY3DPEHPK3PXP";

    fn link(account: &str) -> String {
        format!("otpauth://totp/Example:{account}?secret={LINK_SECRET}&issuer=Example&digits=8")
    }

    fn edits(account: &str) -> DraftEditsRequest {
        DraftEditsRequest {
            issuer: "Example".into(),
            account: account.into(),
            params: [("digits".to_owned(), "8".to_owned())].into(),
            tags: vec![],
            notes: String::new(),
        }
    }

    /// A PNG of a QR code per text, side by side, as base64.
    fn qr_png_base64(texts: &[&str]) -> String {
        let scale = 6;
        let codes: Vec<_> = texts
            .iter()
            .map(|text| qrcode::QrCode::new(text.as_bytes()).unwrap())
            .collect();
        let modules = codes.iter().map(qrcode::QrCode::width).max().unwrap();
        let cell = modules + 8;
        let (width, height) = (cell * scale * codes.len(), cell * scale);
        let mut pixels = vec![255_u8; width * height];
        for (index, code) in codes.iter().enumerate() {
            let colours = code.to_colors();
            for y in 0..height {
                for x in 0..cell * scale {
                    let (mx, my) = (x / scale, y / scale);
                    let inside =
                        (4..code.width() + 4).contains(&mx) && (4..code.width() + 4).contains(&my);
                    if inside && colours[(my - 4) * code.width() + (mx - 4)] == qrcode::Color::Dark
                    {
                        pixels[y * width + index * cell * scale + x] = 0;
                    }
                }
            }
        }
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(
            &mut out,
            u32::try_from(width).unwrap(),
            u32::try_from(height).unwrap(),
        );
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&pixels)
            .unwrap();
        STANDARD.encode(out)
    }

    #[test]
    fn a_pasted_link_becomes_a_draft_without_its_secret() {
        let (mut service, _, _) = unlocked();
        let drafts = service.draft_from_link(&link("alice")).unwrap();
        assert_eq!(drafts.len(), 1);
        assert_eq!(
            (
                drafts[0].draft_id,
                drafts[0].otp_type.as_str(),
                drafts[0].account.as_str()
            ),
            (0, "totp", "alice")
        );
        assert_eq!(
            drafts[0].params.get("digits").map(String::as_str),
            Some("8")
        );
        let json = serde_json::to_string(&drafts).unwrap();
        let hex: String = b"Hello!\xde\xad\xbe\xef"
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert!(!json.contains(LINK_SECRET) && !json.contains(&hex));
    }

    #[test]
    fn adding_a_draft_stores_the_secret_from_the_link_and_the_users_edits() {
        let (mut service, _, _) = unlocked();
        service.draft_from_link(&link("alice")).unwrap();
        let id = service
            .add_draft(
                0,
                DraftEditsRequest {
                    tags: vec!["work".into()],
                    ..edits("alice renamed")
                },
            )
            .unwrap();
        let views = service.list_entries().unwrap();
        assert_eq!(views.len(), 1);
        assert_eq!(
            (views[0].id.as_str(), views[0].account.as_str()),
            (id.as_str(), "alice renamed")
        );
        assert_eq!(views[0].tags, ["work"]);
        assert_eq!(
            service
                .reveal_secret(&id, password())
                .ok()
                .unwrap()
                .secret_base32,
            LINK_SECRET
        );
    }

    #[test]
    fn a_rejected_edit_keeps_the_draft_for_another_try() {
        let (mut service, _, _) = unlocked();
        service.draft_from_link(&link("alice")).unwrap();
        let bad = DraftEditsRequest {
            params: [("digits".to_owned(), "99".to_owned())].into(),
            ..edits("alice")
        };
        assert_eq!(
            service.add_draft(0, bad).unwrap_err().code,
            IpcErrorCode::InvalidInput
        );
        assert!(service.add_draft(0, edits("alice")).is_ok());
    }

    #[test]
    fn a_draft_can_be_added_only_once_and_unknown_drafts_are_not_found() {
        let (mut service, _, _) = unlocked();
        service.draft_from_link(&link("alice")).unwrap();
        assert_eq!(
            service.add_draft(5, edits("x")).unwrap_err().code,
            IpcErrorCode::NotFound
        );
        service.add_draft(0, edits("alice")).unwrap();
        assert_eq!(
            service.add_draft(0, edits("alice")).unwrap_err().code,
            IpcErrorCode::NotFound
        );
    }

    #[test]
    fn a_new_draft_replaces_the_old_one_and_discarding_drops_it() {
        let (mut service, _, _) = unlocked();
        service.draft_from_link(&link("first")).unwrap();
        let second = service.draft_from_link(&link("second")).unwrap();
        assert_eq!(second[0].account, "second");
        service.discard_drafts();
        assert_eq!(
            service.add_draft(0, edits("x")).unwrap_err().code,
            IpcErrorCode::NotFound
        );
    }

    #[test]
    fn drafts_do_not_survive_locking_or_the_idle_lock() {
        let (mut service, _, clock) = unlocked();
        service.draft_from_link(&link("alice")).unwrap();
        service.lock();
        service.unlock(password()).unwrap();
        assert_eq!(
            service.add_draft(0, edits("x")).unwrap_err().code,
            IpcErrorCode::NotFound
        );

        service.draft_from_link(&link("alice")).unwrap();
        clock.advance_secs(301);
        service.tick();
        service.unlock(password()).unwrap();
        assert_eq!(
            service.add_draft(0, edits("x")).unwrap_err().code,
            IpcErrorCode::NotFound
        );
    }

    #[test]
    fn draft_operations_need_an_unlocked_vault() {
        let (mut service, _, _) = unlocked();
        service.lock();
        let locked = IpcErrorCode::Locked;
        assert_eq!(
            service.draft_from_link(&link("a")).unwrap_err().code,
            locked
        );
        assert_eq!(service.draft_from_image("AAAA").unwrap_err().code, locked);
        assert_eq!(service.add_draft(0, edits("a")).unwrap_err().code, locked);
    }

    #[test]
    fn a_bad_link_is_explained_without_repeating_its_secret() {
        let (mut service, _, _) = unlocked();
        let error = service
            .draft_from_link("otpauth://totp/me?secret=ZZtopSECRETvalue123")
            .unwrap_err();
        assert_eq!(error.code, IpcErrorCode::InvalidInput);
        assert!(!error.message.unwrap().contains("ZZtopSECRETvalue123"));
        assert_eq!(
            service
                .draft_from_link("hello")
                .unwrap_err()
                .message
                .as_deref(),
            Some("this is not an otpauth:// link")
        );
    }

    #[test]
    fn a_sync_secret_is_read_from_its_qr_code_and_nothing_else_is() {
        let (mut service, _, _) = unlocked();
        let secret = SyncSecret::from_bytes([7; 16]);
        let image = qr_png_base64(&[&link("alice"), &secret.to_qr_payload()]);
        assert_eq!(
            service.sync_secret_from_image(&image).unwrap(),
            *secret.to_text()
        );
        let other = qr_png_base64(&[&link("alice")]);
        let refused = service.sync_secret_from_image(&other).unwrap_err();
        assert_eq!(refused.code, IpcErrorCode::InvalidInput);
    }

    #[test]
    fn a_qr_image_becomes_drafts() {
        let (mut service, _, _) = unlocked();
        let drafts = service
            .draft_from_image(&qr_png_base64(&[&link("alice")]))
            .unwrap();
        assert_eq!(drafts.len(), 1);
        assert_eq!(drafts[0].account, "alice");
        let id = service.add_draft(0, edits("alice")).unwrap();
        assert_eq!(
            service
                .reveal_secret(&id, password())
                .ok()
                .unwrap()
                .secret_base32,
            LINK_SECRET
        );
    }

    #[test]
    fn several_codes_in_one_image_give_several_drafts_and_other_codes_are_ignored() {
        let (mut service, _, _) = unlocked();
        let image = qr_png_base64(&[
            &link("alice"),
            "https://example.com/not-a-link",
            &link("bob"),
        ]);
        let drafts = service.draft_from_image(&image).unwrap();
        let mut accounts: Vec<_> = drafts.iter().map(|d| d.account.as_str()).collect();
        accounts.sort_unstable();
        assert_eq!(accounts, ["alice", "bob"]);
        assert_eq!(
            drafts.iter().map(|d| d.draft_id).collect::<Vec<_>>(),
            [0, 1]
        );
    }

    #[test]
    fn an_image_whose_only_code_is_not_a_link_is_refused_with_the_links_own_complaint() {
        let (mut service, _, _) = unlocked();
        let error = service
            .draft_from_image(&qr_png_base64(&["https://example.com"]))
            .unwrap_err();
        assert_eq!(
            error.message.as_deref(),
            Some("this is not an otpauth:// link")
        );
    }

    #[test]
    fn unreadable_images_are_refused_with_readable_messages() {
        let (mut service, _, _) = unlocked();
        let message = |service: &mut TestService, text: &str| {
            service.draft_from_image(text).unwrap_err().message.unwrap()
        };
        assert_eq!(
            message(&mut service, "not base64 !!"),
            "the image could not be read"
        );
        assert_eq!(
            message(&mut service, &STANDARD.encode(b"plain text")),
            "the file is not a PNG or JPEG image"
        );
        assert_eq!(
            message(&mut service, &"A".repeat(20_000_000)),
            "the file is larger than 10 MiB"
        );
    }

    #[test]
    fn a_failed_image_keeps_the_earlier_drafts() {
        let (mut service, _, _) = unlocked();
        service.draft_from_link(&link("alice")).unwrap();
        assert!(service.draft_from_image("garbage!!").is_err());
        assert!(service.add_draft(0, edits("alice")).is_ok());
    }

    const FORMAT: &str = "otpauth-list";
    const SECRET_X: &str = "JBSWY3DPEHPK3PXP";
    const SECRET_Y: &str = "MZXW6YTBOI======";

    fn export(lines: &[(&str, &str)]) -> String {
        lines
            .iter()
            .map(|(name, secret)| {
                format!("otpauth://totp/{name}?secret={secret}&digits=6&icon=WinAuth\r\n")
            })
            .collect()
    }

    fn choice(item_id: u32, decision: ImportDecision) -> ImportChoice {
        ImportChoice { item_id, decision }
    }

    fn accept_defaults(preview: &ImportPreview) -> Vec<ImportChoice> {
        preview
            .items
            .iter()
            .map(|i| choice(i.item_id, i.default_decision))
            .collect()
    }

    fn accounts(service: &mut TestService) -> Vec<String> {
        service
            .list_entries()
            .unwrap()
            .into_iter()
            .map(|e| e.account)
            .collect()
    }

    #[test]
    fn the_formats_are_listed_without_needing_the_vault() {
        let (service, _, _) = service();
        let formats = service.import_formats();
        let ids: Vec<_> = formats.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, [FORMAT, "google-migration", "freeotp"]);
    }

    #[test]
    fn a_preview_lists_the_accounts_and_the_unreadable_lines_and_changes_nothing() {
        let (mut service, storage, _) = unlocked();
        let before = storage.bytes();
        let file = format!(
            "{}garbage line\r\n",
            export(&[("one", SECRET_X), ("Acme:two", SECRET_Y)])
        );
        let preview = service.preview_text(FORMAT, &file).unwrap();
        assert_eq!(preview.items.len(), 2);
        assert_eq!(
            (
                preview.items[0].item_id,
                preview.items[0].position,
                preview.items[0].account.as_str()
            ),
            (0, 1, "one")
        );
        assert_eq!(
            (
                preview.items[1].issuer.as_str(),
                preview.items[1].account.as_str()
            ),
            ("Acme", "two")
        );
        assert!(preview.items.iter().all(|i| i.status == ImportStatus::New
            && i.default_decision == ImportDecision::Add
            && !i.can_replace));
        assert_eq!(preview.skipped.len(), 1);
        assert_eq!(
            (
                preview.skipped[0].position,
                preview.skipped[0].reason.as_str()
            ),
            (3, "this is not an otpauth:// link")
        );
        assert_eq!(storage.bytes(), before);
        assert_eq!(accounts(&mut service).len(), 0);
    }

    #[test]
    fn a_preview_never_contains_a_secret() {
        let (mut service, _, _) = unlocked();
        let preview = service
            .preview_text(FORMAT, &export(&[("one", SECRET_X)]))
            .unwrap();
        let json = serde_json::to_string(&preview).unwrap();
        assert!(!json.contains(SECRET_X) && !json.contains("JBSWY3DP"));
    }

    #[test]
    fn applying_the_defaults_adds_everything_in_file_order() {
        let (mut service, _, _) = unlocked();
        let preview = service
            .preview_text(
                FORMAT,
                &export(&[("a", SECRET_X), ("b", SECRET_Y), ("c", SECRET_X)]),
            )
            .unwrap();
        let result = service
            .import_apply(accept_defaults(&preview), Vec::new())
            .unwrap();
        assert_eq!(
            result,
            ImportResult {
                added: 3,
                replaced: 0,
                skipped: 0
            }
        );
        assert_eq!(accounts(&mut service), ["a", "b", "c"]);
    }

    #[test]
    fn duplicates_are_recognised_against_the_vault_and_inside_the_file() {
        let (mut service, _, _) = unlocked();
        service.add_entry(totp_request("a")).unwrap();
        let file = export(&[
            ("Example:a", "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"),
            ("x", SECRET_X),
            ("x", SECRET_X),
        ]);
        let preview = service.preview_text(FORMAT, &file).unwrap();
        let statuses: Vec<_> = preview.items.iter().map(|i| i.status).collect();
        assert_eq!(
            statuses,
            [
                ImportStatus::DuplicateInVault,
                ImportStatus::New,
                ImportStatus::DuplicateInFile
            ]
        );
        assert_eq!(preview.items[0].matches.as_deref(), Some("Example · a"));
        assert_eq!(preview.items[2].matches.as_deref(), Some("line 2"));
        assert!(preview.items[0].can_replace && !preview.items[2].can_replace);
        let result = service
            .import_apply(accept_defaults(&preview), Vec::new())
            .unwrap();
        assert_eq!(
            result,
            ImportResult {
                added: 1,
                replaced: 0,
                skipped: 2
            }
        );
        assert_eq!(accounts(&mut service), ["a", "x"]);
    }

    #[test]
    fn a_conflict_can_replace_the_existing_entry_or_keep_both() {
        let (mut service, _, _) = unlocked();
        let existing = service.add_entry(totp_request("a")).unwrap();
        let file = export(&[("Example:a", SECRET_X)]);

        let preview = service.preview_text(FORMAT, &file).unwrap();
        assert_eq!(preview.items[0].status, ImportStatus::Conflict);
        assert_eq!(preview.items[0].default_decision, ImportDecision::Add);
        let result = service
            .import_apply(vec![choice(0, ImportDecision::Replace)], Vec::new())
            .unwrap();
        assert_eq!(
            result,
            ImportResult {
                added: 0,
                replaced: 1,
                skipped: 0
            }
        );
        assert_eq!(accounts(&mut service), ["a"]);
        assert_eq!(
            service
                .reveal_secret(&existing, password())
                .ok()
                .unwrap()
                .secret_base32,
            SECRET_X
        );

        let again = service
            .preview_text(FORMAT, &export(&[("Example:a", SECRET_Y)]))
            .unwrap();
        assert_eq!(again.items[0].status, ImportStatus::Conflict);
        service
            .import_apply(vec![choice(0, ImportDecision::Add)], Vec::new())
            .unwrap();
        assert_eq!(accounts(&mut service), ["a", "a"]);
    }

    #[test]
    fn items_without_a_choice_are_skipped_so_a_partial_import_is_possible() {
        let (mut service, _, _) = unlocked();
        service
            .preview_text(
                FORMAT,
                &export(&[("a", SECRET_X), ("b", SECRET_Y), ("c", SECRET_X)]),
            )
            .unwrap();
        let result = service
            .import_apply(
                vec![
                    choice(1, ImportDecision::Add),
                    choice(2, ImportDecision::Skip),
                ],
                Vec::new(),
            )
            .unwrap();
        assert_eq!(
            result,
            ImportResult {
                added: 1,
                replaced: 0,
                skipped: 2
            }
        );
        assert_eq!(accounts(&mut service), ["b"]);
    }

    #[test]
    fn nonsense_choices_are_refused_and_the_file_stays_available() {
        let (mut service, _, _) = unlocked();
        service
            .preview_text(FORMAT, &export(&[("a", SECRET_X)]))
            .unwrap();
        let invalid = IpcErrorCode::InvalidInput;
        assert_eq!(
            service
                .import_apply(vec![choice(5, ImportDecision::Add)], Vec::new())
                .unwrap_err()
                .code,
            invalid
        );
        assert_eq!(
            service
                .import_apply(
                    vec![
                        choice(0, ImportDecision::Add),
                        choice(0, ImportDecision::Skip)
                    ],
                    Vec::new(),
                )
                .unwrap_err()
                .code,
            invalid
        );
        assert_eq!(
            service
                .import_apply(vec![choice(0, ImportDecision::Replace)], Vec::new())
                .unwrap_err()
                .code,
            invalid,
            "nothing to replace"
        );
        assert_eq!(accounts(&mut service).len(), 0);
        assert!(
            service
                .import_apply(vec![choice(0, ImportDecision::Add)], Vec::new())
                .is_ok()
        );
    }

    #[test]
    fn two_items_replacing_one_entry_are_refused_before_anything_changes() {
        let (mut service, _, _) = unlocked();
        service.add_entry(totp_request("a")).unwrap();
        service
            .preview_text(
                FORMAT,
                &export(&[("Example:a", SECRET_X), ("Example:a", SECRET_Y)]),
            )
            .unwrap();
        let error = service
            .import_apply(
                vec![
                    choice(0, ImportDecision::Replace),
                    choice(1, ImportDecision::Replace),
                ],
                Vec::new(),
            )
            .unwrap_err();
        assert_eq!(error.code, IpcErrorCode::InvalidInput);
        assert_eq!(accounts(&mut service), ["a"]);
    }

    #[test]
    fn a_file_can_be_applied_only_once() {
        let (mut service, _, _) = unlocked();
        let preview = service
            .preview_text(FORMAT, &export(&[("a", SECRET_X)]))
            .unwrap();
        service
            .import_apply(accept_defaults(&preview), Vec::new())
            .unwrap();
        assert_eq!(
            service
                .import_apply(accept_defaults(&preview), Vec::new())
                .unwrap_err()
                .code,
            IpcErrorCode::NotFound
        );
        assert_eq!(accounts(&mut service).len(), 1);
    }

    #[test]
    fn a_new_preview_replaces_the_old_one_and_discarding_drops_it() {
        let (mut service, _, _) = unlocked();
        service
            .preview_text(FORMAT, &export(&[("old", SECRET_X)]))
            .unwrap();
        service
            .preview_text(FORMAT, &export(&[("new", SECRET_Y)]))
            .unwrap();
        service
            .import_apply(vec![choice(0, ImportDecision::Add)], Vec::new())
            .unwrap();
        assert_eq!(accounts(&mut service), ["new"]);
        service
            .preview_text(FORMAT, &export(&[("x", SECRET_X)]))
            .unwrap();
        service.import_discard();
        assert_eq!(
            service
                .import_apply(vec![choice(0, ImportDecision::Add)], Vec::new())
                .unwrap_err()
                .code,
            IpcErrorCode::NotFound
        );
    }

    #[test]
    fn the_pending_file_does_not_survive_locking_or_the_idle_lock() {
        let (mut service, _, clock) = unlocked();
        service
            .preview_text(FORMAT, &export(&[("a", SECRET_X)]))
            .unwrap();
        service.lock();
        service.unlock(password()).unwrap();
        assert_eq!(
            service
                .import_apply(vec![choice(0, ImportDecision::Add)], Vec::new())
                .unwrap_err()
                .code,
            IpcErrorCode::NotFound
        );

        service
            .preview_text(FORMAT, &export(&[("a", SECRET_X)]))
            .unwrap();
        clock.advance_secs(301);
        service.tick();
        service.unlock(password()).unwrap();
        assert_eq!(
            service
                .import_apply(vec![choice(0, ImportDecision::Add)], Vec::new())
                .unwrap_err()
                .code,
            IpcErrorCode::NotFound
        );
    }

    #[test]
    fn importing_needs_an_unlocked_vault() {
        let (mut service, _, _) = unlocked();
        service.lock();
        assert_eq!(
            service.preview_text(FORMAT, "x").unwrap_err().code,
            IpcErrorCode::Locked
        );
        assert_eq!(
            service
                .import_apply(Vec::new(), Vec::new())
                .unwrap_err()
                .code,
            IpcErrorCode::Locked
        );
    }

    #[test]
    fn unknown_formats_and_unreadable_files_are_explained() {
        let (mut service, _, _) = unlocked();
        assert_eq!(
            service
                .preview_text("nonsense", "x")
                .unwrap_err()
                .message
                .as_deref(),
            Some("unknown file format")
        );
        assert_eq!(
            service
                .preview_text(FORMAT, "")
                .unwrap_err()
                .message
                .as_deref(),
            Some("no accounts were found in the file")
        );
        let report = service.preview_text(FORMAT, "hello\nworld\n").unwrap();
        assert_eq!((report.items.len(), report.skipped.len()), (0, 2));
    }

    #[test]
    fn a_save_failure_surfaces_and_the_file_is_not_offered_again() {
        let (mut service, storage, _) = unlocked();
        let preview = service
            .preview_text(FORMAT, &export(&[("a", SECRET_X)]))
            .unwrap();
        storage.set_failing(true);
        assert_eq!(
            service
                .import_apply(accept_defaults(&preview), Vec::new())
                .unwrap_err()
                .code,
            IpcErrorCode::StorageFailed
        );
        storage.set_failing(false);
        assert_eq!(
            service
                .import_apply(accept_defaults(&preview), Vec::new())
                .unwrap_err()
                .code,
            IpcErrorCode::NotFound
        );
    }

    #[test]
    fn an_import_of_many_accounts_is_one_saved_step() {
        let (mut service, storage, _) = unlocked();
        let lines: Vec<(String, String)> = (0..58)
            .map(|n| (format!("acct{n}"), SECRET_X.to_owned()))
            .collect();
        let borrowed: Vec<(&str, &str)> = lines
            .iter()
            .map(|(a, b)| (a.as_str(), b.as_str()))
            .collect();
        let preview = service.preview_text(FORMAT, &export(&borrowed)).unwrap();
        let before = storage.bytes();
        service
            .import_apply(accept_defaults(&preview), Vec::new())
            .unwrap();
        assert_ne!(storage.bytes(), before);
        assert_eq!(accounts(&mut service).len(), 58);
    }

    #[test]
    fn an_account_under_another_name_is_flagged_skipped_by_default_and_replaceable() {
        let (mut service, _, _) = unlocked();
        let existing = service.add_entry(totp_request("a")).unwrap();
        let file = export(&[("renamed", "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ")]);
        let preview = service.preview_text(FORMAT, &file).unwrap();
        let item = &preview.items[0];
        assert_eq!(item.status, ImportStatus::AlreadyUnderOtherName);
        assert_eq!(item.matches.as_deref(), Some("Example · a"));
        assert!(item.can_replace);
        assert_eq!(item.default_decision, ImportDecision::Skip);

        service
            .import_apply(vec![choice(0, ImportDecision::Replace)], Vec::new())
            .unwrap();
        let entries = service.list_entries().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(
            (entries[0].id.as_str(), entries[0].account.as_str()),
            (existing.as_str(), "renamed")
        );
    }

    fn protected_archive(content: &str, password: &[u8]) -> Vec<u8> {
        use std::io::Write;
        use zip::CompressionMethod;
        use zip::unstable::write::FileOptionsExt;
        use zip::write::{FileOptions, ZipWriter};

        let options = FileOptions::<'_, '_, ()>::default()
            .compression_method(CompressionMethod::Deflated)
            .with_deprecated_encryption(password)
            .unwrap();
        let mut writer = ZipWriter::new(std::io::Cursor::new(Vec::new()));
        writer.start_file("export.txt", options).unwrap();
        writer.write_all(content.as_bytes()).unwrap();
        writer.finish().unwrap().into_inner()
    }

    #[test]
    fn a_password_protected_archive_previews_like_the_text_file_inside() {
        let (mut service, _, _) = unlocked();
        let zip = protected_archive(&export(&[("one", SECRET_X), ("two", SECRET_Y)]), b"pw-1");
        let from_zip = service.import_preview(FORMAT, &zip, "pw-1").unwrap();
        let from_text = service
            .preview_text(FORMAT, &export(&[("one", SECRET_X), ("two", SECRET_Y)]))
            .unwrap();
        assert_eq!(
            serde_json::to_string(&from_zip).unwrap(),
            serde_json::to_string(&from_text).unwrap()
        );
        service
            .import_apply(accept_defaults(&from_zip), Vec::new())
            .unwrap();
        assert_eq!(accounts(&mut service).len(), 2);
    }

    #[test]
    fn archive_problems_are_reported_without_changing_anything() {
        let (mut service, _, _) = unlocked();
        let zip = protected_archive(&export(&[("one", SECRET_X)]), b"pw-1");
        assert_eq!(
            service.import_preview(FORMAT, &zip, "").unwrap_err().code,
            IpcErrorCode::PasswordRequired
        );
        let wrong = service.import_preview(FORMAT, &zip, "pw-2").unwrap_err();
        assert_eq!(wrong.code, IpcErrorCode::InvalidInput);
        assert_eq!(
            wrong.message.as_deref(),
            Some("wrong password, or the file is damaged")
        );
        assert!(accounts(&mut service).is_empty());
    }

    #[test]
    fn a_wrong_password_keeps_an_earlier_preview_untouched_and_never_echoes_the_password() {
        let (mut service, _, _) = unlocked();
        service
            .preview_text(FORMAT, &export(&[("one", SECRET_X)]))
            .unwrap();
        let zip = protected_archive(&export(&[("two", SECRET_Y)]), b"pw-1");
        let failure = service
            .import_preview(FORMAT, &zip, "hunter2-guess")
            .unwrap_err();
        assert!(!format!("{failure:?}").contains("hunter2-guess"));
        let result = service
            .import_apply(vec![choice(0, ImportDecision::Add)], Vec::new())
            .unwrap();
        assert_eq!(result.added, 1);
        assert_eq!(accounts(&mut service), ["one"]);
    }

    /// A Google Authenticator export link holding one TOTP account per `(name, secret)`.
    fn migration_link(accounts: &[(&str, &[u8])]) -> String {
        let mut message = Vec::new();
        for (name, secret) in accounts {
            let mut account = vec![0x0A, u8::try_from(secret.len()).unwrap()];
            account.extend(*secret);
            account.extend([0x12, u8::try_from(name.len()).unwrap()]);
            account.extend(name.as_bytes());
            account.extend([0x30, 0x02]);
            message.extend([0x0A, u8::try_from(account.len()).unwrap()]);
            message.extend(account);
        }
        format!(
            "otpauth-migration://offline?data={}",
            base64::engine::general_purpose::URL_SAFE.encode(message)
        )
    }

    #[test]
    fn a_google_export_link_becomes_one_draft_per_account_without_echoing_secrets() {
        let (mut service, _, _) = unlocked();
        let link = migration_link(&[("Acme:one", b"aaaaaaaaaa"), ("two", b"bbbbbbbbbb")]);
        let drafts = service.draft_from_link(&link).unwrap();
        let names: Vec<_> = drafts
            .iter()
            .map(|d| (d.issuer.as_str(), d.account.as_str()))
            .collect();
        assert_eq!(names, [("Acme", "one"), ("", "two")]);
        let json = serde_json::to_string(&drafts).unwrap();
        assert!(!json.contains("aaaaaaaaaa") && !json.contains("MFRGGZDF"));
        service.add_draft(0, edits("one")).unwrap();
        assert_eq!(accounts(&mut service), ["one"]);
    }

    #[test]
    fn a_google_export_without_usable_accounts_says_why_instead_of_failing_blindly() {
        let (mut service, _, _) = unlocked();
        let no_data = migration_link(&[]);
        assert_eq!(
            service
                .draft_from_link(&no_data)
                .unwrap_err()
                .message
                .as_deref(),
            Some("the link has no data")
        );
        let no_accounts = "otpauth-migration://offline?data=EAE%3D";
        assert_eq!(
            service
                .draft_from_link(no_accounts)
                .unwrap_err()
                .message
                .as_deref(),
            Some("the link holds no accounts")
        );
        let no_secret = migration_link(&[("one", b"")]);
        assert_eq!(
            service
                .draft_from_link(&no_secret)
                .unwrap_err()
                .message
                .as_deref(),
            Some("the account's settings are not valid")
        );
        let damaged = "otpauth-migration://offline?data=%%%";
        assert_eq!(
            service
                .draft_from_link(damaged)
                .unwrap_err()
                .message
                .as_deref(),
            Some("the link's data is damaged")
        );
    }

    #[test]
    fn a_qr_image_with_google_export_codes_gives_their_accounts() {
        let (mut service, _, _) = unlocked();
        let first = migration_link(&[("one", b"aaaaaaaaaa")]);
        let second = migration_link(&[("two", b"bbbbbbbbbb")]);
        let drafts = service
            .draft_from_image(&qr_png_base64(&[&first, &second]))
            .unwrap();
        assert_eq!(drafts.len(), 2);
    }

    #[test]
    fn google_export_files_can_be_imported_through_the_wizard_path() {
        let (mut service, _, _) = unlocked();
        let file = migration_link(&[("one", b"aaaaaaaaaa"), ("two", b"bbbbbbbbbb")]);
        let formats = service.import_formats();
        assert!(formats.iter().any(|f| f.id == "google-migration"));
        let preview = service
            .import_preview("google-migration", file.as_bytes(), "")
            .unwrap();
        assert_eq!(preview.items.len(), 2);
        service
            .import_apply(accept_defaults(&preview), Vec::new())
            .unwrap();
        assert_eq!(accounts(&mut service), ["one", "two"]);
    }

    mod duplicate_check {
        use super::*;
        use crate::ipc::dto::DuplicateKind;

        fn found(
            service: &mut TestService,
            request: NewEntryRequest,
        ) -> Option<(DuplicateKind, String)> {
            service
                .check_duplicate(request)
                .unwrap()
                .map(|view| (view.kind, view.matches))
        }

        #[test]
        fn nothing_is_reported_for_an_account_that_is_not_in_the_vault() {
            let (mut service, _, _) = unlocked();
            assert_eq!(found(&mut service, totp_request("alice")), None);
            service.add_entry(totp_request("alice")).unwrap();
            let mut other = totp_request("bob");
            other.secret_base32 = "JBSWY3DPEHPK3PXP".into();
            assert_eq!(found(&mut service, other), None);
        }

        #[test]
        fn the_same_name_and_key_is_the_same_account_whatever_the_case() {
            let (mut service, _, _) = unlocked();
            service.add_entry(totp_request("alice")).unwrap();
            assert_eq!(
                found(&mut service, totp_request("ALICE")),
                Some((DuplicateKind::SameAccount, "Example · alice".into()))
            );
        }

        #[test]
        fn the_same_name_with_another_key_is_reported_as_such() {
            let (mut service, _, _) = unlocked();
            service.add_entry(totp_request("alice")).unwrap();
            let mut request = totp_request("alice");
            request.secret_base32 = "JBSWY3DPEHPK3PXP".into();
            assert_eq!(
                found(&mut service, request),
                Some((DuplicateKind::SameNameOtherKey, "Example · alice".into()))
            );
        }

        #[test]
        fn the_same_key_under_another_name_is_reported_with_the_existing_name() {
            let (mut service, _, _) = unlocked();
            service.add_entry(totp_request("alice")).unwrap();
            assert_eq!(
                found(&mut service, totp_request("bob")),
                Some((DuplicateKind::SameKeyOtherName, "Example · alice".into()))
            );
        }

        #[test]
        fn checking_changes_nothing_and_needs_the_vault_unlocked() {
            let (mut service, storage, _) = unlocked();
            service.add_entry(totp_request("alice")).unwrap();
            let before = storage.bytes();
            let _ = found(&mut service, totp_request("alice"));
            assert_eq!(storage.bytes(), before);
            assert_eq!(accounts(&mut service), ["alice"]);
            service.lock();
            assert_eq!(
                service
                    .check_duplicate(totp_request("alice"))
                    .unwrap_err()
                    .code,
                IpcErrorCode::Locked
            );
        }

        #[test]
        fn the_answer_never_contains_the_key() {
            let (mut service, _, _) = unlocked();
            service.add_entry(totp_request("alice")).unwrap();
            let view = service.check_duplicate(totp_request("alice")).unwrap();
            let text = serde_json::to_string(&view).unwrap();
            assert!(!text.contains("GEZDGNBVGY3TQOJQ"), "{text}");
        }

        #[test]
        fn a_draft_is_checked_with_the_edits_applied() {
            let (mut service, _, _) = unlocked();
            service.draft_from_link(&link("alice")).unwrap();
            service.add_draft(0, edits("alice")).unwrap();
            service.draft_from_link(&link("alice")).unwrap();
            let same = service
                .check_draft_duplicate(0, edits("alice"))
                .unwrap()
                .unwrap();
            assert_eq!(
                (same.kind, same.matches.as_str()),
                (DuplicateKind::SameAccount, "Example · alice")
            );
            let renamed = service
                .check_draft_duplicate(0, edits("carol"))
                .unwrap()
                .unwrap();
            assert_eq!(renamed.kind, DuplicateKind::SameKeyOtherName);
        }

        #[test]
        fn an_unknown_draft_cannot_be_checked() {
            let (mut service, _, _) = unlocked();
            assert_eq!(
                service
                    .check_draft_duplicate(3, edits("x"))
                    .unwrap_err()
                    .code,
                IpcErrorCode::NotFound
            );
        }
    }

    mod biometrics {
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::{Arc, Mutex};

        use mfa_core::biometric::{Availability, BiometricError, BiometricProvider, VaultKeyBytes};
        use zeroize::Zeroizing;

        use super::*;
        use crate::ipc::device_settings::{DeviceSettings, MemorySettings, SettingsStore};

        const DAY_SECONDS: u64 = 24 * 60 * 60;

        #[derive(Default)]
        struct FakeState {
            service_held_during_prompt: Option<bool>,
            available: bool,
            wrapped: Option<[u8; 32]>,
            next_release: Option<BiometricError>,
            prompts: u32,
        }

        /// A phone: wraps the key it is given and gives it back unless told to misbehave.
        #[derive(Clone, Default)]
        struct FakePhone(Arc<Mutex<FakeState>>, Arc<AtomicBool>);

        impl FakePhone {
            fn with_biometrics() -> Self {
                let phone = Self::default();
                phone.0.lock().unwrap().available = true;
                phone
            }

            fn fail_next_prompt_with(&self, error: BiometricError) {
                self.0.lock().unwrap().next_release = Some(error);
            }

            fn service_in_use_flag(&self) -> Arc<AtomicBool> {
                self.1.clone()
            }

            /// Whether the service was in use at the moment the person was asked, if they were.
            fn service_held_during_prompt(&self) -> Option<bool> {
                self.0.lock().unwrap().service_held_during_prompt
            }

            fn prompts(&self) -> u32 {
                self.0.lock().unwrap().prompts
            }

            fn holds_a_wrap(&self) -> bool {
                self.0.lock().unwrap().wrapped.is_some()
            }

            fn hold_another_key(&self) {
                self.0.lock().unwrap().wrapped = Some([9; 32]);
            }
        }

        impl BiometricProvider for FakePhone {
            fn availability(&self) -> Availability {
                if self.0.lock().unwrap().available {
                    Availability::Available
                } else {
                    Availability::Unavailable
                }
            }

            fn enrol(&mut self, key: &[u8; 32]) -> Result<(), BiometricError> {
                self.0.lock().unwrap().wrapped = Some(*key);
                Ok(())
            }

            fn release(&mut self) -> Result<VaultKeyBytes, BiometricError> {
                let mut state = self.0.lock().unwrap();
                state.prompts += 1;
                state.service_held_during_prompt = Some(self.1.load(Ordering::SeqCst));
                if let Some(error) = state.next_release.take() {
                    return Err(error);
                }
                state
                    .wrapped
                    .map(Zeroizing::new)
                    .ok_or(BiometricError::Invalidated)
            }

            fn remove(&mut self) {
                self.0.lock().unwrap().wrapped = None;
            }
        }

        /// The app's way in: the service is "held" only while an action runs, as the real lock is.
        struct Access<'a> {
            service: std::cell::RefCell<&'a mut TestService>,
            held: Arc<AtomicBool>,
        }

        impl crate::ipc::sync_service::ServiceAccess<MemoryStorage, TestClock, CountingRng> for Access<'_> {
            fn with<T>(&self, action: impl FnOnce(&mut TestService) -> T) -> T {
                self.held.store(true, Ordering::SeqCst);
                let result = action(&mut self.service.borrow_mut());
                self.held.store(false, Ordering::SeqCst);
                result
            }
        }

        fn unlock_with_biometric(service: &mut TestService) -> Result<(), IpcError> {
            let access = Access {
                service: std::cell::RefCell::new(service),
                held: Arc::default(),
            };
            crate::ipc::biometric_service::unlock_with_biometric(&access)
        }

        struct UnwritableSettings;

        impl SettingsStore for UnwritableSettings {
            fn load(&self) -> DeviceSettings {
                DeviceSettings::default()
            }

            fn save(&mut self, _: &DeviceSettings) -> std::io::Result<()> {
                Err(std::io::Error::other("read-only"))
            }
        }

        struct Device {
            service: TestService,
            phone: FakePhone,
            settings: MemorySettings,
            clock: TestClock,
        }

        fn device_with(phone: FakePhone) -> Device {
            let (storage, clock) = (MemoryStorage::new(), TestClock(Rc::new(Cell::new(0))));
            let settings = MemorySettings::default();
            let mut service = VaultService::new(storage, clock.clone(), CountingRng(1))
                .with_biometrics(Box::new(phone.clone()), Box::new(settings.clone()));
            service
                .create_vault(password(), KdfParams::MINIMUM)
                .unwrap();
            Device {
                service,
                phone,
                settings,
                clock,
            }
        }

        fn device() -> Device {
            device_with(FakePhone::with_biometrics())
        }

        fn enabled_and_locked() -> Device {
            let mut device = device();
            device.service.add_entry(totp_request("alice")).unwrap();
            device.service.biometric_enable(password()).unwrap();
            device.service.lock();
            device
        }

        fn code(result: Result<(), IpcError>) -> IpcErrorCode {
            result.unwrap_err().code
        }

        #[test]
        fn a_device_without_biometrics_says_so_and_refuses_to_enable_them() {
            let mut device = device_with(FakePhone::default());
            let status = device.service.biometric_status();
            assert!(!status.available && !status.enabled);
            assert_eq!(
                code(device.service.biometric_enable(password())),
                IpcErrorCode::BiometricUnavailable
            );
        }

        #[test]
        fn enabling_asks_for_the_password_again_and_enrols_nothing_when_it_is_wrong() {
            let mut device = device();
            assert_eq!(
                code(device.service.biometric_enable("wrong")),
                IpcErrorCode::WrongPassword
            );
            assert!(!device.phone.holds_a_wrap());
            assert!(!device.service.biometric_status().enabled);
        }

        #[test]
        fn enabling_needs_an_unlocked_vault() {
            let mut device = device();
            device.service.lock();
            assert_eq!(
                code(device.service.biometric_enable(password())),
                IpcErrorCode::Locked
            );
        }

        #[test]
        fn once_enabled_the_biometric_unlocks_the_locked_vault_with_all_entries() {
            let mut device = enabled_and_locked();
            assert!(device.service.biometric_status().enabled);
            assert!(!device.service.status().unwrap().unlocked);
            unlock_with_biometric(&mut device.service).unwrap();
            assert_eq!(accounts(&mut device.service), ["alice"]);
            assert_eq!(device.phone.prompts(), 1);
        }

        #[test]
        fn the_service_is_not_held_while_the_person_is_asked() {
            let mut device = enabled_and_locked();
            let access = Access {
                service: std::cell::RefCell::new(&mut device.service),
                held: device.phone.service_in_use_flag(),
            };
            crate::ipc::biometric_service::unlock_with_biometric(&access).unwrap();
            assert_eq!(device.phone.service_held_during_prompt(), Some(false));
        }

        #[test]
        fn the_service_is_held_for_the_checks_before_and_after() {
            let mut device = enabled_and_locked();
            let access = Access {
                service: std::cell::RefCell::new(&mut device.service),
                held: device.phone.service_in_use_flag(),
            };
            crate::ipc::biometric_service::unlock_with_biometric(&access).unwrap();
            assert!(!access.held.load(Ordering::SeqCst), "and let go again");
            assert_eq!(device.phone.prompts(), 1);
        }

        #[test]
        fn without_enabling_there_is_nothing_to_unlock_with() {
            let mut device = device();
            device.service.lock();
            assert_eq!(
                code(unlock_with_biometric(&mut device.service)),
                IpcErrorCode::BiometricNotEnabled
            );
            assert_eq!(device.phone.prompts(), 0);
        }

        #[test]
        fn a_cancelled_or_failed_prompt_leaves_the_vault_locked_and_biometrics_on() {
            let mut device = enabled_and_locked();
            device
                .phone
                .fail_next_prompt_with(BiometricError::Cancelled);
            assert_eq!(
                code(unlock_with_biometric(&mut device.service)),
                IpcErrorCode::BiometricCancelled
            );
            device.phone.fail_next_prompt_with(BiometricError::Failed);
            assert_eq!(
                code(unlock_with_biometric(&mut device.service)),
                IpcErrorCode::BiometricFailed
            );
            assert!(!device.service.status().unwrap().unlocked);
            assert!(device.service.biometric_status().enabled);
            unlock_with_biometric(&mut device.service).unwrap();
        }

        #[test]
        fn the_password_always_still_works() {
            let mut device = enabled_and_locked();
            device.phone.fail_next_prompt_with(BiometricError::Failed);
            let _ = unlock_with_biometric(&mut device.service);
            device.service.unlock(password()).unwrap();
        }

        #[test]
        fn a_dropped_biometric_key_switches_biometrics_off_and_deletes_the_wrap() {
            let mut device = enabled_and_locked();
            device
                .phone
                .fail_next_prompt_with(BiometricError::Invalidated);
            assert_eq!(
                code(unlock_with_biometric(&mut device.service)),
                IpcErrorCode::BiometricInvalidated
            );
            assert!(!device.service.biometric_status().enabled);
            assert!(!device.phone.holds_a_wrap());
            assert_eq!(
                code(unlock_with_biometric(&mut device.service)),
                IpcErrorCode::BiometricNotEnabled
            );
        }

        #[test]
        fn a_wrapped_key_that_does_not_open_this_vault_counts_as_invalidated() {
            let mut device = enabled_and_locked();
            device.phone.hold_another_key();
            assert_eq!(
                code(unlock_with_biometric(&mut device.service)),
                IpcErrorCode::BiometricInvalidated
            );
            assert!(!device.service.biometric_status().enabled);
            assert!(!device.service.status().unwrap().unlocked);
        }

        #[test]
        fn after_the_period_the_password_is_due_and_no_prompt_is_shown() {
            let mut device = enabled_and_locked();
            device.clock.advance_secs(7 * DAY_SECONDS + 1);
            assert!(device.service.biometric_status().password_due);
            assert_eq!(
                code(unlock_with_biometric(&mut device.service)),
                IpcErrorCode::PasswordDue
            );
            assert_eq!(device.phone.prompts(), 0);
        }

        #[test]
        fn typing_the_password_starts_the_period_again() {
            let mut device = enabled_and_locked();
            device.clock.advance_secs(7 * DAY_SECONDS + 1);
            device.service.unlock(password()).unwrap();
            device.service.lock();
            assert!(!device.service.biometric_status().password_due);
            unlock_with_biometric(&mut device.service).unwrap();
        }

        #[test]
        fn a_biometric_unlock_does_not_start_the_period_again() {
            let mut device = enabled_and_locked();
            device.clock.advance_secs(6 * DAY_SECONDS);
            unlock_with_biometric(&mut device.service).unwrap();
            device.service.lock();
            device.clock.advance_secs(2 * DAY_SECONDS);
            assert!(device.service.biometric_status().password_due);
        }

        #[test]
        fn the_period_can_be_changed_within_limits() {
            let mut device = enabled_and_locked();
            device.service.set_biometric_reprompt_days(30).unwrap();
            assert_eq!(device.service.biometric_status().reprompt_days, 30);
            device.clock.advance_secs(20 * DAY_SECONDS);
            unlock_with_biometric(&mut device.service).unwrap();
            for bad in [0, 366] {
                assert_eq!(
                    code(device.service.set_biometric_reprompt_days(bad)),
                    IpcErrorCode::InvalidInput
                );
            }
        }

        #[test]
        fn a_password_change_turns_biometric_unlock_off_and_says_so() {
            let mut device = device();
            device.service.biometric_enable(password()).unwrap();
            let changed = device
                .service
                .change_password(password(), new_password(), KdfParams::MINIMUM)
                .unwrap();
            assert!(changed.biometric_turned_off);
            assert!(!device.phone.holds_a_wrap());
            assert!(!device.service.biometric_status().enabled);
        }

        #[test]
        fn biometric_unlock_works_again_once_turned_on_with_the_new_password() {
            let mut device = enabled_and_locked();
            device.service.unlock(password()).unwrap();
            device
                .service
                .change_password(password(), new_password(), KdfParams::MINIMUM)
                .unwrap();
            device.service.biometric_enable(new_password()).unwrap();
            device.service.lock();
            unlock_with_biometric(&mut device.service).unwrap();
        }

        #[test]
        fn a_password_change_without_biometric_unlock_does_not_report_turning_it_off() {
            let mut device = device();
            let changed = device
                .service
                .change_password(password(), new_password(), KdfParams::MINIMUM)
                .unwrap();
            assert!(!changed.biometric_turned_off);
        }

        #[test]
        fn a_refused_password_change_keeps_biometric_unlock() {
            let mut device = enabled_and_locked();
            device.service.unlock(password()).unwrap();
            assert!(
                device
                    .service
                    .change_password("wrong", new_password(), KdfParams::MINIMUM)
                    .is_err()
            );
            device.service.lock();
            unlock_with_biometric(&mut device.service).unwrap();
        }

        #[test]
        fn disabling_deletes_the_wrap_and_works_while_locked() {
            let mut device = enabled_and_locked();
            device.service.biometric_disable().unwrap();
            assert!(!device.phone.holds_a_wrap());
            assert!(!device.service.biometric_status().enabled);
            assert_eq!(
                code(unlock_with_biometric(&mut device.service)),
                IpcErrorCode::BiometricNotEnabled
            );
        }

        #[test]
        fn enabling_is_undone_when_the_setting_cannot_be_saved() {
            let (storage, clock) = (MemoryStorage::new(), TestClock(Rc::new(Cell::new(0))));
            let phone = FakePhone::with_biometrics();
            let mut service = VaultService::new(storage, clock, CountingRng(1))
                .with_biometrics(Box::new(phone.clone()), Box::new(UnwritableSettings));
            service
                .create_vault(password(), KdfParams::MINIMUM)
                .unwrap();
            assert_eq!(
                code(service.biometric_enable(password())),
                IpcErrorCode::StorageFailed
            );
            assert!(!phone.holds_a_wrap());
        }

        #[test]
        fn the_settings_hold_no_key_or_secret() {
            let device = enabled_and_locked();
            let saved = serde_json::to_string(&device.settings.load()).unwrap();
            assert!(!saved.to_lowercase().contains("key"), "{saved}");
            assert!(!saved.contains("GEZDGNBV"), "{saved}");
        }
    }

    const EXPORT_PASSWORD: &str = "an export password 123";

    #[test]
    fn an_export_file_opens_with_the_export_password_and_nothing_else() {
        let (mut service, _, _) = unlocked();
        service.add_entry(totp_request("a")).unwrap();
        let file = service
            .export_vault(password(), EXPORT_PASSWORD, true, false, KdfParams::MINIMUM)
            .unwrap();
        let read = mfa_core::vault::read_export(EXPORT_PASSWORD, &file).unwrap();
        assert_eq!(read.entries.len(), 1);
        assert_eq!(read.entries[0].account, "a");
    }

    #[test]
    fn an_export_maps_its_failures_to_stable_codes() {
        let (mut service, _, _) = unlocked();
        let wrong = service
            .export_vault("wrong", EXPORT_PASSWORD, true, false, KdfParams::MINIMUM)
            .unwrap_err();
        assert_eq!(wrong.code, IpcErrorCode::WrongPassword);
        let weak = service
            .export_vault(
                password(),
                &fresh_password()[..5],
                true,
                false,
                KdfParams::MINIMUM,
            )
            .unwrap_err();
        assert_eq!(weak.code, IpcErrorCode::WeakPassword);
    }

    #[test]
    fn an_export_needs_an_unlocked_vault() {
        let (mut service, _, _) = service();
        let locked = service
            .export_vault(password(), EXPORT_PASSWORD, true, false, KdfParams::MINIMUM)
            .unwrap_err();
        assert_eq!(locked.code, IpcErrorCode::Locked);
    }

    fn work_folder() -> NewFolderRequest {
        NewFolderRequest {
            name: "Work".into(),
            color: "blue".into(),
            icon: "briefcase".into(),
            icon_image_base64: None,
        }
    }

    #[test]
    fn an_export_file_imports_with_its_accounts_folders_and_placements() {
        let (mut service, _, _) = unlocked();
        let folder = service.add_folder(work_folder()).unwrap();
        let entry = service.add_entry(totp_request("a")).unwrap();
        service.put_entry_in_folder(&entry, Some(&folder)).unwrap();
        let file = service
            .export_vault(password(), EXPORT_PASSWORD, true, false, KdfParams::MINIMUM)
            .unwrap();

        let (mut other, _, _) = unlocked();
        let preview = other.import_export_preview(&file, EXPORT_PASSWORD).unwrap();
        assert_eq!(preview.items.len(), 1);
        assert_eq!(preview.items[0].account, "a");
        assert_eq!(preview.items[0].status, ImportStatus::New);
        // The preview changed nothing.
        assert_eq!(accounts(&mut other).len(), 0);
        assert_eq!(other.list_folders().unwrap().len(), 0);

        let result = other
            .import_apply(accept_defaults(&preview), Vec::new())
            .unwrap();
        assert_eq!((result.added, result.replaced, result.skipped), (1, 0, 0));
        assert_eq!(accounts(&mut other), ["a"]);
        let folders = other.list_folders().unwrap();
        assert_eq!(folders.len(), 1);
        assert_eq!(folders[0].name, "Work");
        assert_eq!(folders[0].account_count, 1);
        let entries = other.list_entries().unwrap();
        assert_eq!(
            entries[0].folder_id.as_deref(),
            Some(folders[0].id.as_str())
        );
        // The file is not offered again.
        assert_eq!(
            other
                .import_apply(accept_defaults(&preview), Vec::new())
                .unwrap_err()
                .code,
            IpcErrorCode::NotFound
        );
    }

    #[test]
    fn an_export_preview_shows_the_folders_and_what_sits_in_them() {
        let (mut service, _, _) = unlocked();
        let folder = service.add_folder(work_folder()).unwrap();
        let placed = service.add_entry(totp_request("a")).unwrap();
        service.put_entry_in_folder(&placed, Some(&folder)).unwrap();
        service.add_entry(totp_request("b")).unwrap();
        let file = service
            .export_vault(password(), EXPORT_PASSWORD, true, false, KdfParams::MINIMUM)
            .unwrap();

        let (mut other, _, _) = unlocked();
        let preview = other.import_export_preview(&file, EXPORT_PASSWORD).unwrap();
        assert_eq!(preview.folders.len(), 1);
        assert_eq!(preview.folders[0].name, "Work");
        assert_eq!(preview.folders[0].color, "blue");
        assert_eq!(preview.folders[0].icon, "briefcase");
        assert_eq!(preview.folders[0].parent, None);
        let placed_item = preview
            .items
            .iter()
            .find(|item| item.account == "a")
            .unwrap();
        let loose_item = preview
            .items
            .iter()
            .find(|item| item.account == "b")
            .unwrap();
        assert_eq!(placed_item.folder, Some(0));
        assert_eq!(loose_item.folder, None);
        // Showing the folders changed nothing in the vault.
        assert_eq!(other.list_folders().unwrap().len(), 0);
        assert_eq!(accounts(&mut other).len(), 0);
    }

    #[test]
    fn an_export_import_refuses_a_wrong_password_and_a_foreign_file() {
        let (mut service, _, _) = unlocked();
        service.add_entry(totp_request("a")).unwrap();
        let file = service
            .export_vault(password(), EXPORT_PASSWORD, true, false, KdfParams::MINIMUM)
            .unwrap();
        let (mut other, storage, _) = unlocked();
        assert_eq!(
            other
                .import_export_preview(&file, "a wrong export password")
                .unwrap_err()
                .code,
            IpcErrorCode::WrongPassword
        );
        // The vault file of `other` opens with its own password, but it is not an export.
        let vault_file = storage.bytes().unwrap();
        assert_eq!(
            other
                .import_export_preview(&vault_file, password())
                .unwrap_err()
                .code,
            IpcErrorCode::InvalidInput
        );
        assert_eq!(accounts(&mut other).len(), 0);
    }

    #[test]
    fn an_export_import_needs_an_unlocked_vault() {
        let (mut service, _, _) = service();
        assert_eq!(
            service
                .import_export_preview(&[], EXPORT_PASSWORD)
                .unwrap_err()
                .code,
            IpcErrorCode::Locked
        );
    }

    #[test]
    fn an_export_import_respects_the_choices_against_the_vault_as_it_is() {
        let (mut service, _, _) = unlocked();
        service.add_entry(totp_request("a")).unwrap();
        let file = service
            .export_vault(
                password(),
                EXPORT_PASSWORD,
                false,
                false,
                KdfParams::MINIMUM,
            )
            .unwrap();
        let (mut other, _, _) = unlocked();
        other.add_entry(totp_request("a")).unwrap();
        let preview = other.import_export_preview(&file, EXPORT_PASSWORD).unwrap();
        assert_eq!(preview.items[0].status, ImportStatus::DuplicateInVault);
        let result = other
            .import_apply(accept_defaults(&preview), Vec::new())
            .unwrap();
        assert_eq!((result.added, result.replaced, result.skipped), (0, 0, 1));
        assert_eq!(accounts(&mut other).len(), 1);
        assert_eq!(other.list_folders().unwrap().len(), 0);
    }

    /// Turns a sync target on in the service's vault, without writing any sync file, and
    /// returns its id.
    fn turned_on(service: &mut TestService, name: &str) -> [u8; 16] {
        let setup = service
            .session
            .prepare_new_sync(
                name,
                "violet harbor cactus ledger",
                ProviderConfig::new("file", [("path", "/nowhere")]),
                KdfParams::MINIMUM,
            )
            .unwrap();
        service.session.commit_new_sync(setup).unwrap();
        service
            .session
            .data()
            .unwrap()
            .syncs
            .last()
            .unwrap()
            .sync_id
    }

    #[test]
    fn an_export_carries_the_sync_targets_when_they_are_chosen() {
        let (mut service, _, _) = unlocked();
        service.add_entry(totp_request("a")).unwrap();
        turned_on(&mut service, "Work");
        let file = service
            .export_vault(password(), EXPORT_PASSWORD, true, true, KdfParams::MINIMUM)
            .unwrap();
        let read = mfa_core::vault::read_export(EXPORT_PASSWORD, &file).unwrap();
        assert_eq!(read.syncs.len(), 1);
        assert_eq!(read.syncs[0].name, "Work");
    }

    #[test]
    fn an_export_import_adopts_targets_and_lands_the_file_placements() {
        // The sending copy keeps a folder in its sync target.
        let (mut sender, _, _) = unlocked();
        let work = turned_on(&mut sender, "Work");
        let folder = sender.add_folder(work_folder()).unwrap();
        sender
            .session
            .place_folder(parse_entry_id(&folder).unwrap(), Placement::Target(work))
            .unwrap();
        sender.add_entry(totp_request("a")).unwrap();
        let file = sender
            .export_vault(password(), EXPORT_PASSWORD, true, true, KdfParams::MINIMUM)
            .unwrap();

        // The receiving copy already has a target of the same name, under a different id.
        let (mut receiver, _, _) = unlocked_seeded(200);
        turned_on(&mut receiver, "Work");
        let preview = receiver
            .import_export_preview(&file, EXPORT_PASSWORD)
            .unwrap();
        receiver
            .import_apply(accept_defaults(&preview), Vec::new())
            .unwrap();

        let data = receiver.session.data().unwrap();
        assert_eq!(data.syncs.len(), 2);
        assert_eq!(data.syncs[0].name, "Work");
        assert_eq!(data.syncs[1].name, "Work 2");
        assert_eq!(data.syncs[1].sync_id, work);
        // The folder the import created keeps the file's placement, into the adopted target.
        let placed = data
            .folders
            .iter()
            .find(|found| found.name == "Work")
            .unwrap();
        assert_eq!(
            data.placements.get(&placed.id),
            Some(&Placement::Target(work))
        );
    }

    #[test]
    fn an_export_import_reuses_the_file_ids_so_a_first_sync_can_match_them() {
        let (mut sender, _, _) = unlocked();
        let folder = sender.add_folder(work_folder()).unwrap();
        let account = sender.add_entry(totp_request("a")).unwrap();
        let file = sender
            .export_vault(password(), EXPORT_PASSWORD, true, false, KdfParams::MINIMUM)
            .unwrap();

        // A different rng seed, so the receiver's own ids cannot be the file's.
        let (mut receiver, _, _) = unlocked_seeded(200);
        let preview = receiver
            .import_export_preview(&file, EXPORT_PASSWORD)
            .unwrap();
        receiver
            .import_apply(accept_defaults(&preview), Vec::new())
            .unwrap();

        let data = receiver.session.data().unwrap();
        assert_eq!(data.entries.len(), 1);
        assert_eq!(data.entries[0].id, parse_entry_id(&account).unwrap());
        assert_eq!(data.folders.len(), 1);
        assert_eq!(data.folders[0].id, parse_entry_id(&folder).unwrap());
    }

    #[test]
    fn an_import_falls_back_to_a_fresh_id_where_the_vault_holds_the_file_s() {
        // Both services run on the same rng seed, so they hand out the same ids in the same
        // order: the receiver's first entry sits under the id the file's first account carries.
        let (mut sender, _, _) = unlocked();
        sender.add_entry(totp_request("a")).unwrap();
        let file = sender
            .export_vault(
                password(),
                EXPORT_PASSWORD,
                false,
                false,
                KdfParams::MINIMUM,
            )
            .unwrap();

        let (mut receiver, _, _) = unlocked();
        let mut other = totp_request("b");
        // A different secret, so nothing in the vault matches the file's account by content —
        // only the id collides, and the import has to fall back to a fresh one.
        other.secret_base32 = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJR".into();
        let taken = receiver.add_entry(other).unwrap();
        let preview = receiver
            .import_export_preview(&file, EXPORT_PASSWORD)
            .unwrap();
        assert_eq!(preview.items[0].status, ImportStatus::New);
        receiver
            .import_apply(accept_defaults(&preview), Vec::new())
            .unwrap();

        let data = receiver.session.data().unwrap();
        assert_eq!(data.entries.len(), 2);
        let imported = data
            .entries
            .iter()
            .find(|entry| entry.account == "a")
            .unwrap();
        assert_ne!(imported.id, parse_entry_id(&taken).unwrap());
    }

    #[test]
    fn an_export_preview_lists_its_sync_targets_and_says_which_it_can_reach() {
        let (mut sender, _, _) = unlocked();
        sender.add_entry(totp_request("a")).unwrap();
        turned_on(&mut sender, "Work");
        let file = sender
            .export_vault(password(), EXPORT_PASSWORD, false, true, KdfParams::MINIMUM)
            .unwrap();

        let (mut receiver, _, _) = unlocked();
        let preview = receiver
            .import_export_preview(&file, EXPORT_PASSWORD)
            .unwrap();
        assert_eq!(preview.syncs.len(), 1);
        assert_eq!(preview.syncs[0].name, "Work");
        // The target's own place ("/nowhere") cannot be reached on this machine.
        assert!(!preview.syncs[0].reachable);
        assert_eq!(preview.syncs[0].location, "");
        assert!(!preview.syncs[0].held);
        // Showing the targets changed nothing in the vault.
        assert_eq!(receiver.session.data().unwrap().syncs.len(), 0);
    }

    #[test]
    fn a_target_the_vault_already_holds_is_shown_as_held() {
        let (mut sender, _, _) = unlocked();
        turned_on(&mut sender, "Work");
        sender.add_entry(totp_request("a")).unwrap();
        let file = sender
            .export_vault(password(), EXPORT_PASSWORD, false, true, KdfParams::MINIMUM)
            .unwrap();

        let (mut receiver, _, _) = unlocked();
        let first = receiver
            .import_export_preview(&file, EXPORT_PASSWORD)
            .unwrap();
        assert!(!first.syncs[0].held);
        receiver
            .import_apply(accept_defaults(&first), Vec::new())
            .unwrap();

        // The receiver now holds the file's target, so a second preview shows it as held.
        let second = receiver
            .import_export_preview(&file, EXPORT_PASSWORD)
            .unwrap();
        assert!(second.syncs[0].held);
    }

    #[test]
    fn an_export_import_skips_a_target_and_keeps_no_record_for_it() {
        let (mut sender, _, _) = unlocked();
        let work = turned_on(&mut sender, "Work");
        let folder = sender.add_folder(work_folder()).unwrap();
        sender
            .session
            .place_folder(parse_entry_id(&folder).unwrap(), Placement::Target(work))
            .unwrap();
        sender.add_entry(totp_request("a")).unwrap();
        let file = sender
            .export_vault(password(), EXPORT_PASSWORD, true, true, KdfParams::MINIMUM)
            .unwrap();

        let (mut receiver, _, _) = unlocked();
        let preview = receiver
            .import_export_preview(&file, EXPORT_PASSWORD)
            .unwrap();
        let sync_id = preview.syncs[0].sync_id.clone();
        receiver
            .import_apply(
                accept_defaults(&preview),
                vec![ImportSyncChoice {
                    sync_id,
                    adopt: false,
                }],
            )
            .unwrap();

        let data = receiver.session.data().unwrap();
        // The target was not adopted.
        assert_eq!(data.syncs.len(), 0);
        // The folder is still imported, but the file's placement into the skipped target did not
        // land: it is not kept in that target.
        let placed = data
            .folders
            .iter()
            .find(|found| found.name == "Work")
            .unwrap();
        assert_ne!(
            data.placements.get(&placed.id),
            Some(&Placement::Target(work))
        );
    }

    #[test]
    fn choosing_a_file_for_an_import_target_needs_an_unlocked_vault() {
        let (mut locked, _, _) = service();
        let id = "07".repeat(16);
        assert_eq!(
            locked
                .import_sync_file_chosen(&id, std::path::PathBuf::from("/x.mfasync"))
                .unwrap_err()
                .code,
            IpcErrorCode::Locked
        );
    }

    #[test]
    fn an_export_import_refuses_a_chosen_file_that_is_not_this_syncs() {
        let (mut sender, _, _) = unlocked();
        turned_on(&mut sender, "Work");
        sender.add_entry(totp_request("a")).unwrap();
        let file = sender
            .export_vault(password(), EXPORT_PASSWORD, false, true, KdfParams::MINIMUM)
            .unwrap();

        let (mut receiver, _, _) = unlocked();
        let preview = receiver
            .import_export_preview(&file, EXPORT_PASSWORD)
            .unwrap();
        let sync_id = preview.syncs[0].sync_id.clone();
        // A file that exists but holds something else, not a sync file of this target.
        let wrong = std::env::temp_dir().join("mfa-provider-test-not-a-sync-file.mfasync");
        std::fs::write(&wrong, b"this is not a sync file").unwrap();
        receiver
            .import_sync_file_chosen(&sync_id, wrong.clone())
            .unwrap();

        // The bad choice refuses the whole import: the target is not adopted and the account is
        // not added, because the chosen file is checked before anything is applied.
        assert!(
            receiver
                .import_apply(
                    accept_defaults(&preview),
                    vec![ImportSyncChoice {
                        sync_id,
                        adopt: true
                    }],
                )
                .is_err()
        );
        let data = receiver.session.data().unwrap();
        assert_eq!(data.syncs.len(), 0);
        assert_eq!(data.entries.len(), 0);
        let _ = std::fs::remove_file(&wrong);
    }
}
