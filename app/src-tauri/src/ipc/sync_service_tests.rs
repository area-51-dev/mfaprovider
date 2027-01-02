use std::fs;
use std::path::{Path, PathBuf};

use mfa_core::vault::{KdfParams, MemoryStorage};
use tempfile::TempDir;

use super::error::IpcErrorCode;
use super::service::test_support::{
    CountingRng, TestClock, TestService, password, totp_request, unlocked,
};

/// A service held for the whole call, standing in for the app's locked one.
struct Held<'a>(std::cell::RefCell<&'a mut TestService>);

impl super::sync_service::ServiceAccess<MemoryStorage, TestClock, CountingRng> for Held<'_> {
    fn with<T>(&self, action: impl FnOnce(&mut TestService) -> T) -> T {
        action(&mut self.0.borrow_mut())
    }
}

fn sync_now(
    service: &mut TestService,
) -> Result<super::dto::SyncRoundView, super::error::IpcError> {
    super::sync_service::sync_now(&Held(std::cell::RefCell::new(service)))
}

fn sync_look(service: &mut TestService, target: &str) -> Result<bool, super::error::IpcError> {
    super::sync_service::sync_look(&Held(std::cell::RefCell::new(service)), target)
}

const SYNC_PASSWORD: &str = "violet harbor cactus ledger";

struct Device {
    service: TestService,
    clock: TestClock,
    _vault: MemoryStorage,
}

fn device() -> Device {
    let (service, vault, clock) = unlocked();
    Device {
        service,
        clock,
        _vault: vault,
    }
}

/// A device whose keys differ from those of every [`device`], as another person's would.
fn device_with_other_keys() -> Device {
    let (storage, clock) = (
        MemoryStorage::new(),
        TestClock(std::rc::Rc::new(std::cell::Cell::new(0))),
    );
    let mut service = TestService::new(storage.clone(), clock.clone(), CountingRng(9));
    service
        .create_vault(password(), KdfParams::MINIMUM)
        .unwrap();
    Device {
        service,
        clock,
        _vault: storage,
    }
}

fn cloud() -> (TempDir, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("vault.mfasync");
    (folder, path)
}

/// Turns sync on at `path` and returns the secret as text.
fn turn_on(device: &mut Device, path: &Path) -> String {
    turn_on_named(device, path, "Sync")
}

fn turn_on_named(device: &mut Device, path: &Path, name: &str) -> String {
    device.service.sync_file_chosen(path.to_path_buf()).unwrap();
    let shown = device
        .service
        .sync_begin_turn_on(name, SYNC_PASSWORD, KdfParams::MINIMUM)
        .unwrap();
    device.service.sync_finish_turn_on().unwrap();
    shown.sync_secret_text
}

fn join(device: &mut Device, path: &Path, secret: &str) {
    device.service.sync_file_chosen(path.to_path_buf()).unwrap();
    device
        .service
        .sync_preview_join(secret, SYNC_PASSWORD)
        .unwrap();
    device.service.sync_finish_join().unwrap();
}

/// The first target's id, as the page names it.
fn first_target(device: &mut Device) -> String {
    device.service.sync_status().unwrap().targets[0].id.clone()
}

fn code<T: std::fmt::Debug>(result: Result<T, super::error::IpcError>) -> IpcErrorCode {
    result.unwrap_err().code
}

#[test]
fn an_account_travels_from_one_device_to_the_other() {
    let (_folder, path) = cloud();
    let (mut first, mut second) = (device(), device());
    let secret = turn_on(&mut first, &path);
    join(&mut second, &path, &secret);

    first.service.add_entry(totp_request("new")).unwrap();
    assert!(sync_now(&mut first.service).unwrap().wrote);
    assert!(sync_now(&mut second.service).unwrap().local_changed);

    assert_eq!(second.service.list_entries().unwrap().len(), 1);
    let status = second.service.sync_status().unwrap();
    assert!(status.enabled);
    assert_eq!(status.location, Some(path.display().to_string()));
}

#[test]
fn nothing_is_written_or_turned_on_until_the_secret_has_been_shown_and_confirmed() {
    let (_folder, path) = cloud();
    let mut first = device();
    first.service.sync_file_chosen(path.clone()).unwrap();

    let shown = first
        .service
        .sync_begin_turn_on("Sync", SYNC_PASSWORD, KdfParams::MINIMUM)
        .unwrap();

    assert!(shown.qr_svg.unwrap().contains("<svg"));
    assert!(!path.exists());
    assert!(!first.service.sync_status().unwrap().enabled);
}

#[test]
fn turning_sync_on_never_overwrites_a_file() {
    let (_folder, path) = cloud();
    fs::write(&path, b"somebody's file").unwrap();
    let mut first = device();
    first.service.sync_file_chosen(path.clone()).unwrap();

    let refused = first
        .service
        .sync_begin_turn_on("Sync", SYNC_PASSWORD, KdfParams::MINIMUM);

    assert_eq!(code(refused), IpcErrorCode::SyncFileExists);
    assert_eq!(fs::read(&path).unwrap(), b"somebody's file");
}

