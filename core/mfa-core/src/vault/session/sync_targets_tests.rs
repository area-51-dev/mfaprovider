//! A device with several sync targets, each folder in the file chosen for it (ADR-0034).

use super::*;
use crate::vault::entries::EntryError;
use crate::vault::folders::NewFolder;
use crate::vault::model::Placement;
use crate::vault::sync_file::file_name;

const WORK: &str = "work/vault.mfasync";

fn folder(name: &str) -> NewFolder {
    NewFolder {
        name: name.into(),
        color: "blue".into(),
        icon: "briefcase".into(),
        icon_image: None,
        parent: None,
    }
}

/// The private target (the first, so the default), and a second one for work.
struct Setup {
    device: Device,
    private: SyncId,
    work: SyncId,
    private_file: Vec<u8>,
    work_file: Vec<u8>,
    work_secret: SyncSecret,
    clock: FakeClock,
}

fn setup() -> Setup {
    let clock = FakeClock::new();
    let mut device = device(1, &clock);
    let (private_file, _) = device.turn_on(HERE);
    let private = device.session.only();
    let (work_file, work_secret) = device.turn_on_more("Work", WORK);
    let work = device.session.data().unwrap().syncs[1].sync_id;
    Setup {
        device,
        private,
        work,
        private_file,
        work_file,
        work_secret,
        clock,
    }
}

impl Device {
    /// A new target besides the ones there are.
    fn turn_on_more(&mut self, name: &str, location: &str) -> (Vec<u8>, SyncSecret) {
        let pending = self
            .session
            .prepare_new_sync(name, SYNC_PASSWORD, at(location), kdf())
            .unwrap();
        let (file, secret) = (pending.file().to_vec(), pending.sync_secret().clone());
        self.session.commit_new_sync(pending).unwrap();
        (file, secret)
    }

    fn sync_target(&mut self, target: SyncId, cloud: &mut Vec<u8>) -> SyncStep {
        let step = self.session.sync(target, cloud).unwrap();
        let summary = SyncStep {
            upload: None,
            ..step
        };
        self.write(cloud, step.upload);
        summary
    }

    fn add_in(&mut self, name: &str, folder: EntryId) {
        self.add(name);
        let id = self.id_of(name);
        self.session.put_entry_in_folder(id, Some(folder)).unwrap();
    }

    fn make_folder(&mut self, name: &str) -> EntryId {
        self.session.add_folder(folder(name)).unwrap()
    }

    fn accounts_in(&mut self, target: SyncId, file: &[u8]) -> Vec<String> {
        let sync = self.session.data().unwrap().sync_state(target).unwrap();
        let opened = open_with_master_key(&sync.sync_id, &sync.master_key, file).unwrap();
        let mut names: Vec<String> = opened
            .data
            .entries
            .iter()
            .map(|e| e.account.clone())
            .collect();
        names.sort();
        names
    }

    fn folders_in(&mut self, target: SyncId, file: &[u8]) -> Vec<String> {
        let sync = self.session.data().unwrap().sync_state(target).unwrap();
        let opened = open_with_master_key(&sync.sync_id, &sync.master_key, file).unwrap();
        let mut names: Vec<String> = opened.data.folders.iter().map(|f| f.name.clone()).collect();
        names.sort();
        names
    }
}

impl Setup {
    fn sync_both(&mut self) {
        self.device
            .sync_target(self.private, &mut self.private_file);
        self.device.sync_target(self.work, &mut self.work_file);
    }
}

#[test]
fn a_second_target_starts_empty_and_the_first_keeps_everything() {
    let mut s = setup();
    s.device.add("loose");
    let folder = s.device.make_folder("Work");
    s.device.add_in("inside", folder);
    let mut device = s.device;
    let (private, work) = (s.private, s.work);
    device.sync_target(private, &mut s.private_file);
    device.sync_target(work, &mut s.work_file);
    assert_eq!(
        device.accounts_in(private, &s.private_file),
        ["inside", "loose"]
    );
    assert_eq!(device.accounts_in(work, &s.work_file), Vec::<String>::new());
}

