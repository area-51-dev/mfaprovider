//! Tauri commands: thin wrappers that lock the shared service and delegate to it.
//! Argon2 runs inside some of them, so they are `async` to stay off the UI thread.

use std::sync::{Mutex, MutexGuard, PoisonError};

use mfa_core::biometric::BiometricProvider;
use mfa_core::password_strength::password_strength;
use mfa_core::vault::SystemEvent;
use mfa_storage::FileStorage;
use tauri::State;
use zeroize::Zeroizing;

use super::biometric_service;
use super::device_settings::FileSettings;
use super::dto::{
    BiometricStatus, DeletePreviewView, DraftEditsRequest, DraftView, DuplicateView,
    EntryChangesRequest, EntryView, FileFingerprintView, ImportChoice, ImportFormatView,
    ImportPreview, ImportResult, ImportSyncChoice, NewEntryRequest, OtpTypeView,
    PasswordChangeView, PasswordStrengthView, RevealedSecret, RevealedSyncSecret, SyncFilePurpose,
    SyncJoinPreview, SyncRoundView, SyncStatusView, VaultStatus,
};
use super::error::{IpcError, IpcErrorCode};
use super::folder_service::{
    FolderChangesRequest, FolderMergeView, FolderView, LookAlikesView, NewFolderRequest,
    SyncMoveView,
};
use super::history_service::HistoryEventView;
use super::service::{VaultService, decode_base64_file};
use super::sync_file::DocumentAccess;
use super::sync_service::{self, ServiceAccess};
use super::updates::UpdateView;
use crate::export_dialog;
use crate::platform::{OsRng, SystemClock, tuned_kdf_params};
use crate::sync_dialog;

pub type Service = VaultService<FileStorage, SystemClock, OsRng>;

pub struct AppState(Mutex<Service>);

impl ServiceAccess<FileStorage, SystemClock, OsRng> for AppState {
    fn with<T>(&self, action: impl FnOnce(&mut Service) -> T) -> T {
        action(&mut self.service())
    }
}

impl AppState {
    pub fn new(
        vault_path: std::path::PathBuf,
        biometrics: Box<dyn BiometricProvider>,
        documents: Box<dyn DocumentAccess>,
    ) -> Self {
        let settings = FileSettings::new(vault_path.with_file_name("device.json"));
        let service =
            VaultService::new(FileStorage::new(vault_path), SystemClock::default(), OsRng)
                .with_biometrics(biometrics, Box::new(settings))
                .with_documents(documents);
        Self(Mutex::new(service))
    }

    /// If another thread panicked while holding the lock, the vault is locked before use.
    pub fn service(&self) -> MutexGuard<'_, Service> {
        self.0.lock().unwrap_or_else(|poisoned: PoisonError<_>| {
            let mut service = poisoned.into_inner();
            service.lock();
            service
        })
    }
}

#[tauri::command]
pub async fn vault_status(state: State<'_, AppState>) -> Result<VaultStatus, IpcError> {
    state.service().status()
}

#[tauri::command]
pub async fn list_otp_types(state: State<'_, AppState>) -> Result<Vec<OtpTypeView>, IpcError> {
    Ok(state.service().otp_types())
}

/// How hard a password being chosen is to guess (ADR-0024). It needs no vault.
#[tauri::command]
pub async fn rate_password(password: String) -> PasswordStrengthView {
    password_strength(&Zeroizing::new(password)).into()
}

#[tauri::command]
pub async fn create_vault(state: State<'_, AppState>, password: String) -> Result<(), IpcError> {
    let password = Zeroizing::new(password);
    let kdf = tuned_kdf_params();
    state.service().create_vault(&password, kdf)
}

#[tauri::command]
pub async fn unlock(state: State<'_, AppState>, password: String) -> Result<(), IpcError> {
    let password = Zeroizing::new(password);
    state.service().unlock(&password)
}

#[tauri::command]
pub async fn biometric_status(state: State<'_, AppState>) -> Result<BiometricStatus, IpcError> {
    Ok(state.service().biometric_status())
}

#[tauri::command]
pub async fn biometric_enable(
    state: State<'_, AppState>,
    password: String,
) -> Result<(), IpcError> {
    let password = Zeroizing::new(password);
    state.service().biometric_enable(&password)
}