#[test]
fn a_file_that_appears_before_confirming_is_not_overwritten_either() {
    let (_folder, path) = cloud();
    let mut first = device();
    first.service.sync_file_chosen(path.clone()).unwrap();
    first
        .service
        .sync_begin_turn_on("Sync", SYNC_PASSWORD, KdfParams::MINIMUM)
        .unwrap();
    fs::write(&path, b"appeared meanwhile").unwrap();

    assert_eq!(
        code(first.service.sync_finish_turn_on()),
        IpcErrorCode::SyncFileExists
    );
    assert_eq!(fs::read(&path).unwrap(), b"appeared meanwhile");
    assert!(!first.service.sync_status().unwrap().enabled);
}

#[test]
fn nothing_can_be_set_up_before_a_file_is_chosen() {
    let mut first = device();
    let refused = first
        .service
        .sync_begin_turn_on("Sync", SYNC_PASSWORD, KdfParams::MINIMUM);
    assert_eq!(code(refused), IpcErrorCode::InvalidInput);
}

#[test]
fn a_weak_sync_password_is_refused() {
    let (_folder, path) = cloud();
    let mut first = device();
    first.service.sync_file_chosen(path).unwrap();
    let refused = first
        .service
        .sync_begin_turn_on("Sync", "passwordpassword", KdfParams::MINIMUM);
    assert_eq!(code(refused), IpcErrorCode::WeakPassword);
}

#[test]
fn joining_previews_first_and_changes_nothing_until_confirmed() {
    let (_folder, path) = cloud();
    let (mut first, mut second) = (device(), device());
    first.service.add_entry(totp_request("theirs")).unwrap();
    let secret = turn_on(&mut first, &path);
    second.service.sync_file_chosen(path.clone()).unwrap();

    let preview = second
        .service
        .sync_preview_join(&secret, SYNC_PASSWORD)
        .unwrap();

    assert_eq!(preview.added, 1);
    assert!(second.service.list_entries().unwrap().is_empty());
    assert!(!second.service.sync_status().unwrap().enabled);
}

#[test]
fn joining_says_what_is_wrong() {
    let (_folder, path) = cloud();
    let (mut first, mut second) = (device(), device());
    let secret = turn_on(&mut first, &path);

    second.service.sync_file_chosen(path.clone()).unwrap();
    assert_eq!(
        code(
            second
                .service
                .sync_preview_join(&secret, "not the sync password")
        ),
        IpcErrorCode::SyncCannotOpen
    );
    assert_eq!(
        code(second.service.sync_preview_join("mistyped", SYNC_PASSWORD)),
        IpcErrorCode::InvalidInput
    );
    fs::write(&path, b"not a sync file").unwrap();
    assert_eq!(
        code(second.service.sync_preview_join(&secret, SYNC_PASSWORD)),
        IpcErrorCode::SyncFileDamaged
    );
    fs::remove_file(&path).unwrap();
    assert_eq!(
        code(second.service.sync_preview_join(&secret, SYNC_PASSWORD)),
        IpcErrorCode::SyncFileMissing
    );
}

#[test]
fn a_missing_file_is_reported_and_not_recreated() {
    let (_folder, path) = cloud();
    let mut first = device();
    turn_on(&mut first, &path);
    fs::remove_file(&path).unwrap();

    assert_eq!(
        code(sync_now(&mut first.service)),
        IpcErrorCode::SyncFileMissing
    );
    assert!(!path.exists());
}

#[test]
fn the_secret_and_turning_off_need_the_device_password() {
    let (_folder, path) = cloud();
    let mut first = device();
    let secret = turn_on(&mut first, &path);
    let target = first_target(&mut first);

    assert_eq!(
        code(first.service.sync_reveal_secret(&target, "not it")),
        IpcErrorCode::WrongPassword
    );
    assert_eq!(
        first
            .service
            .sync_reveal_secret(&target, password())
            .unwrap()
            .sync_secret_text,
        secret
    );
    assert_eq!(
        code(first.service.sync_turn_off(&target, "not it", true)),
        IpcErrorCode::WrongPassword
    );
    first
        .service
        .sync_turn_off(&target, password(), true)
        .unwrap();
    assert!(!first.service.sync_status().unwrap().enabled);
    assert!(path.exists());
}

#[test]
fn locking_by_any_route_drops_what_was_pending_and_the_chosen_file() {
    let routes: [fn(&mut Device); 2] = [
        |device| device.service.lock(),
        |device| {
            device.clock.advance_secs(3600);
            device.service.tick();
        },
    ];
    for lock in routes {
        let (_folder, path) = cloud();
        let mut first = device();
        first.service.sync_file_chosen(path.clone()).unwrap();
        first
            .service
            .sync_begin_turn_on("Sync", SYNC_PASSWORD, KdfParams::MINIMUM)
            .unwrap();

        lock(&mut first);
        assert_eq!(code(first.service.sync_status()), IpcErrorCode::Locked);
        first.service.unlock(password()).unwrap();

        assert_eq!(
            code(first.service.sync_finish_turn_on()),
            IpcErrorCode::InvalidInput
        );
        assert_eq!(
            code(
                first
                    .service
                    .sync_begin_turn_on("Sync", SYNC_PASSWORD, KdfParams::MINIMUM)
            ),
            IpcErrorCode::InvalidInput
        );
        assert!(!path.exists());
    }
}