#[test]
fn a_folder_moved_to_another_target_leaves_the_old_file_and_fills_the_new_one() {
    let mut s = setup();
    s.device.add("loose");
    let work_folder = s.device.make_folder("Work");
    s.device.add_in("inside", work_folder);
    s.device.sync_target(s.private, &mut s.private_file);
    s.clock.advance_secs(1);
    s.device
        .session
        .place_folder(work_folder, Placement::Target(s.work))
        .unwrap();
    s.sync_both();

    let (private, work) = (s.private, s.work);
    assert_eq!(s.device.accounts_in(private, &s.private_file), ["loose"]);
    assert_eq!(
        s.device.folders_in(private, &s.private_file),
        Vec::<String>::new()
    );
    assert_eq!(s.device.accounts_in(work, &s.work_file), ["inside"]);
    assert_eq!(s.device.folders_in(work, &s.work_file), ["Work"]);
    assert_eq!(s.device.names(), ["inside", "loose"]);
}

#[test]
fn moving_a_folder_keeps_its_creation_dates_and_gives_new_ids_and_deletion_markers() {
    let mut s = setup();
    let folder = s.device.make_folder("Work");
    s.device.add_in("inside", folder);
    let old_account = s.device.id_of("inside");
    let created = |device: &mut Device| {
        let data = device.session.data().unwrap();
        (data.folders[0].created_at, data.entries[0].created_at)
    };
    let before = created(&mut s.device);
    s.clock.advance_secs(5);
    s.device
        .session
        .place_folder(folder, Placement::Target(s.work))
        .unwrap();

    let data = s.device.session.data().unwrap();
    assert_ne!(data.folders[0].id, folder);
    assert_ne!(data.entries[0].id, old_account);
    assert_eq!(data.entries[0].folder, Some(data.folders[0].id));
    let marked: Vec<_> = data.tombstones.iter().map(|t| t.id).collect();
    assert!(marked.contains(&folder) && marked.contains(&old_account));
    assert_eq!(created(&mut s.device), before);
}

#[test]
fn another_device_on_the_old_target_loses_the_moved_folder() {
    let mut s = setup();
    let folder = s.device.make_folder("Work");
    s.device.add_in("inside", folder);
    let mut other = device(2, &s.clock);
    let secret = s
        .device
        .session
        .reveal_sync_secret(s.private, &s.device.password)
        .unwrap();
    s.device.sync_target(s.private, &mut s.private_file);
    other.join(&mut s.private_file, &secret);
    assert_eq!(other.names(), ["inside"]);

    s.clock.advance_secs(1);
    s.device
        .session
        .place_folder(folder, Placement::Target(s.work))
        .unwrap();
    s.device.sync_target(s.private, &mut s.private_file);
    other.sync(&mut s.private_file);
    assert_eq!(other.names(), Vec::<String>::new());
}

#[test]
fn what_another_device_adds_to_a_non_default_target_stays_in_that_target() {
    let mut s = setup();
    let mut colleague = device(2, &s.clock);
    colleague.join_with(&mut s.work_file, &s.work_secret, WORK);
    colleague.add("loose-at-work");
    let gov = colleague.make_folder("Gov");
    colleague.add_in("in-gov", gov);
    colleague.sync(&mut s.work_file);

    s.device.sync_target(s.work, &mut s.work_file);
    s.device.sync_target(s.private, &mut s.private_file);

    assert_eq!(s.device.names(), ["in-gov", "loose-at-work"]);
    let (private, work) = (s.private, s.work);
    assert_eq!(
        s.device.accounts_in(private, &s.private_file),
        Vec::<String>::new()
    );
    assert_eq!(
        s.device.folders_in(private, &s.private_file),
        Vec::<String>::new()
    );
    s.device.sync_target(work, &mut s.work_file);
    assert_eq!(
        s.device.accounts_in(work, &s.work_file),
        ["in-gov", "loose-at-work"]
    );
    let gov_here = s.device.session.data().unwrap().folders[0].id;
    assert_eq!(
        s.device.session.data().unwrap().target_of_folder(gov_here),
        Some(work)
    );
}

impl Device {
    fn join_with(&mut self, cloud: &mut Vec<u8>, secret: &SyncSecret, location: &str) {
        let pending = self
            .session
            .prepare_join(cloud, secret.clone(), SYNC_PASSWORD, at(location))
            .unwrap();
        let step = self.session.commit_join(pending).unwrap();
        self.write(cloud, step.upload);
    }
}

