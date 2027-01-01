//! What a merge changed in one copy, by name (ADR-0043). Only names, never a secret: a record
//! is compared by a digest, and the digest is not kept beyond the comparison.

use std::collections::HashMap;

use super::merge::{digest, folder_digest};
use super::model::{Entry, EntryId, Folder, VaultData};

/// A record that changed, as the person knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    pub id: EntryId,
    pub name: String,
}

/// Records of one kind that a merge added, changed or removed in one copy.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Kind {
    pub added: Vec<Named>,
    pub updated: Vec<Named>,
    pub removed: Vec<Named>,
}

impl Kind {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.updated.is_empty() && self.removed.is_empty()
    }
}

/// What differs between a copy before and after a merge. Order alone is not a change.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Changes {
    pub accounts: Kind,
    pub folders: Kind,
}

impl Changes {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.accounts.is_empty() && self.folders.is_empty()
    }
}

impl Changes {
    /// What changed in short phrases, such as "2 accounts added (A, B)"; at most five names
    /// each. Empty when nothing changed.
    #[must_use]
    pub fn phrases(&self) -> Vec<String> {
        let mut phrases = Vec::new();
        for (noun, kind) in [("account", &self.accounts), ("folder", &self.folders)] {
            for (verb, list) in [
                ("added", &kind.added),
                ("updated", &kind.updated),
                ("removed", &kind.removed),
            ] {
                if !list.is_empty() {
                    phrases.push(phrase(list, noun, verb));
                }
            }
        }
        phrases
    }
}

const NAMES_SHOWN: usize = 5;

fn phrase(list: &[Named], noun: &str, verb: &str) -> String {
    let count = list.len();
    let plural = if count == 1 { "" } else { "s" };
    let mut names: Vec<&str> = list
        .iter()
        .take(NAMES_SHOWN)
        .map(|named| named.name.as_str())
        .collect();
    let more = format!("and {} more", count.saturating_sub(NAMES_SHOWN));
    if count > NAMES_SHOWN {
        names.push(&more);
    }
    format!("{count} {noun}{plural} {verb} ({})", names.join(", "))
}