#[test]
fn a_file_cannot_be_chosen_while_locked_and_cancelling_drops_what_was_pending() {
    let (_folder, path) = cloud();
    let mut first = device();
    first.service.sync_file_chosen(path.clone()).unwrap();
    first
        .service
        .sync_begin_turn_on("Sync", SYNC_PASSWORD, KdfParams::MINIMUM)
        .unwrap();
    first.service.sync_cancel();
    assert_eq!(
        code(first.service.sync_finish_turn_on()),
        IpcErrorCode::InvalidInput
    );
    first.service.lock();
    assert_eq!(
        code(first.service.sync_file_chosen(path)),
        IpcErrorCode::Locked
    );
}

/// The phone's documents, shared by two devices like a cloud folder. A document that the
/// system's "create" dialog has just made is empty.
#[derive(Clone, Default)]
struct SharedDocuments(
    std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, Vec<u8>>>>,
);

impl super::sync_file::DocumentAccess for SharedDocuments {
    fn read(&self, uri: &str, limit: usize) -> Result<Option<Vec<u8>>, mfa_sync::ProviderError> {
        let files = self.0.lock().unwrap();
        Ok(files
            .get(uri)
            .filter(|bytes| !bytes.is_empty())
            .map(|bytes| bytes.iter().copied().take(limit + 1).collect()))
    }

    fn write(&self, uri: &str, bytes: &[u8]) -> Result<(), mfa_sync::ProviderError> {
        self.0
            .lock()
            .unwrap()
            .insert(uri.to_owned(), bytes.to_vec());
        Ok(())
    }
}

#[test]
fn an_account_travels_between_two_devices_through_a_document() {
    let documents = SharedDocuments::default();
    let uri = "content://cloud/mfa-provider.mfasync".to_owned();
    documents.0.lock().unwrap().insert(uri.clone(), Vec::new());
    let (mut first, mut second) = (device(), device());
    first.service = first.service.with_documents(Box::new(documents.clone()));
    second.service = second.service.with_documents(Box::new(documents.clone()));

    first
        .service
        .sync_file_chosen(super::sync_file::SyncFile::Document(uri.clone()))
        .unwrap();
    let shown = first
        .service
        .sync_begin_turn_on("Sync", SYNC_PASSWORD, KdfParams::MINIMUM)
        .unwrap();
    first.service.sync_finish_turn_on().unwrap();
    second
        .service
        .sync_file_chosen(super::sync_file::SyncFile::Document(uri))
        .unwrap();
    second
        .service
        .sync_preview_join(&shown.sync_secret_text, SYNC_PASSWORD)
        .unwrap();
    second.service.sync_finish_join().unwrap();

    first.service.add_entry(totp_request("new")).unwrap();
    assert!(sync_now(&mut first.service).unwrap().wrote);
    assert!(sync_now(&mut second.service).unwrap().local_changed);

    assert_eq!(second.service.list_entries().unwrap().len(), 1);
    assert!(
        !second
            .service
            .sync_status()
            .unwrap()
            .location
            .unwrap()
            .contains("content:")
    );
}

fn folder_request(name: &str) -> super::folder_service::NewFolderRequest {
    super::folder_service::NewFolderRequest {
        name: name.into(),
        color: "blue".into(),
        icon: "briefcase".into(),
        icon_image_base64: None,
    }
}

/// A device with a private target and a work target, and the folder of its work accounts.
struct TwoTargets {
    device: Device,
    private: String,
    work: String,
    private_path: PathBuf,
    work_path: PathBuf,
    _folders: (TempDir, TempDir),
}

fn two_targets() -> TwoTargets {
    let ((private_folder, private_path), (work_folder, work_path)) = (cloud(), cloud());
    let mut device = device();
    turn_on(&mut device, &private_path);
    turn_on_named(&mut device, &work_path, "Work");
    let status = device.service.sync_status().unwrap();
    TwoTargets {
        private: status.targets[0].id.clone(),
        work: status.targets[1].id.clone(),
        device,
        private_path,
        work_path,
        _folders: (private_folder, work_folder),
    }
}

#[test]
fn a_file_on_a_computer_has_no_keeping_app_to_open() {
    let mut two = two_targets();
    let status = two.device.service.sync_status().unwrap();
    assert!(status.targets.iter().all(|target| target.kept_by.is_none()));
    let error = two.device.service.sync_open_keeper(&two.work).unwrap_err();
    assert_eq!(error.code, IpcErrorCode::Unsupported);
}

#[test]
fn several_targets_are_listed_with_the_first_as_the_default() {
    let mut two = two_targets();
    let status = two.device.service.sync_status().unwrap();
    assert!(status.enabled);
    assert_eq!(status.targets.len(), 2);
    assert!(status.targets[0].is_default && !status.targets[1].is_default);
    assert_eq!(
        status.targets[1].location,
        two.work_path.display().to_string()
    );
    assert_eq!(
        status.location,
        Some(two.private_path.display().to_string())
    );
    rename(&mut two.device.service, &two.work, "Employer").unwrap();
    assert_eq!(
        two.device.service.sync_status().unwrap().targets[1].name,
        "Employer"
    );
}

fn rename(
    service: &mut TestService,
    target: &str,
    name: &str,
) -> Result<super::dto::SyncRoundView, super::error::IpcError> {
    super::sync_service::sync_rename(&Held(std::cell::RefCell::new(service)), target, name)
}

