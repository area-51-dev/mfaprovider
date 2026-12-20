//! What each sync round says about itself in the history (ADR-0043).

use super::*;
use crate::vault::history::EventKind;

impl Device {
    fn last_event(&mut self) -> crate::vault::history::Event {
        self.session
            .data()
            .unwrap()
            .history
            .events()
            .last()
            .unwrap()
            .clone()
    }

    fn history_len(&mut self) -> usize {
        self.session.data().unwrap().history.len()
    }
}

#[test]
fn what_comes_in_is_listed_by_name() {
    let mut pair = pair();
    pair.second.add("c");
    pair.second.sync(&mut pair.cloud);

    pair.first.sync(&mut pair.cloud);

    let event = pair.first.last_event();
    assert_eq!(event.kind, EventKind::Sync);
    assert!(event.text.starts_with("Synced "), "{}", event.text);
    assert_eq!(event.lines, ["Came in: 1 account added (Example · c)"]);
}

#[test]
fn what_the_file_lacks_is_listed_as_to_send() {
    let mut pair = pair();
    pair.first.add("d");

    pair.first.sync(&mut pair.cloud);

    let event = pair.first.last_event();
    assert_eq!(event.lines, ["To send: 1 account added (Example · d)"]);
}

#[test]
fn a_deletion_that_arrives_names_the_account_that_went() {
    let mut pair = pair();
    let id = pair.second.id_of("b");
    pair.second.session.delete_entry(id).unwrap();
    pair.second.sync(&mut pair.cloud);

    pair.first.sync(&mut pair.cloud);

    let event = pair.first.last_event();
    assert_eq!(event.lines, ["Came in: 1 account removed (Example · b)"]);
}

#[test]
fn a_round_that_finds_nothing_takes_one_line_however_often_it_runs() {
    let mut pair = pair();
    pair.first.sync(&mut pair.cloud);
    let after_first = pair.first.history_len();
    let event = pair.first.last_event();
    assert!(event.text.ends_with(": nothing new"), "{}", event.text);
    assert_eq!(event.lines, Vec::<String>::new());

    pair.clock.advance_secs(60);
    pair.first.sync(&mut pair.cloud);
    pair.first.sync(&mut pair.cloud);

    assert_eq!(pair.first.history_len(), after_first);
    assert!(pair.first.last_event().at > event.at);
}

#[test]
fn a_round_with_changes_survives_a_restart() {
    let mut pair = pair();
    pair.second.add("c");
    pair.second.sync(&mut pair.cloud);
    pair.first.sync(&mut pair.cloud);
    pair.first.session.lock();

    let mut again = VaultSession::new(
        pair.first.storage.clone(),
        pair.clock.clone(),
        CountingRng(3),
        LockPolicy::default(),
    );
    again.unlock(&pair.first.password).unwrap();

    let last = again
        .data()
        .unwrap()
        .history
        .events()
        .last()
        .unwrap()
        .clone();
    assert_eq!(last.lines, ["Came in: 1 account added (Example · c)"]);
}

#[test]
fn joining_a_sync_is_noted_with_what_it_brought() {
    let mut first = device(1, &FakeClock::new());
    first.add("a");
    let (mut cloud, secret) = first.turn_on(HERE);
    let mut second = device(2, &FakeClock::new());
    second.add("b");

    second.join(&mut cloud, &secret);

    let event = second.last_event();
    assert!(event.text.starts_with("Joined sync"), "{}", event.text);
    assert_eq!(event.lines[0], "Came in: 1 account added (Example · a)");
}

#[test]
fn nothing_in_an_event_is_a_secret() {
    let mut pair = pair();
    pair.second.add("c");
    pair.second.sync(&mut pair.cloud);
    pair.first.sync(&mut pair.cloud);

    let event = pair.first.last_event();
    let secret = "c".repeat(10);
    assert!(!format!("{event:?}").contains(&secret));
}

#[test]
fn a_failed_round_is_noted_with_its_reason_once_however_often_it_repeats() {
    let mut pair = pair();
    let target = pair.first.session.only();
    let before = pair.first.history_len();

    pair.first
        .session
        .note_sync_failure(target, "The sync file was not found.")
        .unwrap();
    let event = pair.first.last_event();
    assert!(event.text.ends_with(" failed"), "{}", event.text);
    assert_eq!(event.lines, ["The sync file was not found."]);
    assert_eq!(pair.first.history_len(), before + 1);

    pair.clock.advance_secs(60);
    pair.first
        .session
        .note_sync_failure(target, "The sync file was not found.")
        .unwrap();
    assert_eq!(pair.first.history_len(), before + 1);
    assert!(pair.first.last_event().at > event.at);
}

#[test]
fn a_failure_for_an_unknown_target_is_refused() {
    let mut pair = pair();
    assert_eq!(
        pair.first
            .session
            .note_sync_failure([9; SYNC_ID_LENGTH], "x"),
        Err(SyncError::NotEnabled)
    );
}

#[test]
fn a_new_sync_password_is_noted_by_the_name_of_the_sync_and_never_shows_a_password() {
    let mut pair = pair();
    let new_password = "the new long passphrase";
    let step = pair
        .first
        .session
        .change_sync_password_only(&pair.first.password, &pair.cloud, new_password, kdf())
        .unwrap();
    pair.first.write(&mut pair.cloud, step.upload);

    let event = pair.first.last_event();
    assert_eq!(event.kind, EventKind::Sync);
    assert_eq!(event.text, "Changed the sync password of Sync");
    assert_eq!(event.lines, Vec::<String>::new());
    assert!(!format!("{event:?}").contains(new_password));
}

#[test]
fn an_ordinary_upload_does_not_claim_a_password_change() {
    let mut pair = pair();
    pair.first.add("d");
    pair.first.sync(&mut pair.cloud);

    let texts: Vec<_> = pair
        .first
        .session
        .data()
        .unwrap()
        .history
        .events()
        .iter()
        .map(|event| event.text.clone())
        .collect();
    assert!(texts.iter().all(|text| !text.contains("sync password")));
}

#[test]
fn reconnecting_to_a_file_is_noted() {
    let mut pair = pair();
    let target = pair.first.session.only();

    pair.first
        .session
        .reconnect(target, &pair.first.password, at(THERE), &pair.cloud)
        .unwrap();

    let event = pair.first.last_event();
    assert_eq!(event.kind, EventKind::Sync);
    assert_eq!(event.text, "Reconnected Sync to a sync file");
}