#[test]
fn a_device_joining_a_second_target_keeps_its_own_records_where_they_are() {
    let mut s = setup();
    let mut colleague = device(2, &s.clock);
    colleague.join_with(&mut s.work_file, &s.work_secret, WORK);
    colleague.add("work-code");
    colleague.sync(&mut s.work_file);

    let mut newcomer = device(3, &s.clock);
    newcomer.add("personal");
    let (mut private_file, private_secret) = newcomer.turn_on(HERE);
    newcomer.join_with(&mut s.work_file, &s.work_secret, WORK);

    let newcomer_work = newcomer.session.data().unwrap().syncs[1].sync_id;
    let newcomer_private = newcomer.session.only();
    assert_eq!(newcomer.names(), ["personal", "work-code"]);
    newcomer.sync_target(newcomer_private, &mut private_file);
    assert_eq!(
        newcomer.accounts_in(newcomer_private, &private_file),
        ["personal"]
    );
    assert_eq!(
        newcomer.accounts_in(newcomer_work, &s.work_file),
        ["work-code"]
    );
    let _ = private_secret;
}

#[test]
fn the_first_target_joined_takes_every_account_the_device_already_had() {
    let clock = FakeClock::new();
    let mut first = device(1, &clock);
    first.add("a");
    let (mut cloud, secret) = first.turn_on(HERE);
    let mut second = device(2, &clock);
    second.add("b");
    second.join(&mut cloud, &secret);
    let target = second.session.only();
    assert_eq!(second.accounts_in(target, &cloud), ["a", "b"]);
}

#[test]
fn turning_a_target_off_can_keep_its_records_on_this_device_only() {
    let mut s = setup();
    let folder = s.device.make_folder("Work");
    s.device.add_in("inside", folder);
    s.device
        .session
        .place_folder(folder, Placement::Target(s.work))
        .unwrap();
    s.device.add("loose");
    s.device
        .session
        .disable_sync(s.work, &s.device.password, LeaveRecords::Keep)
        .unwrap();
    assert_eq!(s.device.names(), ["inside", "loose"]);
    let private = s.private;
    s.device.sync_target(private, &mut s.private_file);
    assert_eq!(s.device.accounts_in(private, &s.private_file), ["loose"]);
}

#[test]
fn turning_the_default_target_off_keeps_its_records_from_following_the_next_one() {
    let mut s = setup();
    s.device.add("was-private");
    s.device
        .session
        .disable_sync(s.private, &s.device.password, LeaveRecords::Keep)
        .unwrap();
    let work = s.work;
    assert_eq!(
        s.device.session.data().unwrap().default_target(),
        Some(work)
    );
    s.device.sync_target(work, &mut s.work_file);
    assert_eq!(
        s.device.accounts_in(work, &s.work_file),
        Vec::<String>::new()
    );
    assert_eq!(s.device.names(), ["was-private"]);
}

#[test]
fn turning_a_target_off_can_remove_its_records() {
    let mut s = setup();
    let folder = s.device.make_folder("Work");
    s.device.add_in("inside", folder);
    s.device
        .session
        .place_folder(folder, Placement::Target(s.work))
        .unwrap();
    s.device.add("loose");
    s.device
        .session
        .disable_sync(s.work, &s.device.password, LeaveRecords::Remove)
        .unwrap();
    assert_eq!(s.device.names(), ["loose"]);
    assert_eq!(s.device.session.data().unwrap().folders.len(), 0);
    assert!(s.device.session.data().unwrap().placements.is_empty());
}

#[test]
fn a_folder_can_be_kept_on_this_device_only() {
    let mut s = setup();
    let folder = s.device.make_folder("Secret");
    s.device.add_in("hidden", folder);
    s.sync_both();
    s.device
        .session
        .place_folder(folder, Placement::Local)
        .unwrap();
    s.sync_both();
    let (private, work) = (s.private, s.work);
    assert_eq!(
        s.device.accounts_in(private, &s.private_file),
        Vec::<String>::new()
    );
    assert_eq!(
        s.device.accounts_in(work, &s.work_file),
        Vec::<String>::new()
    );
    assert_eq!(s.device.names(), ["hidden"]);
}

#[test]
fn a_folder_that_is_in_no_file_keeps_its_ids_when_placed() {
    let mut s = setup();
    let folder = s.device.make_folder("Local");
    s.device
        .session
        .place_folder(folder, Placement::Local)
        .unwrap();
    let kept_here = s.device.session.data().unwrap().folders[0].id;
    let markers = s.device.session.data().unwrap().tombstones.len();
    s.device
        .session
        .place_folder(kept_here, Placement::Target(s.work))
        .unwrap();
    let data = s.device.session.data().unwrap();
    assert_eq!(data.folders[0].id, kept_here);
    assert_eq!(data.tombstones.len(), markers);
}