#[tauri::command]
pub async fn biometric_disable(state: State<'_, AppState>) -> Result<(), IpcError> {
    state.service().biometric_disable()
}

#[tauri::command]
pub async fn unlock_with_biometric(state: State<'_, AppState>) -> Result<(), IpcError> {
    biometric_service::unlock_with_biometric(&*state)
}

#[tauri::command]
pub async fn set_biometric_reprompt_days(
    state: State<'_, AppState>,
    days: u32,
) -> Result<(), IpcError> {
    state.service().set_biometric_reprompt_days(days)
}

#[tauri::command]
pub async fn lock(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<(), IpcError> {
    state.service().lock();
    crate::clipboard::clear(&app);
    Ok(())
}

/// Copies a code or secret and clears it after `clear_after_seconds` (ADR-0062).
#[tauri::command]
pub async fn copy_secret(
    app: tauri::AppHandle,
    text: String,
    clear_after_seconds: u32,
) -> Result<(), IpcError> {
    let clear_after = std::time::Duration::from_secs(u64::from(clear_after_seconds.max(1)));
    crate::clipboard::copy(&app, zeroize::Zeroizing::new(text), clear_after)
        .then_some(())
        .ok_or_else(|| IpcError::invalid_input("the clipboard could not be written"))
}

#[tauri::command]
pub async fn delete_preview(state: State<'_, AppState>) -> Result<DeletePreviewView, IpcError> {
    state.service().delete_preview()
}

#[tauri::command]
pub async fn delete_vault(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    password: String,
) -> Result<(), IpcError> {
    let password = zeroize::Zeroizing::new(password);
    state.service().delete_vault(&password)?;
    crate::clipboard::clear(&app);
    Ok(())
}

#[tauri::command]
pub async fn report_backgrounded(state: State<'_, AppState>) -> Result<(), IpcError> {
    state.service().notify(SystemEvent::Backgrounded);
    Ok(())
}

#[tauri::command]
pub async fn report_foregrounded(state: State<'_, AppState>) -> Result<(), IpcError> {
    state.service().return_to_foreground();
    Ok(())
}

/// Only on a phone does a system screen (file picker, password manager) cover the app; on a desktop nothing is excused.
#[tauri::command]
pub async fn expect_system_screen(state: State<'_, AppState>) -> Result<(), IpcError> {
    if cfg!(mobile) {
        state.service().expect_system_screen();
    }
    Ok(())
}

#[tauri::command]
pub async fn record_activity(state: State<'_, AppState>) -> Result<(), IpcError> {
    state.service().record_activity();
    Ok(())
}

/// `seconds` of `null` turns the idle lock off.
#[tauri::command]
pub async fn set_idle_lock(
    state: State<'_, AppState>,
    seconds: Option<u32>,
) -> Result<(), IpcError> {
    state.service().set_idle_lock(seconds)
}

#[tauri::command]
pub async fn list_entries(state: State<'_, AppState>) -> Result<Vec<EntryView>, IpcError> {
    state.service().list_entries()
}

#[tauri::command]
pub async fn add_entry(
    state: State<'_, AppState>,
    request: NewEntryRequest,
) -> Result<String, IpcError> {
    state.service().add_entry(request)
}

#[tauri::command]
pub async fn edit_entry(
    state: State<'_, AppState>,
    id: String,
    request: EntryChangesRequest,
) -> Result<(), IpcError> {
    state.service().edit_entry(&id, request)
}

#[tauri::command]
pub async fn delete_entry(state: State<'_, AppState>, id: String) -> Result<(), IpcError> {
    state.service().delete_entry(&id)
}

/// Fetches the website's own favicon for one account and stores it as its icon (ADR-0057).
/// One guarded request per press; desktop builds only.
#[tauri::command]
pub async fn fetch_favicon(state: State<'_, AppState>, id: String) -> Result<(), IpcError> {
    let website = state.service().website_for_fetch(&id)?;
    let image = super::favicon::fetch_icon(&website).await?;
    state.service().store_icon_image(&id, image)
}

/// Whether this build can fetch website icons: desktop only (ADR-0057).
#[tauri::command]
pub async fn favicon_fetch_available() -> bool {
    cfg!(desktop)
}

/// The project's page. The page never supplies a link: only this one can be opened.
const PROJECT_URL: &str = "https://github.com/area-51-dev/mfaprovider";
const RELEASES_URL: &str = "https://github.com/area-51-dev/mfaprovider/releases";
const PLAY_URL: &str = "market://details?id=dev.area51.mfaprovider";

/// The licences of everything bundled in the app, which `scripts/supply-chain` writes.
#[tauri::command]
pub async fn third_party_notices() -> &'static str {
    include_str!("../../../src/features/about/third-party-notices.txt")
}