#[test]
fn a_rename_is_written_to_the_file_and_a_name_in_use_here_is_refused() {
    let mut two = two_targets();
    rename(&mut two.device.service, &two.work, "Employer").unwrap();
    two.device
        .service
        .sync_file_chosen(two.work_path.clone())
        .unwrap();
    let seen = super::sync_service::sync_chosen_fingerprint(&Held(std::cell::RefCell::new(
        &mut two.device.service,
    )))
    .unwrap();
    assert_eq!(seen.name.as_deref(), Some("Employer"));
    assert_eq!(
        code(rename(&mut two.device.service, &two.work, "sync")),
        IpcErrorCode::SyncNameTaken
    );
    let (_folder, fresh) = cloud();
    two.device.service.sync_file_chosen(fresh).unwrap();
    assert_eq!(
        code(
            two.device
                .service
                .sync_begin_turn_on("SYNC", SYNC_PASSWORD, KdfParams::MINIMUM)
        ),
        IpcErrorCode::SyncNameTaken
    );
}

#[test]
fn a_folder_is_kept_in_the_target_it_is_placed_in_and_shows_it() {
    let mut two = two_targets();
    let folder = two
        .device
        .service
        .add_folder(folder_request("Work"))
        .unwrap();
    let shown = |device: &mut Device| {
        device.service.list_folders().unwrap()[0]
            .sync_target
            .clone()
    };
    assert_eq!(shown(&mut two.device), Some(two.private.clone()));

    two.device
        .service
        .place_folder(&folder, Some(&two.work))
        .unwrap();
    assert_eq!(shown(&mut two.device), Some(two.work.clone()));
    let moved = two.device.service.list_folders().unwrap()[0].id.clone();
    two.device.service.place_folder(&moved, None).unwrap();
    assert_eq!(shown(&mut two.device), None);
}

#[test]
fn a_target_that_cannot_be_reached_does_not_stop_the_others() {
    let mut two = two_targets();
    two.device.service.add_entry(totp_request("loose")).unwrap();
    fs::remove_file(&two.work_path).unwrap();

    let round = sync_now(&mut two.device.service).unwrap();

    assert!(round.wrote);
    assert_eq!(round.failed.len(), 1);
    assert_eq!(round.failed[0].target, two.work);
    assert_eq!(round.failed[0].code, IpcErrorCode::SyncFileMissing);
    assert!(fs::metadata(&two.private_path).unwrap().len() > 0);
}

#[test]
fn when_every_target_fails_the_first_error_is_returned() {
    let mut two = two_targets();
    fs::remove_file(&two.work_path).unwrap();
    fs::remove_file(&two.private_path).unwrap();
    assert_eq!(
        code(sync_now(&mut two.device.service)),
        IpcErrorCode::SyncFileMissing
    );
}

#[test]
fn syncing_with_no_target_says_sync_is_not_set_up() {
    let mut first = device();
    assert_eq!(
        code(sync_now(&mut first.service)),
        IpcErrorCode::SyncNotSetUp
    );
}

#[test]
fn turning_a_target_off_keeps_or_removes_its_accounts_as_asked() {
    for keep in [true, false] {
        let mut two = two_targets();
        let folder = two
            .device
            .service
            .add_folder(folder_request("Work"))
            .unwrap();
        two.device
            .service
            .place_folder(&folder, Some(&two.work))
            .unwrap();
        let in_work = two.device.service.list_folders().unwrap()[0].id.clone();
        two.device
            .service
            .add_entry(totp_request("inside"))
            .unwrap();
        let entry = two.device.service.list_entries().unwrap()[0].id.clone();
        two.device
            .service
            .put_entry_in_folder(&entry, Some(&in_work))
            .unwrap();
        two.device
            .service
            .sync_turn_off(&two.work, password(), keep)
            .unwrap();
        let remaining = two.device.service.list_entries().unwrap().len();
        assert_eq!(remaining, usize::from(keep));
        assert_eq!(two.device.service.sync_status().unwrap().targets.len(), 1);
    }
}

#[test]
fn a_move_to_another_sync_is_named_before_it_happens() {
    let mut two = two_targets();
    let service = &mut two.device.service;
    let folder = service.add_folder(folder_request("Job")).unwrap();
    service.place_folder(&folder, Some(&two.work)).unwrap();
    let job = service.list_folders().unwrap()[0].id.clone();
    let account = service.add_entry(totp_request("me")).unwrap();

    let moves = service
        .sync_moves(std::slice::from_ref(&account), Some(&job))
        .unwrap();

    assert_eq!(moves.len(), 1);
    assert_eq!(moves[0].to.as_deref(), Some("Work"));
    assert!(moves[0].from.is_some());
    assert!(service.sync_moves(&[account], None).unwrap().is_empty());
}

#[test]
fn the_default_can_be_changed() {
    let mut two = two_targets();
    two.device.service.sync_set_default(&two.work).unwrap();
    let status = two.device.service.sync_status().unwrap();
    assert_eq!(status.targets[0].id, two.work);
    assert!(status.targets[0].is_default);
}

#[test]
fn a_made_up_target_is_refused() {
    let mut two = two_targets();
    for bad in [
        "",
        "zz",
        "not hex at all, but thirty-two long!",
        &"0".repeat(32),
    ] {
        assert!(rename(&mut two.device.service, bad, "x").is_err(), "{bad}");
    }
}