#[test]
fn only_a_top_level_folder_can_be_placed_and_only_in_a_target_that_exists() {
    let mut s = setup();
    let outer = s.device.make_folder("Outer");
    let inner = s
        .device
        .session
        .add_folder(NewFolder {
            parent: Some(outer),
            ..folder("Inner")
        })
        .unwrap();
    let session = &mut s.device.session;
    assert!(matches!(
        session.place_folder(inner, Placement::Local),
        Err(SessionError::Entry(EntryError::NotTopLevel))
    ));
    assert!(matches!(
        session.place_folder(outer, Placement::Target([7; SYNC_ID_LENGTH])),
        Err(SessionError::Entry(EntryError::NoSuchTarget))
    ));
}

#[test]
fn a_folder_inside_another_follows_its_top_level_folder() {
    let mut s = setup();
    let outer = s.device.make_folder("Outer");
    let inner = s
        .device
        .session
        .add_folder(NewFolder {
            parent: Some(outer),
            ..folder("Inner")
        })
        .unwrap();
    s.device
        .session
        .place_folder(outer, Placement::Target(s.work))
        .unwrap();
    let data = s.device.session.data().unwrap();
    let inner_now = data.folders.iter().find(|f| f.name == "Inner").unwrap().id;
    assert_ne!(inner_now, inner);
    assert_eq!(data.target_of_folder(inner_now), Some(s.work));
}

#[test]
fn the_default_can_change_without_moving_anything() {
    let mut s = setup();
    s.device.add("loose");
    let folder = s.device.make_folder("F");
    s.device.add_in("inside", folder);
    s.device.session.set_default_sync(s.work).unwrap();
    let data = s.device.session.data().unwrap();
    assert_eq!(data.default_target(), Some(s.work));
    assert_eq!(data.target_of_folder(folder), Some(s.private));
    s.sync_both();
    let (private, work) = (s.private, s.work);
    assert_eq!(
        s.device.accounts_in(private, &s.private_file),
        ["inside", "loose"]
    );
    assert_eq!(
        s.device.accounts_in(work, &s.work_file),
        Vec::<String>::new()
    );
}

fn target_names(device: &mut Device) -> Vec<String> {
    device
        .session
        .sync_statuses()
        .unwrap()
        .into_iter()
        .map(|status| status.name)
        .collect()
}

#[test]
fn a_target_can_be_renamed_with_a_sensible_name() {
    let mut s = setup();
    let step = s
        .device
        .session
        .rename_sync(s.work, &s.work_file, "  Employer ")
        .unwrap();
    let upload = step.upload.expect("a rename is written to the file");
    assert_eq!(
        file_name(&upload.file).unwrap().as_deref(),
        Some("Employer")
    );
    s.device.write(&mut s.work_file, Some(upload));
    assert_eq!(target_names(&mut s.device), [DEFAULT_SYNC_NAME, "Employer"]);
    for bad in [
        "",
        "   ",
        "a
b",
        &"x".repeat(65),
    ] {
        assert_eq!(
            s.device
                .session
                .rename_sync(s.work, &s.work_file, bad)
                .err(),
            Some(SyncError::BadName)
        );
    }
}

#[test]
fn two_targets_on_one_device_never_share_a_name() {
    let mut s = setup();
    assert_eq!(
        s.device
            .session
            .rename_sync(s.work, &s.work_file, "SYNC")
            .err(),
        Some(SyncError::NameTaken),
        "case does not tell names apart"
    );
    let taken = s.device.session.prepare_new_sync(
        " work ",
        SYNC_PASSWORD,
        at("third/vault.mfasync"),
        kdf(),
    );
    assert_eq!(taken.err(), Some(SyncError::NameTaken));
    let bad =
        s.device
            .session
            .prepare_new_sync("", SYNC_PASSWORD, at("third/vault.mfasync"), kdf());
    assert_eq!(bad.err(), Some(SyncError::BadName));
    assert_eq!(target_names(&mut s.device), [DEFAULT_SYNC_NAME, "Work"]);
}

#[test]
fn a_sync_whose_name_is_taken_here_cannot_be_joined_until_one_is_renamed() {
    let s = setup();
    let mut other = device(3, &s.clock);
    other.turn_on_more("work", "elsewhere/vault.mfasync");
    let joined =
        other
            .session
            .prepare_join(&s.work_file, s.work_secret.clone(), SYNC_PASSWORD, at(WORK));
    assert_eq!(joined.err(), Some(SyncError::NameTaken));
}

