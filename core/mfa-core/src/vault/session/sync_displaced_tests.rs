//! What a round takes away from this device is kept in the vault (ADR-0037).

use super::*;
use crate::vault::model::{DisplacedKind, DisplacedRecord};

const DAY_SECS: u64 = 24 * 60 * 60;

impl Device {
    fn rename(&mut self, id: EntryId, to: &str, clock: &FakeClock) {
        let now = i64::try_from(clock.unix_ms()).unwrap();
        self.session
            .edit(|data| {
                let entry = data.entries.iter_mut().find(|e| e.id == id).unwrap();
                to.clone_into(&mut entry.account);
                entry.updated_at = now;
            })
            .unwrap();
    }

    fn displaced(&mut self) -> Vec<(DisplacedKind, String)> {
        let data = self.session.data().unwrap();
        data.displaced
            .iter()
            .map(|displaced| match &displaced.record {
                DisplacedRecord::Account(entry) => (displaced.kind, entry.account.clone()),
                DisplacedRecord::Folder(folder) => (displaced.kind, folder.name.clone()),
            })
            .collect()
    }
}

/// Both devices rename "a"; the second one later, and syncs first.
fn renamed_on_both() -> (Pair, SyncStep) {
    let mut pair = pair();
    let id = pair.first.id_of("a");
    pair.clock.advance_secs(1);
    pair.first.rename(id, "mine", &pair.clock);
    pair.clock.advance_secs(1);
    pair.second.rename(id, "theirs", &pair.clock);
    pair.second.sync(&mut pair.cloud);
    let (_, step) = pair.first.sync(&mut pair.cloud);
    (pair, step)
}

#[test]
fn an_edit_replaced_by_a_newer_one_is_kept() {
    let (mut pair, step) = renamed_on_both();
    assert_eq!(step.displaced, 1);
    assert_eq!(
        pair.first.displaced(),
        [(DisplacedKind::Changed, "mine".to_owned())]
    );
}

#[test]
fn a_change_to_something_not_edited_here_is_just_taken() {
    let mut pair = pair();
    let id = pair.first.id_of("a");
    pair.clock.advance_secs(1);
    pair.second.rename(id, "theirs", &pair.clock);
    pair.second.sync(&mut pair.cloud);
    let (_, step) = pair.first.sync(&mut pair.cloud);
    assert_eq!(step.displaced, 0);
    assert_eq!(pair.first.displaced(), []);
}

#[test]
fn an_edit_already_sent_is_not_missed_when_another_device_builds_on_it() {
    let mut pair = pair();
    let id = pair.first.id_of("a");
    pair.clock.advance_secs(1);
    pair.first.rename(id, "mine", &pair.clock);
    pair.first.sync(&mut pair.cloud);
    pair.clock.advance_secs(1);
    pair.second.sync(&mut pair.cloud);
    pair.second.rename(id, "theirs", &pair.clock);
    pair.second.sync(&mut pair.cloud);
    assert_eq!(pair.first.sync(&mut pair.cloud).1.displaced, 0);
}

#[test]
fn an_edit_whose_write_never_happened_still_counts_as_not_sent() {
    let mut pair = pair();
    let id = pair.first.id_of("a");
    pair.clock.advance_secs(1);
    pair.first.rename(id, "mine", &pair.clock);
    let unwritten = pair.first.session.sync_only(&pair.cloud).unwrap();
    assert!(unwritten.upload.is_some());
    pair.clock.advance_secs(1);
    pair.second.rename(id, "theirs", &pair.clock);
    pair.second.sync(&mut pair.cloud);
    assert_eq!(pair.first.sync(&mut pair.cloud).1.displaced, 1);
}

#[test]
fn an_account_deleted_elsewhere_is_kept() {
    let mut pair = pair();
    let id = pair.first.id_of("a");
    pair.clock.advance_secs(1);
    pair.second.session.delete_entry(id).unwrap();
    pair.second.sync(&mut pair.cloud);
    let (_, step) = pair.first.sync(&mut pair.cloud);
    assert_eq!(step.displaced, 1);
    assert_eq!(
        pair.first.displaced(),
        [(DisplacedKind::Deleted, "a".to_owned())]
    );
    assert_eq!(pair.second.displaced(), [], "its own deletion");
}

#[test]
fn joining_displaces_nothing() {
    assert_eq!(pair().second.displaced(), []);
}

#[test]
fn what_was_displaced_survives_a_lock_and_never_reaches_the_file() {
    let (mut pair, _) = renamed_on_both();
    pair.first.session.lock();
    pair.first.session.unlock(&pair.first.password).unwrap();
    assert_eq!(pair.first.displaced().len(), 1);

    pair.first.add("c");
    pair.first.sync(&mut pair.cloud);
    let sync = pair.first.session.data().unwrap().syncs.first().unwrap();
    let opened = open_with_master_key(&sync.sync_id, &sync.master_key, &pair.cloud).unwrap();
    assert!(opened.data.displaced.is_empty());
}

#[test]
fn it_is_forgotten_after_thirty_days() {
    let (mut pair, _) = renamed_on_both();
    for (days, kept) in [(29, 1), (1, 0)] {
        pair.clock.advance_secs(days * DAY_SECS);
        pair.first.session.unlock(&pair.first.password).unwrap();
        pair.first.sync(&mut pair.cloud);
        assert_eq!(pair.first.displaced().len(), kept);
    }
}

#[test]
fn turning_the_target_off_forgets_it() {
    let (mut pair, _) = renamed_on_both();
    pair.first
        .session
        .disable_only(&pair.first.password)
        .unwrap();
    assert_eq!(pair.first.displaced(), []);
}

#[test]
fn an_idle_round_saves_nothing() {
    let mut pair = pair();
    pair.first.sync(&mut pair.cloud);
    let stored = pair.first.storage.bytes();
    pair.clock.advance_secs(60);
    pair.first.sync(&mut pair.cloud);
    assert_eq!(pair.first.storage.bytes(), stored);
}