mod automatic {
    use super::*;

    #[test]
    fn nothing_is_due_without_sync_or_while_locked() {
        let mut device = device();
        assert!(!device.service.auto_sync_due(), "sync is off");
        let (_folder, path) = cloud();
        turn_on(&mut device, &path);
        device.service.lock();
        assert!(!device.service.auto_sync_due(), "locked");
    }

    #[test]
    fn a_round_is_due_after_unlocking_and_only_one_at_a_time() {
        let (_folder, path) = cloud();
        let mut device = device();
        turn_on(&mut device, &path);
        device.service.lock();
        device.service.auto_sync_due();
        device.service.unlock(password()).unwrap();

        assert!(device.service.auto_sync_due());
        assert!(!device.service.auto_sync_due(), "it is running");
        device.service.auto_sync_stopped();
    }

    #[test]
    fn an_edit_is_synced_a_few_seconds_later_and_the_sync_screen_says_so() {
        let (_folder, path) = cloud();
        let mut device = device();
        turn_on(&mut device, &path);
        assert!(device.service.auto_sync_due());
        sync_now(&mut device.service).unwrap();
        device.service.auto_sync_stopped();
        let status = device.service.sync_status().unwrap().auto;
        assert!(status.in_step && !status.needs_attention);
        assert!(status.last_good_ms.is_some());

        device.service.add_entry(totp_request("new")).unwrap();
        assert!(
            !device.service.auto_sync_due(),
            "not before the edits have settled"
        );
        assert!(device.service.sync_status().unwrap().auto.needs_attention);
        device.clock.advance_secs(6);
        assert!(device.service.auto_sync_due());
    }

    #[test]
    fn a_failing_round_is_a_quiet_problem_with_the_time_it_began() {
        let (_folder, path) = cloud();
        let mut device = device();
        turn_on(&mut device, &path);
        fs::remove_file(&path).unwrap();
        device.service.auto_sync_due();
        assert!(sync_now(&mut device.service).is_err());
        device.service.auto_sync_stopped();
        device.clock.advance_secs(30);
        assert!(sync_now(&mut device.service).is_err());

        let auto = device.service.sync_status().unwrap().auto;
        let problem = auto.problem.unwrap();
        assert_eq!(problem.code, IpcErrorCode::SyncFileMissing);
        assert_eq!(auto.last_good_ms, None);
        assert!(auto.needs_attention);
        assert!(
            problem.since_ms < 1_700_000_030_000,
            "since the first failure"
        );
    }

    #[test]
    fn a_failure_is_waited_out_before_the_next_try() {
        let (_folder, path) = cloud();
        let mut device = device();
        turn_on(&mut device, &path);
        fs::remove_file(&path).unwrap();
        device.service.auto_sync_due();
        sync_now(&mut device.service).unwrap_err();
        device.service.auto_sync_stopped();

        device.clock.advance_secs(59);
        assert!(!device.service.auto_sync_due());
        device.clock.advance_secs(2);
        assert!(device.service.auto_sync_due());
    }

    #[test]
    fn switching_it_off_stops_rounds_shows_the_icon_and_is_remembered_per_device() {
        let (_folder, path) = cloud();
        let mut device = device();
        turn_on(&mut device, &path);
        sync_now(&mut device.service).unwrap();

        device.service.set_auto_sync(false, 15).unwrap();
        assert!(!device.service.auto_sync_due());
        let auto = device.service.sync_status().unwrap().auto;
        assert!(!auto.enabled && auto.needs_attention);
        assert_eq!(auto.interval_minutes, 15);
    }

    #[test]
    fn only_the_offered_intervals_are_accepted() {
        let mut device = device();
        assert_eq!(
            code(device.service.set_auto_sync(true, 7)),
            IpcErrorCode::InvalidInput
        );
    }

    #[test]
    fn warnings_stay_until_they_are_seen() {
        let (_folder, path) = cloud();
        let mut device = device();
        turn_on(&mut device, &path);
        let result = Ok(super::super::dto::SyncRoundView {
            wrote: false,
            local_changed: false,
            older_than_seen: true,
            old_password_returned: false,
            renamed: None,
            name_clash: None,
            failed: Vec::new(),
        });
        device.service.health.record(&result, 1);
        assert!(device.service.sync_status().unwrap().auto.older_than_seen);
        assert!(
            device.service.sync_status().unwrap().auto.needs_attention,
            "a warning alone shows the icon"
        );
        device.service.sync_warnings_seen();
        assert!(!device.service.sync_status().unwrap().auto.older_than_seen);
    }
}

#[test]
fn looking_sees_another_devices_change_and_changes_nothing_here() {
    let (_folder, path) = cloud();
    let (mut first, mut second) = (device(), device());
    let secret = turn_on(&mut first, &path);
    join(&mut second, &path, &secret);
    let target = first_target(&mut second);
    assert!(!sync_look(&mut second.service, &target).unwrap());

    first.clock.advance_secs(1);
    first.service.add_entry(totp_request("new")).unwrap();
    sync_now(&mut first.service).unwrap();
    let file_before = fs::read(&path).unwrap();

    assert!(sync_look(&mut second.service, &target).unwrap());
    assert_eq!(second.service.list_entries().unwrap().len(), 0);
    assert_eq!(fs::read(&path).unwrap(), file_before);

    sync_now(&mut second.service).unwrap();
    assert!(!sync_look(&mut second.service, &target).unwrap());
}