impl Entry {
    /// Issuer and account as the list shows them, joined by " · "; empty parts are left out.
    #[must_use]
    pub fn label(&self) -> String {
        [self.issuer.as_str(), self.account.as_str()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

type Places = HashMap<EntryId, ([u8; 32], String)>;

/// What a copy held at one moment: for each record its name and a digest of all its fields.
pub(super) struct Roster {
    accounts: Places,
    folders: Places,
}

/// Most folder levels written before a name; a folder loop or an absurdly deep tree stops here.
const PATH_DEPTH: usize = 8;

/// An account as the person finds it: the folders it sits in, outermost first, then its name.
fn place_of(entry: &Entry, folders: &[Folder]) -> String {
    let mut path = Vec::new();
    let mut next = entry.folder;
    while let Some(id) = next {
        let Some(folder) = folders.iter().find(|folder| folder.id == id) else {
            break;
        };
        if path.len() == PATH_DEPTH {
            break;
        }
        path.push(folder.name.as_str());
        next = folder.parent;
    }
    path.reverse();
    let label = entry.label();
    path.push(&label);
    path.join(" › ")
}

impl Roster {
    pub(super) fn of(data: &VaultData) -> Self {
        Self {
            accounts: data
                .entries
                .iter()
                .map(|entry| (entry.id, (digest(entry), place_of(entry, &data.folders))))
                .collect(),
            folders: data
                .folders
                .iter()
                .map(|folder: &Folder| (folder.id, (folder_digest(folder), folder.name.clone())))
                .collect(),
        }
    }

    /// What it takes to get from this roster to `after`, sorted by name within each list.
    pub(super) fn changes_to(&self, after: &Self) -> Changes {
        Changes {
            accounts: difference(&self.accounts, &after.accounts),
            folders: difference(&self.folders, &after.folders),
        }
    }
}

fn difference(before: &Places, after: &Places) -> Kind {
    let named = |id: &EntryId, name: &String| Named {
        id: *id,
        name: name.clone(),
    };
    let mut kind = Kind::default();
    for (id, (now, name)) in after {
        match before.get(id) {
            None => kind.added.push(named(id, name)),
            Some((then, _)) if then != now => kind.updated.push(named(id, name)),
            Some(_) => {}
        }
    }
    for (id, (_, name)) in before {
        if !after.contains_key(id) {
            kind.removed.push(named(id, name));
        }
    }
    for list in [&mut kind.added, &mut kind.updated, &mut kind.removed] {
        list.sort_by(|a, b| {
            a.name
                .cmp(&b.name)
                .then(a.id.as_bytes().cmp(b.id.as_bytes()))
        });
    }
    kind
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::merge::merge;
    use crate::vault::model::{Extra, Tombstone};
    use crate::vault::test_support::{entry, id};

    fn data(entries: Vec<Entry>, folders: Vec<Folder>) -> VaultData {
        let mut data = VaultData::empty(0);
        data.entries = entries;
        data.folders = folders;
        data
    }

    fn folder(number: u8, name: &str) -> Folder {
        Folder {
            id: id(number),
            name: name.into(),
            color: "blue".into(),
            icon: "briefcase".into(),
            icon_image: None,
            parent: None,
            created_at: 0,
            updated_at: 0,
            extra: Extra::new(),
        }
    }

    fn names(list: &[Named]) -> Vec<&str> {
        list.iter().map(|named| named.name.as_str()).collect()
    }

    #[test]
    fn a_label_joins_issuer_and_account_and_skips_empty_parts() {
        let mut account = entry(1);
        account.issuer = "Gandi".into();
        account.account = "me".into();
        assert_eq!(account.label(), "Gandi · me");
        account.issuer = String::new();
        assert_eq!(account.label(), "me");
    }

    #[test]
    fn a_merge_that_changes_nothing_reports_no_changes() {
        let same = || data(vec![entry(1)], vec![folder(11, "Work")]);
        let merged = merge(same(), same());
        assert!(merged.came_in.is_empty());
        assert!(merged.went_out.is_empty());
    }

    #[test]
    fn what_only_the_file_has_comes_in_and_what_only_this_device_has_goes_out() {
        let local = data(vec![entry(1)], vec![]);
        let remote = data(vec![entry(2)], vec![folder(11, "Work")]);

        let merged = merge(local, remote);

        assert_eq!(
            names(&merged.came_in.accounts.added),
            ["Example · user2@example.com"]
        );
        assert_eq!(names(&merged.came_in.folders.added), ["Work"]);
        assert_eq!(
            names(&merged.went_out.accounts.added),
            ["Example · user1@example.com"]
        );
        assert!(merged.went_out.folders.is_empty());
        assert_eq!(names(&merged.came_in.accounts.removed), Vec::<&str>::new());
    }

    #[test]
    fn a_newer_version_in_the_file_is_an_update_that_comes_in() {
        let local = data(vec![entry(1)], vec![]);
        let mut newer = entry(1);
        newer.account = "renamed".into();
        newer.updated_at = 5;
        let remote = data(vec![newer], vec![]);

        let merged = merge(local, remote);

        assert_eq!(
            names(&merged.came_in.accounts.updated),
            ["Example · renamed"]
        );
        assert!(merged.went_out.is_empty());
    }

    #[test]
    fn a_deletion_in_the_file_removes_the_account_here_and_keeps_its_name() {
        let local = data(vec![entry(1)], vec![folder(11, "Work")]);
        let mut remote = data(vec![], vec![]);
        remote.tombstones = vec![Tombstone {
            id: id(1),
            deleted_at: 9,
        }];

        let merged = merge(local, remote);

        assert_eq!(
            names(&merged.came_in.accounts.removed),
            ["Example · user1@example.com"]
        );
        assert_eq!(names(&merged.came_in.accounts.added), Vec::<&str>::new());
        assert_eq!(names(&merged.came_in.folders.added), Vec::<&str>::new());
    }

    #[test]
    fn changes_read_as_short_phrases_with_names() {
        let local = data(vec![entry(1)], vec![]);
        let remote = data(vec![entry(2), entry(3)], vec![folder(11, "Work")]);

        let merged = merge(local, remote);

        assert_eq!(
            merged.came_in.phrases(),
            [
                "2 accounts added (Example · user2@example.com, Example · user3@example.com)",
                "1 folder added (Work)",
            ]
        );
        assert_eq!(
            merged.went_out.phrases(),
            ["1 account added (Example · user1@example.com)"]
        );
    }

    #[test]
    fn nothing_changed_means_no_phrases() {
        assert_eq!(Changes::default().phrases(), Vec::<String>::new());
    }

    #[test]
    fn only_five_names_are_shown_and_the_rest_counted() {
        let remote = data(
            vec![],
            (11..18).map(|n| folder(n, &format!("F{n}"))).collect(),
        );
        let merged = merge(data(vec![], vec![]), remote);
        assert_eq!(
            merged.came_in.phrases(),
            ["7 folders added (F11, F12, F13, F14, F15, and 2 more)"]
        );
    }

    #[test]
    fn lists_are_sorted_by_name() {
        let local = data(vec![], vec![]);
        let remote = data(vec![], vec![folder(11, "Zed"), folder(12, "Alpha")]);
        let merged = merge(local, remote);
        assert_eq!(names(&merged.came_in.folders.added), ["Alpha", "Zed"]);
    }

    fn entry_in(number: u8, folder: Option<u8>, notes: &str) -> Entry {
        let mut account = entry(number);
        account.folder = folder.map(id);
        account.notes = notes.into();
        account
    }

    fn changed_names(before: &VaultData, after: &VaultData) -> Vec<String> {
        let changes = Roster::of(before).changes_to(&Roster::of(after));
        names(&changes.accounts.updated)
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn an_account_in_a_folder_is_named_with_its_folder() {
        let before = data(vec![entry_in(1, Some(11), "")], vec![folder(11, "Work")]);
        let after = data(
            vec![entry_in(1, Some(11), "changed")],
            vec![folder(11, "Work")],
        );
        let names = changed_names(&before, &after);
        assert_eq!(names.len(), 1);
        assert!(names[0].starts_with("Work › "), "{names:?}");
    }

    #[test]
    fn nested_folders_are_written_outermost_first() {
        let mut inner = folder(12, "Mail");
        inner.parent = Some(id(11));
        let folders = || vec![folder(11, "Work"), inner.clone()];
        let before = data(vec![entry_in(1, Some(12), "")], folders());
        let after = data(vec![entry_in(1, Some(12), "changed")], folders());
        assert!(changed_names(&before, &after)[0].starts_with("Work › Mail › "));
    }

    #[test]
    fn an_account_outside_any_folder_or_in_an_unknown_one_has_just_its_name() {
        let before = data(
            vec![entry_in(1, None, ""), entry_in(2, Some(99), "")],
            vec![],
        );
        let after = data(
            vec![
                entry_in(1, None, "changed"),
                entry_in(2, Some(99), "changed"),
            ],
            vec![],
        );
        for name in changed_names(&before, &after) {
            assert!(!name.contains('›'), "{name}");
        }
    }

    #[test]
    fn a_folder_loop_cannot_hang_the_name() {
        let mut one = folder(11, "One");
        let mut two = folder(12, "Two");
        one.parent = Some(id(12));
        two.parent = Some(id(11));
        let folders = || vec![one.clone(), two.clone()];
        let before = data(vec![entry_in(1, Some(11), "")], folders());
        let after = data(vec![entry_in(1, Some(11), "changed")], folders());
        assert_eq!(changed_names(&before, &after).len(), 1);
    }
}