#[tauri::command]
pub async fn app_version(app: tauri::AppHandle) -> String {
    app.package_info().version.to_string()
}

/// Opens the project's page in the system's browser.
#[tauri::command]
pub async fn open_project_page(app: tauri::AppHandle) -> Result<(), IpcError> {
    open_page(&app, PROJECT_URL)
}

/// Opens where this copy gets its updates: Google Play if it came from there, else the releases.
#[tauri::command]
pub async fn open_releases_page(app: tauri::AppHandle) -> Result<(), IpcError> {
    let url = if crate::links::from_play(&app) {
        PLAY_URL
    } else {
        RELEASES_URL
    };
    open_page(&app, url)
}

fn open_page(app: &tauri::AppHandle, url: &str) -> Result<(), IpcError> {
    crate::links::open(app, url)
        .then_some(())
        .ok_or_else(|| IpcError::invalid_input("the link could not be opened"))
}

/// Whether a newer release exists (ADR-0056).
#[tauri::command]
pub async fn check_for_update(app: tauri::AppHandle) -> Result<UpdateView, IpcError> {
    #[cfg(desktop)]
    {
        super::updates::look(&app).await
    }
    #[cfg(mobile)]
    {
        Ok(UpdateView {
            can_check: false,
            from_play: crate::links::from_play(&app),
            newer: None,
        })
    }
}

/// Downloads, verifies and installs the version the user agreed to (ADR-0061).
#[tauri::command]
pub async fn install_update(
    app: tauri::AppHandle,
    version: String,
    on_progress: tauri::ipc::Channel<u8>,
) -> Result<(), IpcError> {
    #[cfg(desktop)]
    {
        super::updates::install(&app, &version, on_progress).await
    }
    #[cfg(mobile)]
    {
        let _ = (app, version, on_progress);
        Err(IpcError::invalid_input("phones update through their store"))
    }
}

#[tauri::command]
pub async fn list_folders(state: State<'_, AppState>) -> Result<Vec<FolderView>, IpcError> {
    state.service().list_folders()
}

#[tauri::command]
pub async fn add_folder(
    state: State<'_, AppState>,
    request: NewFolderRequest,
) -> Result<String, IpcError> {
    state.service().add_folder(request)
}

#[tauri::command]
pub async fn edit_folder(
    state: State<'_, AppState>,
    id: String,
    request: FolderChangesRequest,
) -> Result<(), IpcError> {
    state.service().edit_folder(&id, request)
}

/// Never deletes an account: what was inside is left outside any folder.
#[tauri::command]
pub async fn delete_folder(state: State<'_, AppState>, id: String) -> Result<(), IpcError> {
    state.service().delete_folder(&id)
}

#[tauri::command]
pub async fn history(state: State<'_, AppState>) -> Result<Vec<HistoryEventView>, IpcError> {
    state.service().history()
}

#[tauri::command]
pub async fn clear_history(state: State<'_, AppState>) -> Result<(), IpcError> {
    state.service().clear_history()
}

#[tauri::command]
pub async fn look_alikes(state: State<'_, AppState>) -> Result<LookAlikesView, IpcError> {
    state.service().look_alikes()
}

#[tauri::command]
pub async fn preview_folder_merge(
    state: State<'_, AppState>,
    sources: Vec<String>,
    into: String,
) -> Result<FolderMergeView, IpcError> {
    state.service().preview_folder_merge(&sources, &into)
}

#[tauri::command]
pub async fn merge_folders(
    state: State<'_, AppState>,
    sources: Vec<String>,
    into: String,
    drop: Vec<String>,
) -> Result<(), IpcError> {
    state.service().merge_folders(&sources, &into, &drop)
}

/// Keeps a folder in the file of a sync target, or on this device only with no target.
#[tauri::command]
pub async fn place_folder(
    state: State<'_, AppState>,
    id: String,
    target: Option<String>,
) -> Result<(), IpcError> {
    state.service().place_folder(&id, target.as_deref())
}