#[test]
fn looking_at_an_unreachable_file_is_an_error_not_a_change() {
    let (_folder, path) = cloud();
    let mut first = device();
    turn_on(&mut first, &path);
    let target = first_target(&mut first);
    fs::remove_file(&path).unwrap();

    assert!(sync_look(&mut first.service, &target).is_err());
}

#[test]
fn looking_needs_an_unlocked_vault_and_a_known_target() {
    let mut first = device();
    assert!(sync_look(&mut first.service, "zz").is_err());
}

#[test]
fn a_folder_moved_to_another_sync_is_dropped_by_a_device_that_joins_the_new_sync_first() {
    let ((_one, first_path), (_two, second_path)) = (cloud(), cloud());
    let (mut phone, mut computer) = (device(), device());
    let first_secret = turn_on(&mut phone, &first_path);
    let folder = phone.service.add_folder(folder_request("Work")).unwrap();
    let account = phone.service.add_entry(totp_request("me")).unwrap();
    phone
        .service
        .put_entry_in_folder(&account, Some(&folder))
        .unwrap();
    sync_now(&mut phone.service).unwrap();
    join(&mut computer, &first_path, &first_secret);
    sync_now(&mut computer.service).unwrap();
    assert_eq!(computer.service.list_folders().unwrap().len(), 1);

    let second_secret = turn_on_named(&mut phone, &second_path, "Second");
    let second = phone.service.sync_status().unwrap().targets[1].id.clone();
    phone.service.place_folder(&folder, Some(&second)).unwrap();
    sync_now(&mut phone.service).unwrap();

    join(&mut computer, &second_path, &second_secret);
    assert_eq!(computer.service.list_folders().unwrap().len(), 2);
    sync_now(&mut computer.service).unwrap();

    assert_eq!(computer.service.list_folders().unwrap().len(), 1);
    assert_eq!(computer.service.list_entries().unwrap().len(), 1);
}

fn sync_target_now(
    service: &mut TestService,
    target: &str,
) -> Result<super::dto::SyncRoundView, super::error::IpcError> {
    super::sync_service::sync_target_now(&Held(std::cell::RefCell::new(service)), target)
}

#[test]
fn syncing_one_target_notes_it_for_that_target_only() {
    let mut two = two_targets();
    sync_target_now(&mut two.device.service, &two.work).unwrap();

    let targets = two.device.service.sync_status().unwrap().targets;
    assert_eq!(targets[0].last_synced_ms, None);
    assert!(targets[1].last_synced_ms.is_some());
    assert!(targets[1].problem.is_none());
}

#[test]
fn a_target_that_cannot_be_synced_shows_its_own_problem_and_clears_it_when_it_works() {
    let mut two = two_targets();
    sync_target_now(&mut two.device.service, &two.work).unwrap();
    let saved = fs::read(&two.work_path).unwrap();
    fs::remove_file(&two.work_path).unwrap();

    assert!(sync_target_now(&mut two.device.service, &two.work).is_err());
    let targets = two.device.service.sync_status().unwrap().targets;
    assert!(targets[1].problem.is_some());
    assert!(targets[0].problem.is_none());

    fs::write(&two.work_path, saved).unwrap();
    sync_target_now(&mut two.device.service, &two.work).unwrap();
    assert!(
        two.device.service.sync_status().unwrap().targets[1]
            .problem
            .is_none()
    );
}

#[test]
fn a_failed_target_is_noted_in_the_history_with_a_reason_that_names_no_file() {
    let mut two = two_targets();
    fs::remove_file(&two.work_path).unwrap();

    assert!(sync_target_now(&mut two.device.service, &two.work).is_err());

    let events = two.device.service.history().unwrap();
    let failed = events.iter().find(|e| e.text.ends_with(" failed")).unwrap();
    assert_eq!(failed.kind, "sync");
    assert_eq!(failed.lines, ["The sync file was not found."]);
}

#[test]
fn a_round_is_noted_for_every_target_it_synced() {
    let mut two = two_targets();
    sync_now(&mut two.device.service).unwrap();

    let events = two.device.service.history().unwrap();
    let synced = events
        .iter()
        .filter(|e| e.text.starts_with("Synced "))
        .count();
    assert_eq!(synced, 2);
}

#[test]
fn a_full_round_notes_every_target() {
    let mut two = two_targets();
    sync_now(&mut two.device.service).unwrap();

    let targets = two.device.service.sync_status().unwrap().targets;
    assert!(targets.iter().all(|target| target.last_synced_ms.is_some()));
}

#[test]
fn a_made_up_target_cannot_be_synced() {
    let mut two = two_targets();
    assert_eq!(
        code(sync_target_now(&mut two.device.service, "nonsense")),
        IpcErrorCode::InvalidInput
    );
}

const NEW_SYNC_PASSWORD: &str = "amber orchard velvet lantern";

fn change_sync_password(
    service: &mut TestService,
    target: &str,
    device_password: &str,
    new_password: &str,
) -> Result<super::dto::SyncRoundView, super::error::IpcError> {
    super::sync_service::sync_change_password(
        &Held(std::cell::RefCell::new(service)),
        target,
        device_password,
        new_password,
        KdfParams::MINIMUM,
    )
}

