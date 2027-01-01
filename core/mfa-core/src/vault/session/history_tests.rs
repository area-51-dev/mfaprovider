//! The history the session keeps of what the person did (ADR-0043).

use super::super::folders::NewFolder;
use super::super::history::{Event, EventKind};
use super::super::model::Placement;
use super::super::storage::MemoryStorage;
use super::super::test_support::{CountingRng, FakeClock};
use super::*;
use crate::otp::Params;
use crate::secret::Secret;

type TestSession = VaultSession<MemoryStorage, FakeClock, CountingRng>;

const PASSWORD: &str = "correct horse battery staple";

fn session() -> (TestSession, MemoryStorage) {
    let (storage, clock) = (MemoryStorage::new(), FakeClock::new());
    let mut session = VaultSession::new(
        storage.clone(),
        clock,
        CountingRng(100),
        LockPolicy::default(),
    );
    session.create(PASSWORD, KdfParams::MINIMUM).unwrap();
    (session, storage)
}

fn registry() -> OtpRegistry {
    OtpRegistry::with_builtins()
}

fn totp(account: &str) -> NewEntry {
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

fn folder(name: &str) -> NewFolder {
    NewFolder {
        name: name.into(),
        color: "blue".into(),
        icon: "briefcase".into(),
        icon_image: None,
        parent: None,
    }
}

fn texts(session: &mut TestSession) -> Vec<String> {
    session
        .data()
        .unwrap()
        .history
        .events()
        .iter()
        .map(|event| event.text.clone())
        .collect()
}

fn last(session: &mut TestSession) -> Event {
    session
        .data()
        .unwrap()
        .history
        .events()
        .last()
        .unwrap()
        .clone()
}

#[test]
fn a_new_vault_has_an_empty_history() {
    let (mut session, _) = session();
    assert!(session.data().unwrap().history.is_empty());
}

#[test]
fn adding_an_account_is_noted_by_name_and_never_with_its_secret() {
    let (mut session, _) = session();
    session.add_entry(totp("me"), &registry()).unwrap();

    let event = last(&mut session);

    assert_eq!(event.text, "Added account Example · me");
    assert_eq!(event.kind, EventKind::Account);
    assert!(!format!("{event:?}").contains("12345678901234567890"));
}

#[test]
fn editing_and_deleting_an_account_are_noted_and_a_deleted_name_stays() {
    let (mut session, _) = session();
    let id = session.add_entry(totp("me"), &registry()).unwrap();
    let rename = EntryChanges {
        account: Some("renamed".into()),
        ..EntryChanges::default()
    };
    session.edit_entry(id, rename, &registry()).unwrap();
    session.delete_entry(id).unwrap();

    assert_eq!(
        texts(&mut session),
        [
            "Added account Example · me",
            "Edited account Example · renamed",
            "Deleted account Example · renamed",
        ]
    );
}

#[test]
fn an_import_is_noted_with_its_counts() {
    let (mut session, _) = session();
    let id = session.new_entry_id();
    session
        .import(vec![ImportOp::Add { id, new: totp("a") }], &registry())
        .unwrap();
    assert_eq!(
        last(&mut session).text,
        "Imported accounts: 1 added, 0 replaced"
    );
}

#[test]
fn folder_actions_are_noted_including_a_rename() {
    let (mut session, _) = session();
    let work = session.add_folder(folder("Work")).unwrap();
    let rename = FolderChanges {
        name: Some("Job".into()),
        ..FolderChanges::default()
    };
    session.edit_folder(work, rename).unwrap();
    session.delete_folder(work).unwrap();

    assert_eq!(
        texts(&mut session),
        [
            "Added folder Work",
            "Renamed folder Work to Job",
            "Deleted folder Job; its accounts stay",
        ]
    );
}

#[test]
fn putting_an_account_in_and_out_of_a_folder_is_noted() {
    let (mut session, _) = session();
    let work = session.add_folder(folder("Work")).unwrap();
    let id = session.add_entry(totp("me"), &registry()).unwrap();
    session.put_entry_in_folder(id, Some(work)).unwrap();
    session.put_entry_in_folder(id, None).unwrap();

    let all = texts(&mut session);
    assert_eq!(all[2], "Moved account Example · me into folder Work");
    assert_eq!(all[3], "Moved account Example · me out of its folder");
}

#[test]
fn merging_folders_is_noted() {
    let (mut session, _) = session();
    let (stays, goes) = (
        session.add_folder(folder("Work")).unwrap(),
        session.add_folder(folder("Work")).unwrap(),
    );
    session.merge_folders(&[goes], stays, &[]).unwrap();
    assert_eq!(last(&mut session).text, "Merged folder Work into Work");
}

#[test]
fn merging_a_group_of_folders_is_noted_with_a_count() {
    let (mut session, _) = session();
    let (stays, goes, also) = (
        session.add_folder(folder("Work")).unwrap(),
        session.add_folder(folder("Work")).unwrap(),
        session.add_folder(folder("Work")).unwrap(),
    );
    session.merge_folders(&[goes, also], stays, &[]).unwrap();
    assert_eq!(last(&mut session).text, "Merged 2 folders into Work");
}

#[test]
fn keeping_a_folder_on_this_device_only_is_noted() {
    let (mut session, _) = session();
    let work = session.add_folder(folder("Work")).unwrap();
    session.place_folder(work, Placement::Local).unwrap();
    assert_eq!(
        last(&mut session).text,
        "Moved folder Work to this device only"
    );
}

#[test]
fn reordering_leaves_no_trace_because_it_would_only_be_noise() {
    let (mut session, _) = session();
    let first = session.add_entry(totp("a"), &registry()).unwrap();
    session.add_entry(totp("b"), &registry()).unwrap();
    let before = session.data().unwrap().history.len();
    session.move_entry(first, 1).unwrap();
    assert_eq!(session.data().unwrap().history.len(), before);
}

#[test]
fn a_refused_change_leaves_no_event() {
    let (mut session, _) = session();
    let mut bad = totp("a");
    bad.otp_type = "no-such-type".into();
    assert!(session.add_entry(bad, &registry()).is_err());
    assert!(session.data().unwrap().history.is_empty());
}

#[test]
fn changing_the_password_is_noted_and_the_history_survives_a_restart() {
    let (mut session, storage) = session();
    session.add_entry(totp("me"), &registry()).unwrap();
    session
        .change_password(
            PASSWORD,
            "a much longer new password 123",
            KdfParams::MINIMUM,
        )
        .unwrap();
    session.lock();

    let mut again = VaultSession::new(
        storage,
        FakeClock::new(),
        CountingRng(7),
        LockPolicy::default(),
    );
    again.unlock("a much longer new password 123").unwrap();

    assert_eq!(
        texts(&mut again),
        ["Added account Example · me", "Changed the device password"]
    );
}