#[tauri::command]
pub async fn sync_moves(
    state: State<'_, AppState>,
    entry_ids: Vec<String>,
    folder_id: Option<String>,
) -> Result<Vec<SyncMoveView>, IpcError> {
    state.service().sync_moves(&entry_ids, folder_id.as_deref())
}

#[tauri::command]
pub async fn put_entry_in_folder(
    state: State<'_, AppState>,
    entry_id: String,
    folder_id: Option<String>,
) -> Result<(), IpcError> {
    state
        .service()
        .put_entry_in_folder(&entry_id, folder_id.as_deref())
}

#[tauri::command]
pub async fn move_folder(
    state: State<'_, AppState>,
    id: String,
    position: u32,
) -> Result<(), IpcError> {
    let position =
        usize::try_from(position).map_err(|_| IpcError::new(IpcErrorCode::InvalidInput))?;
    state.service().move_folder(&id, position)
}

#[tauri::command]
pub async fn move_entry(
    state: State<'_, AppState>,
    id: String,
    position: u32,
) -> Result<(), IpcError> {
    let position =
        usize::try_from(position).map_err(|_| IpcError::new(IpcErrorCode::InvalidInput))?;
    state.service().move_entry(&id, position)
}

#[tauri::command]
pub async fn advance_counter(state: State<'_, AppState>, id: String) -> Result<(), IpcError> {
    state.service().advance_counter(&id)
}

#[tauri::command]
pub async fn reveal_secret(
    state: State<'_, AppState>,
    id: String,
    password: String,
) -> Result<RevealedSecret, IpcError> {
    let password = Zeroizing::new(password);
    state.service().reveal_secret(&id, &password)
}

#[tauri::command]
pub async fn change_password(
    state: State<'_, AppState>,
    current: String,
    replacement: String,
) -> Result<PasswordChangeView, IpcError> {
    let current = Zeroizing::new(current);
    let replacement = Zeroizing::new(replacement);
    let kdf = tuned_kdf_params();
    state.service().change_password(&current, &replacement, kdf)
}

#[tauri::command]
pub async fn draft_from_link(
    state: State<'_, AppState>,
    text: String,
) -> Result<Vec<DraftView>, IpcError> {
    let text = Zeroizing::new(text);
    state.service().draft_from_link(&text)
}

/// `image` is the file's bytes as base64 (raw IPC bodies are not available on Android).
#[tauri::command]
pub async fn draft_from_image(
    state: State<'_, AppState>,
    image: String,
) -> Result<Vec<DraftView>, IpcError> {
    let image = Zeroizing::new(image);
    state.service().draft_from_image(&image)
}

#[tauri::command]
pub async fn add_draft(
    state: State<'_, AppState>,
    id: u32,
    edits: DraftEditsRequest,
) -> Result<String, IpcError> {
    state.service().add_draft(id, edits)
}

#[tauri::command]
pub async fn check_duplicate(
    state: State<'_, AppState>,
    request: NewEntryRequest,
) -> Result<Option<DuplicateView>, IpcError> {
    state.service().check_duplicate(request)
}

#[tauri::command]
pub async fn check_draft_duplicate(
    state: State<'_, AppState>,
    id: u32,
    edits: DraftEditsRequest,
) -> Result<Option<DuplicateView>, IpcError> {
    state.service().check_draft_duplicate(id, edits)
}

#[tauri::command]
pub async fn discard_drafts(state: State<'_, AppState>) -> Result<(), IpcError> {
    state.service().discard_drafts();
    Ok(())
}

#[tauri::command]
pub async fn list_import_formats(
    state: State<'_, AppState>,
) -> Result<Vec<ImportFormatView>, IpcError> {
    Ok(state.service().import_formats())
}

/// `file` is the file's bytes as base64: a text export or a ZIP archive, which needs `password`.
/// Nothing in the vault changes until `import_apply`.
#[tauri::command]
pub async fn import_preview(
    state: State<'_, AppState>,
    format: String,
    file: String,
    password: Option<String>,
) -> Result<ImportPreview, IpcError> {
    let password = Zeroizing::new(password.unwrap_or_default());
    let file = Zeroizing::new(file);
    let bytes = Zeroizing::new(decode_base64_file(&file)?);
    state.service().import_preview(&format, &bytes, &password)
}