#[test]
fn a_new_sync_password_locks_the_file_so_that_only_it_joins_a_device() {
    let (_folder, path) = cloud();
    let (mut first, mut second) = (device(), device());
    let secret = turn_on(&mut first, &path);
    let target = first_target(&mut first);

    assert!(
        change_sync_password(&mut first.service, &target, password(), NEW_SYNC_PASSWORD)
            .unwrap()
            .wrote
    );

    second.service.sync_file_chosen(path.clone()).unwrap();
    assert!(
        second
            .service
            .sync_preview_join(&secret, SYNC_PASSWORD)
            .is_err(),
        "the old password no longer opens the file"
    );
    second
        .service
        .sync_preview_join(&secret, NEW_SYNC_PASSWORD)
        .unwrap();
}

#[test]
fn devices_that_have_joined_carry_on_after_the_change() {
    let (_folder, path) = cloud();
    let (mut first, mut second) = (device(), device());
    let secret = turn_on(&mut first, &path);
    join(&mut second, &path, &secret);
    let target = first_target(&mut first);
    change_sync_password(&mut first.service, &target, password(), NEW_SYNC_PASSWORD).unwrap();

    second.service.add_entry(totp_request("after")).unwrap();
    sync_now(&mut second.service).unwrap();
    sync_now(&mut first.service).unwrap();

    assert_eq!(first.service.list_entries().unwrap().len(), 1);
}