#[test]
fn a_rename_whose_name_is_taken_here_is_reported_and_not_taken_over() {
    let mut s = setup();
    let mut colleague = device(2, &s.clock);
    colleague.join_with(&mut s.work_file, &s.work_secret, WORK);
    colleague.turn_on_more("Home", "home/vault.mfasync");
    let step = s
        .device
        .session
        .rename_sync(s.work, &s.work_file, "Home")
        .unwrap();
    s.device.write(&mut s.work_file, step.upload);

    let work = colleague.session.data().unwrap().syncs[0].sync_id;
    let told = colleague.sync_target(work, &mut s.work_file);
    assert_eq!(
        (told.renamed, told.name_clash.as_deref()),
        (None, Some("Home"))
    );
    assert_eq!(target_names(&mut colleague), ["Work", "Home"]);
}

#[test]
fn a_new_master_key_keeps_the_folders_of_that_target_in_it() {
    let mut s = setup();
    let folder = s.device.make_folder("Work");
    s.device.add_in("inside", folder);
    s.device
        .session
        .place_folder(folder, Placement::Target(s.work))
        .unwrap();
    let pending = s
        .device
        .session
        .prepare_new_master_key(
            s.work,
            &s.device.password,
            SYNC_PASSWORD,
            at("work/new.mfasync"),
            kdf(),
        )
        .unwrap();
    let (file, new_work) = (pending.file().to_vec(), pending.state.sync_id);
    assert_eq!(Device::accounts_in_new(&pending, &file), ["inside"]);
    s.device.session.commit_new_sync(pending).unwrap();
    let data = s.device.session.data().unwrap();
    assert_eq!(data.syncs.len(), 2);
    assert_eq!(data.target_of_folder(data.folders[0].id), Some(new_work));
}

impl Device {
    fn accounts_in_new(pending: &PendingSyncSetup, file: &[u8]) -> Vec<String> {
        let state = &pending.state;
        let opened = open_with_master_key(&state.sync_id, &state.master_key, file).unwrap();
        opened
            .data
            .entries
            .iter()
            .map(|e| e.account.clone())
            .collect()
    }
}

impl Setup {
    /// A folder kept in the work target, holding one account.
    fn work_folder_with(&mut self, name: &str) -> EntryId {
        let folder = self.device.make_folder("Job");
        self.device
            .session
            .place_folder(folder, Placement::Target(self.work))
            .unwrap();
        let folder = self
            .device
            .session
            .data()
            .unwrap()
            .folders
            .last()
            .unwrap()
            .id;
        self.device.add_in(name, folder);
        folder
    }

    fn move_account(&mut self, name: &str, folder: Option<EntryId>) {
        self.sync_both();
        self.clock.advance_secs(1);
        let id = self.device.id_of(name);
        self.device.session.put_entry_in_folder(id, folder).unwrap();
        self.sync_both();
    }

    fn assert_files(&mut self, private: &[&str], work: &[&str]) {
        let (private_target, work_target) = (self.private, self.work);
        let in_private = self.device.accounts_in(private_target, &self.private_file);
        let in_work = self.device.accounts_in(work_target, &self.work_file);
        assert_eq!(in_private, private, "private file");
        assert_eq!(in_work, work, "work file");
    }
}

fn kept_here(s: &mut Setup) -> EntryId {
    let folder = s.device.make_folder("Here");
    s.device
        .session
        .place_folder(folder, Placement::Local)
        .unwrap();
    s.device.session.data().unwrap().folders.last().unwrap().id
}

#[test]
fn an_account_moved_into_a_folder_of_another_target_leaves_the_old_file() {
    let mut s = setup();
    let job = s.work_folder_with("job-code");
    s.device.add("mover");
    let old = s.device.id_of("mover");

    s.move_account("mover", Some(job));

    s.assert_files(&[], &["job-code", "mover"]);
    let data = s.device.session.data().unwrap();
    assert!(data.tombstones.iter().any(|t| t.id == old));
}

#[test]
fn an_account_moved_into_a_device_only_folder_leaves_its_file() {
    let mut s = setup();
    let here = kept_here(&mut s);
    s.device.add("mover");

    s.move_account("mover", Some(here));

    s.assert_files(&[], &[]);
    assert_eq!(s.device.names(), ["mover"]);
}