/// Reads an export file (ADR-0052): `file` is its bytes as base64 and `password` the one chosen
/// at export. Nothing in the vault changes until `import_apply`.
#[tauri::command]
pub async fn import_export_preview(
    state: State<'_, AppState>,
    file: String,
    password: String,
) -> Result<ImportPreview, IpcError> {
    let password = Zeroizing::new(password);
    let file = Zeroizing::new(file);
    let bytes = Zeroizing::new(decode_base64_file(&file)?);
    state.service().import_export_preview(&bytes, &password)
}

#[tauri::command]
pub async fn import_apply(
    state: State<'_, AppState>,
    choices: Vec<ImportChoice>,
    syncs: Vec<ImportSyncChoice>,
) -> Result<ImportResult, IpcError> {
    state.service().import_apply(choices, syncs)
}

#[tauri::command]
pub async fn import_discard(state: State<'_, AppState>) -> Result<(), IpcError> {
    state.service().import_discard();
    Ok(())
}

/// Exports the vault to a file the person chooses (ADR-0052). The device password is asked
/// again; `export_password` seals the file. `None` when the dialog was cancelled; the returned
/// name is only for display.
#[tauri::command]
pub async fn export_vault(
    window: tauri::Window,
    state: State<'_, AppState>,
    device_password: String,
    export_password: String,
    folders: bool,
    sync: bool,
) -> Result<Option<String>, IpcError> {
    let (device_password, export_password) = (
        Zeroizing::new(device_password),
        Zeroizing::new(export_password),
    );
    let kdf = tuned_kdf_params();
    // Written before the dialog opens: a wrong password fails fast, the service is not held
    // while the dialog is open, and cancelling only drops the bytes.
    let bytes = Zeroizing::new(state.service().export_vault(
        &device_password,
        &export_password,
        folders,
        sync,
        kdf,
    )?);
    export_dialog::save(&window, &bytes).await
}

#[tauri::command]
pub async fn sync_status(state: State<'_, AppState>) -> Result<SyncStatusView, IpcError> {
    state.service().sync_status()
}

/// Opens the file dialog and keeps what was picked; the returned path is only for display.
#[tauri::command]
pub async fn choose_sync_file(
    window: tauri::Window,
    state: State<'_, AppState>,
    purpose: SyncFilePurpose,
) -> Result<Option<String>, IpcError> {
    state.service().require_unlocked()?;
    // The service is not held while the dialog is open: locking must stay possible.
    let Some(file) = sync_dialog::pick(&window, purpose).await else {
        return Ok(None);
    };
    let shown = state.service().sync_file_chosen(file)?;
    Ok(Some(shown))
}

/// For an import of an export file: opens the file dialog for a sync target whose own place
/// cannot be reached here, and keeps what was picked for the import (ADR-0052). The returned
/// name is only for display; the file is checked to be this sync's when the import is applied.
#[tauri::command]
pub async fn choose_import_sync_file(
    window: tauri::Window,
    state: State<'_, AppState>,
    sync_id: String,
    purpose: SyncFilePurpose,
) -> Result<Option<String>, IpcError> {
    state.service().require_unlocked()?;
    // The service is not held while the dialog is open: locking must stay possible.
    let Some(file) = sync_dialog::pick(&window, purpose).await else {
        return Ok(None);
    };
    let shown = state.service().import_sync_file_chosen(&sync_id, file)?;
    Ok(Some(shown))
}

#[tauri::command]
pub async fn sync_begin_turn_on(
    state: State<'_, AppState>,
    name: String,
    sync_password: String,
) -> Result<RevealedSyncSecret, IpcError> {
    let sync_password = Zeroizing::new(sync_password);
    let kdf = tuned_kdf_params();
    state
        .service()
        .sync_begin_turn_on(&name, &sync_password, kdf)
}

#[tauri::command]
pub async fn sync_secret_from_image(
    state: State<'_, AppState>,
    image: String,
) -> Result<String, IpcError> {
    let image = Zeroizing::new(image);
    state.service().sync_secret_from_image(&image)
}

#[tauri::command]
pub async fn sync_finish_turn_on(state: State<'_, AppState>) -> Result<(), IpcError> {
    state.service().sync_finish_turn_on()
}