#[test]
fn a_wrong_device_password_changes_nothing() {
    let (_folder, path) = cloud();
    let mut first = device();
    turn_on(&mut first, &path);
    let target = first_target(&mut first);
    let before = fs::read(&path).unwrap();

    assert_eq!(
        code(change_sync_password(
            &mut first.service,
            &target,
            "not it",
            NEW_SYNC_PASSWORD
        )),
        IpcErrorCode::WrongPassword
    );
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn a_short_or_weak_new_sync_password_changes_nothing() {
    let (_folder, path) = cloud();
    let mut first = device();
    turn_on(&mut first, &path);
    let target = first_target(&mut first);
    let before = fs::read(&path).unwrap();

    assert_eq!(
        code(change_sync_password(
            &mut first.service,
            &target,
            password(),
            "short"
        )),
        IpcErrorCode::InvalidInput
    );
    assert_eq!(
        code(change_sync_password(
            &mut first.service,
            &target,
            password(),
            "passwordpassword"
        )),
        IpcErrorCode::WeakPassword
    );
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn a_refused_change_is_not_noted_as_a_failed_sync() {
    let (_folder, path) = cloud();
    let mut first = device();
    turn_on(&mut first, &path);
    let target = first_target(&mut first);

    let _ = change_sync_password(&mut first.service, &target, "not it", NEW_SYNC_PASSWORD);

    let history = first.service.history().unwrap();
    assert!(history.iter().all(|event| !event.text.contains("failed")));
}

#[test]
fn changing_needs_a_known_target_and_an_unlocked_vault() {
    let (_folder, path) = cloud();
    let mut first = device();
    turn_on(&mut first, &path);
    let target = first_target(&mut first);

    assert_eq!(
        code(change_sync_password(
            &mut first.service,
            "made-up",
            password(),
            NEW_SYNC_PASSWORD
        )),
        IpcErrorCode::InvalidInput
    );
    first.service.lock();
    assert_eq!(
        code(change_sync_password(
            &mut first.service,
            &target,
            password(),
            NEW_SYNC_PASSWORD
        )),
        IpcErrorCode::Locked
    );
}

fn fingerprint_of_target(
    service: &mut TestService,
    target: &str,
) -> Result<super::dto::FileFingerprintView, super::error::IpcError> {
    super::sync_service::sync_file_fingerprint(&Held(std::cell::RefCell::new(service)), target)
}

fn fingerprint_of_chosen(
    service: &mut TestService,
) -> Result<super::dto::FileFingerprintView, super::error::IpcError> {
    super::sync_service::sync_chosen_fingerprint(&Held(std::cell::RefCell::new(service)))
}

#[test]
fn two_devices_with_the_same_file_show_the_same_fingerprint_and_size() {
    let (_folder, path) = cloud();
    let (mut first, mut second) = (device(), device());
    turn_on(&mut first, &path);
    let target = first_target(&mut first);

    let on_first = fingerprint_of_target(&mut first.service, &target).unwrap();
    second.service.sync_file_chosen(path.clone()).unwrap();
    let on_second = fingerprint_of_chosen(&mut second.service).unwrap();

    assert_eq!(on_first.fingerprint, on_second.fingerprint);
    assert_eq!(on_first.size_bytes, fs::metadata(&path).unwrap().len());
    assert_eq!(on_first.size_bytes, on_second.size_bytes);
    assert_eq!(on_first.fingerprint.len(), 9);
}

#[test]
fn a_changed_sync_password_shows_in_the_fingerprint_and_ordinary_syncs_do_not() {
    let (_folder, path) = cloud();
    let mut first = device();
    turn_on(&mut first, &path);
    let target = first_target(&mut first);
    let before = fingerprint_of_target(&mut first.service, &target).unwrap();

    first.service.add_entry(totp_request("new")).unwrap();
    sync_now(&mut first.service).unwrap();
    assert_eq!(
        fingerprint_of_target(&mut first.service, &target)
            .unwrap()
            .fingerprint,
        before.fingerprint
    );

    change_sync_password(&mut first.service, &target, password(), NEW_SYNC_PASSWORD).unwrap();
    assert_ne!(
        fingerprint_of_target(&mut first.service, &target)
            .unwrap()
            .fingerprint,
        before.fingerprint
    );
}

#[test]
fn the_fingerprint_says_when_there_is_no_file_or_it_is_no_sync_file() {
    let (_folder, path) = cloud();
    let mut first = device();
    turn_on(&mut first, &path);
    let target = first_target(&mut first);
    let mut second = device();

    fs::write(&path, b"somebody's notes").unwrap();
    assert_eq!(
        code(fingerprint_of_target(&mut first.service, &target)),
        IpcErrorCode::SyncFileDamaged
    );
    fs::remove_file(&path).unwrap();
    assert_eq!(
        code(fingerprint_of_target(&mut first.service, &target)),
        IpcErrorCode::SyncFileMissing
    );
    second.service.sync_file_chosen(path).unwrap();
    assert_eq!(
        code(fingerprint_of_chosen(&mut second.service)),
        IpcErrorCode::SyncFileMissing
    );
}

#[test]
fn the_fingerprint_needs_a_chosen_file_a_known_target_and_an_unlocked_vault() {
    let (_folder, path) = cloud();
    let mut first = device();
    turn_on(&mut first, &path);
    let target = first_target(&mut first);

    assert!(fingerprint_of_chosen(&mut first.service).is_err());
    assert_eq!(
        code(fingerprint_of_target(&mut first.service, "made-up")),
        IpcErrorCode::InvalidInput
    );
    first.service.lock();
    assert_eq!(
        code(fingerprint_of_target(&mut first.service, &target)),
        IpcErrorCode::Locked
    );
    assert_eq!(
        code(fingerprint_of_chosen(&mut first.service)),
        IpcErrorCode::Locked
    );
}

fn reconnect(
    service: &mut TestService,
    target: &str,
    device_password: &str,
) -> Result<(), super::error::IpcError> {
    super::sync_service::sync_reconnect(
        &Held(std::cell::RefCell::new(service)),
        target,
        device_password,
    )
}

/// The file of the sync, moved by hand to another name, as a cloud app can do.
fn renamed(folder: &TempDir, path: &Path) -> PathBuf {
    let restored = folder.path().join("restored.mfasync");
    fs::rename(path, &restored).unwrap();
    restored
}

#[test]
fn a_device_reconnects_to_the_file_after_it_was_renamed_and_syncs_again() {
    let (folder, path) = cloud();
    let mut first = device();
    turn_on(&mut first, &path);
    let target = first_target(&mut first);
    let restored = renamed(&folder, &path);
    assert!(sync_target_now(&mut first.service, &target).is_err());

    first.service.sync_file_chosen(restored).unwrap();
    reconnect(&mut first.service, &target, password()).unwrap();

    let status = first.service.sync_status().unwrap();
    assert!(status.targets[0].location.contains("restored"));
    assert!(status.targets[0].problem.is_none());
    assert!(sync_target_now(&mut first.service, &target).is_ok());
}

#[test]
fn reconnecting_asks_for_the_device_password_and_changes_nothing_without_it() {
    let (folder, path) = cloud();
    let mut first = device();
    turn_on(&mut first, &path);
    let target = first_target(&mut first);
    let restored = renamed(&folder, &path);
    first.service.sync_file_chosen(restored).unwrap();

    assert_eq!(
        code(reconnect(&mut first.service, &target, "not it")),
        IpcErrorCode::WrongPassword
    );

    let status = first.service.sync_status().unwrap();
    assert!(!status.targets[0].location.contains("restored"));
}

#[test]
fn reconnecting_to_the_file_of_another_sync_is_refused() {
    let (_folder, path) = cloud();
    let (other_folder, other_path) = cloud();
    let mut first = device();
    let mut stranger = device_with_other_keys();
    turn_on(&mut first, &path);
    turn_on(&mut stranger, &other_path);
    let target = first_target(&mut first);
    first.service.sync_file_chosen(other_path).unwrap();

    assert_eq!(
        code(reconnect(&mut first.service, &target, password())),
        IpcErrorCode::SyncOtherKey
    );
    drop(other_folder);
}

#[test]
fn reconnecting_needs_a_chosen_file_that_exists_a_known_target_and_an_unlocked_vault() {
    let (folder, path) = cloud();
    let mut first = device();
    turn_on(&mut first, &path);
    let target = first_target(&mut first);

    assert_eq!(
        code(reconnect(&mut first.service, &target, password())),
        IpcErrorCode::InvalidInput
    );
    first
        .service
        .sync_file_chosen(folder.path().join("nothing.mfasync"))
        .unwrap();
    assert_eq!(
        code(reconnect(&mut first.service, &target, password())),
        IpcErrorCode::SyncFileMissing
    );
    assert_eq!(
        code(reconnect(&mut first.service, "made-up", password())),
        IpcErrorCode::InvalidInput
    );
    first.service.lock();
    assert_eq!(
        code(reconnect(&mut first.service, &target, password())),
        IpcErrorCode::Locked
    );
}