#[test]
fn an_account_with_a_place_of_its_own_follows_the_folder_it_is_moved_into() {
    let mut s = setup();
    let here = kept_here(&mut s);
    s.device.add("pinned");
    s.device.session.set_default_sync(s.work).unwrap();

    s.move_account("pinned", Some(here));

    s.assert_files(&[], &[]);
}

#[test]
fn an_account_moved_within_one_target_keeps_its_id() {
    let mut s = setup();
    let folder = s.device.make_folder("Mine");
    s.device.add("mover");
    let old = s.device.id_of("mover");

    s.move_account("mover", Some(folder));

    assert_eq!(s.device.id_of("mover"), old);
    s.assert_files(&["mover"], &[]);
}

#[test]
fn an_account_already_outside_folders_stays_where_it_is_kept() {
    let mut s = setup();
    s.device.add("pinned");
    s.device.session.set_default_sync(s.work).unwrap();

    s.move_account("pinned", None);

    s.assert_files(&["pinned"], &[]);
}

#[test]
fn deleting_a_device_only_folder_publishes_nothing() {
    let mut s = setup();
    let here = kept_here(&mut s);
    s.device.add_in("hidden", here);

    s.device.session.delete_folder(here).unwrap();
    s.sync_both();

    s.assert_files(&[], &[]);
    assert_eq!(s.device.names(), ["hidden"]);
}

#[test]
fn deleting_a_folder_keeps_its_contents_in_its_target() {
    let mut s = setup();
    let job = s.work_folder_with("job-code");
    s.sync_both();
    s.clock.advance_secs(1);

    s.device.session.delete_folder(job).unwrap();
    s.sync_both();

    s.assert_files(&[], &["job-code"]);
}

#[test]
fn another_device_keeps_what_leaves_a_folder_in_the_target_it_came_from() {
    let mut s = setup();
    let job = s.work_folder_with("job-code");
    s.sync_both();
    let mut colleague = device(2, &s.clock);
    colleague.turn_on_more("Own", "own/vault.mfasync");
    let own = colleague.session.only();
    colleague.join_with(&mut s.work_file, &s.work_secret, WORK);
    let work_there = colleague.session.data().unwrap().syncs[1].sync_id;

    s.clock.advance_secs(1);
    s.device.session.delete_folder(job).unwrap();
    s.sync_both();
    colleague.sync_target(work_there, &mut s.work_file);

    let data = colleague.session.data().unwrap();
    assert_eq!(data.target_of_entry(&data.entries[0]), Some(work_there));
    assert_ne!(data.default_target(), Some(work_there));
    assert_eq!(data.default_target(), Some(own));
}

/// The cleanup written in TASK-0092, from the state the old move left behind.
#[test]
fn a_fresh_sync_file_clears_what_the_old_move_left_behind() {
    let mut s = setup();
    let here = kept_here(&mut s);
    s.device.add("leftover");
    s.device.add("wanted");
    s.sync_both();
    let mut second = device(2, &s.clock);
    let secret = s
        .device
        .session
        .reveal_sync_secret(s.private, &s.device.password)
        .unwrap();
    second.join(&mut s.private_file, &secret);
    let old_there = second.session.only();
    // What the old version did: the account changed folder and nothing else.
    let id = s.device.id_of("leftover");
    s.device
        .session
        .try_edit(|data| data.put_entry_in_folder(id, Some(here), 0))
        .unwrap();
    s.sync_both();
    s.assert_files(&["leftover", "wanted"], &[]);

    let (mut fresh_file, fresh_secret) = s.device.turn_on_more("Fresh", "fresh/vault.mfasync");
    let fresh = s.device.session.data().unwrap().syncs[2].sync_id;
    let folder = s.device.make_folder("Synced");
    s.device
        .session
        .place_folder(folder, Placement::Target(fresh))
        .unwrap();
    let folder = s.device.session.data().unwrap().folders.last().unwrap().id;
    let wanted = s.device.id_of("wanted");
    s.clock.advance_secs(1);
    s.device
        .session
        .put_entry_in_folder(wanted, Some(folder))
        .unwrap();
    s.device.sync_target(fresh, &mut fresh_file);
    s.device.sync_target(s.private, &mut s.private_file);

    assert_eq!(s.device.accounts_in(fresh, &fresh_file), ["wanted"]);
    second.sync_target(old_there, &mut s.private_file);
    second.join_with(&mut fresh_file, &fresh_secret, "fresh/vault.mfasync");
    second
        .session
        .disable_sync(old_there, &second.password, LeaveRecords::Remove)
        .unwrap();
    assert_eq!(second.names(), ["wanted"]);
}