#[tauri::command]
pub async fn sync_preview_join(
    state: State<'_, AppState>,
    secret: String,
    sync_password: String,
) -> Result<SyncJoinPreview, IpcError> {
    let (secret, sync_password) = (Zeroizing::new(secret), Zeroizing::new(sync_password));
    state.service().sync_preview_join(&secret, &sync_password)
}

#[tauri::command]
pub async fn sync_finish_join(state: State<'_, AppState>) -> Result<(), IpcError> {
    state.service().sync_finish_join()
}

#[tauri::command]
pub async fn sync_cancel(state: State<'_, AppState>) -> Result<(), IpcError> {
    state.service().sync_cancel();
    Ok(())
}

#[tauri::command]
pub async fn sync_now(state: State<'_, AppState>) -> Result<SyncRoundView, IpcError> {
    sync_service::sync_now(&*state)
}

#[tauri::command]
pub async fn device_code(app: tauri::AppHandle) -> Option<String> {
    crate::device_code::read(&app)
}

#[tauri::command]
pub async fn sync_look(state: State<'_, AppState>, target: String) -> Result<bool, IpcError> {
    sync_service::sync_look(&*state, &target)
}

#[tauri::command]
pub async fn sync_reveal_secret(
    state: State<'_, AppState>,
    target: String,
    device_password: String,
) -> Result<RevealedSyncSecret, IpcError> {
    let device_password = Zeroizing::new(device_password);
    state
        .service()
        .sync_reveal_secret(&target, &device_password)
}

#[tauri::command]
pub async fn sync_turn_off(
    state: State<'_, AppState>,
    target: String,
    device_password: String,
    keep_records: bool,
) -> Result<(), IpcError> {
    let device_password = Zeroizing::new(device_password);
    state
        .service()
        .sync_turn_off(&target, &device_password, keep_records)
}

#[tauri::command]
pub async fn sync_rename(
    state: State<'_, AppState>,
    target: String,
    name: String,
) -> Result<SyncRoundView, IpcError> {
    sync_service::sync_rename(&*state, &target, &name)
}

#[tauri::command]
pub async fn set_auto_sync(
    state: State<'_, AppState>,
    enabled: bool,
    interval_minutes: u32,
) -> Result<(), IpcError> {
    state.service().set_auto_sync(enabled, interval_minutes)
}

#[tauri::command]
pub async fn sync_warnings_seen(state: State<'_, AppState>) -> Result<(), IpcError> {
    state.service().sync_warnings_seen();
    Ok(())
}

#[tauri::command]
pub async fn sync_target_now(
    state: State<'_, AppState>,
    target: String,
) -> Result<SyncRoundView, IpcError> {
    sync_service::sync_target_now(&*state, &target)
}

#[tauri::command]
pub async fn sync_change_password(
    state: State<'_, AppState>,
    target: String,
    device_password: String,
    new_password: String,
) -> Result<SyncRoundView, IpcError> {
    let device_password = Zeroizing::new(device_password);
    let new_password = Zeroizing::new(new_password);
    sync_service::sync_change_password(
        &*state,
        &target,
        &device_password,
        &new_password,
        tuned_kdf_params(),
    )
}

#[tauri::command]
pub async fn sync_reconnect(
    state: State<'_, AppState>,
    target: String,
    device_password: String,
) -> Result<(), IpcError> {
    let device_password = Zeroizing::new(device_password);
    sync_service::sync_reconnect(&*state, &target, &device_password)
}

#[tauri::command]
pub async fn sync_file_fingerprint(
    state: State<'_, AppState>,
    target: String,
) -> Result<FileFingerprintView, IpcError> {
    sync_service::sync_file_fingerprint(&*state, &target)
}

#[tauri::command]
pub async fn sync_chosen_fingerprint(
    state: State<'_, AppState>,
) -> Result<FileFingerprintView, IpcError> {
    sync_service::sync_chosen_fingerprint(&*state)
}

#[tauri::command]
pub async fn sync_open_keeper(state: State<'_, AppState>, target: String) -> Result<(), IpcError> {
    state.service().sync_open_keeper(&target)
}

#[tauri::command]
pub async fn sync_set_default(state: State<'_, AppState>, target: String) -> Result<(), IpcError> {
    state.service().sync_set_default(&target)
}
