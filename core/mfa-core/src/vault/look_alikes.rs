//! Doubles in the vault, found for a warning (TASK-0051). Nothing here shows a secret: it only
//! says which accounts hold the same one.

use crate::otp::OtpRegistry;

use super::folder_merge::{looks_the_same, same_code_source};
use super::model::{EntryId, VaultData};

/// What looks doubled. Every group has at least two members.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct LookAlikes {
    /// Accounts that produce the same codes.
    pub accounts: Vec<Vec<EntryId>>,
    /// Folders with the same name (ignoring case and outer spaces) under the same parent.
    pub folders: Vec<Vec<EntryId>>,
}

impl LookAlikes {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.accounts.is_empty() && self.folders.is_empty()
    }
}

impl VaultData {
    #[must_use]
    pub fn look_alikes(&self, registry: &OtpRegistry) -> LookAlikes {
        LookAlikes {
            accounts: groups(&self.entries, |a, b| same_code_source(a, b, Some(registry))),
            folders: groups(&self.folders, |a, b| {
                a.parent == b.parent && name_key(&a.name) == name_key(&b.name)
            }),
        }
    }
}

impl VaultData {
    /// Accounts inside a group of look-alikes that something newer equals in everything the
    /// person can see. "Newer" is last edited, then created, then later in the list.
    #[must_use]
    pub fn older_exact_copies(&self, registry: &OtpRegistry) -> Vec<EntryId> {
        let rank = |position: usize, entry: &super::model::Entry| {
            (entry.updated_at, entry.created_at, position)
        };
        let mut older = Vec::new();
        for group in self.look_alikes(registry).accounts {
            let members: Vec<(usize, &super::model::Entry)> = group
                .iter()
                .filter_map(|id| self.entries.iter().position(|e| e.id == *id))
                .map(|position| (position, &self.entries[position]))
                .collect();
            for (position, entry) in &members {
                let beaten = members.iter().any(|(other_position, other)| {
                    looks_the_same(entry, other)
                        && rank(*other_position, other) > rank(*position, entry)
                });
                if beaten {
                    older.push(entry.id);
                }
            }
        }
        older
    }
}

fn name_key(name: &str) -> String {
    name.trim().to_lowercase()
}

trait Identified {
    fn id(&self) -> EntryId;
}

impl Identified for super::model::Entry {
    fn id(&self) -> EntryId {
        self.id
    }
}

impl Identified for super::model::Folder {
    fn id(&self) -> EntryId {
        self.id
    }
}

fn groups<T: Identified>(items: &[T], same: impl Fn(&T, &T) -> bool) -> Vec<Vec<EntryId>> {
    let mut found: Vec<Vec<&T>> = Vec::new();
    for item in items {
        match found.iter_mut().find(|group| same(group[0], item)) {
            Some(group) => group.push(item),
            None => found.push(vec![item]),
        }
    }
    found
        .into_iter()
        .filter(|group| group.len() > 1)
        .map(|group| group.iter().map(|item| item.id()).collect())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::otp::OtpRegistry;
    use crate::otp::Params;
    use crate::secret::Secret;
    use crate::vault::model::Folder;
    use crate::vault::test_support::{entry, id};

    fn registry() -> OtpRegistry {
        OtpRegistry::with_builtins()
    }

    fn data_with(entries: Vec<crate::vault::model::Entry>, folders: Vec<Folder>) -> VaultData {
        let mut data = VaultData::empty(0);
        data.entries = entries;
        data.folders = folders;
        data
    }

    fn folder(number: u8, name: &str, parent: Option<u8>) -> Folder {
        Folder {
            id: id(number),
            name: name.into(),
            color: "blue".into(),
            icon: "briefcase".into(),
            icon_image: None,
            parent: parent.map(id),
            created_at: 0,
            updated_at: 0,
            extra: crate::vault::model::Extra::new(),
        }
    }

    fn with_secret(number: u8, secret: &[u8]) -> crate::vault::model::Entry {
        let mut account = entry(number);
        account.secret = Secret::new(secret.to_vec());
        account
    }

    #[test]
    fn an_empty_vault_has_no_look_alikes() {
        assert!(VaultData::empty(0).look_alikes(&registry()).is_empty());
    }

    #[test]
    fn accounts_holding_the_same_secret_are_one_group_even_under_other_names() {
        let mut renamed = with_secret(2, b"same");
        renamed.account = "someone else".into();
        let data = data_with(
            vec![with_secret(1, b"same"), renamed, with_secret(3, b"other")],
            vec![],
        );
        assert_eq!(
            data.look_alikes(&registry()).accounts,
            vec![vec![id(1), id(2)]]
        );
    }

    #[test]
    fn accounts_that_resolved_the_same_count_the_same_even_when_stored_differently() {
        let mut explicit = with_secret(2, b"same");
        explicit.params = Params::new().with("digits", "6");
        let data = data_with(vec![with_secret(1, b"same"), explicit], vec![]);
        assert_eq!(
            data.look_alikes(&registry()).accounts,
            vec![vec![id(1), id(2)]]
        );
    }

    #[test]
    fn accounts_with_different_secrets_are_not_look_alikes() {
        let data = data_with(vec![with_secret(1, b"one"), with_secret(2, b"two")], vec![]);
        assert_eq!(
            data.look_alikes(&registry()).accounts,
            Vec::<Vec<EntryId>>::new()
        );
    }

    #[test]
    fn folders_with_one_name_under_one_parent_are_a_group_regardless_of_case() {
        let data = data_with(
            vec![],
            vec![
                folder(1, "Work", None),
                folder(2, " work ", None),
                folder(3, "Home", None),
            ],
        );
        assert_eq!(
            data.look_alikes(&registry()).folders,
            vec![vec![id(1), id(2)]]
        );
    }

    #[test]
    fn the_same_name_under_different_parents_is_not_a_double() {
        let data = data_with(
            vec![],
            vec![
                folder(1, "A", None),
                folder(2, "B", None),
                folder(3, "Work", Some(1)),
                folder(4, "Work", Some(2)),
            ],
        );
        assert_eq!(
            data.look_alikes(&registry()).folders,
            Vec::<Vec<EntryId>>::new()
        );
    }
    fn edited(number: u8, secret: &[u8], at: i64) -> crate::vault::model::Entry {
        let mut account = with_secret(number, secret);
        account.account = "same account".into();
        account.updated_at = at;
        account
    }

    #[test]
    fn the_older_of_two_identical_accounts_is_the_older_exact_copy() {
        let data = data_with(vec![edited(1, b"s", 20), edited(2, b"s", 10)], vec![]);
        assert_eq!(data.older_exact_copies(&registry()), vec![id(2)]);
    }

    #[test]
    fn accounts_that_differ_in_a_visible_way_are_never_exact_copies() {
        let mut renamed = edited(2, b"s", 10);
        renamed.account = "someone else".into();
        let data = data_with(vec![edited(1, b"s", 20), renamed], vec![]);
        assert_eq!(data.older_exact_copies(&registry()), Vec::<EntryId>::new());
    }

    #[test]
    fn identical_accounts_edited_at_the_same_moment_still_leave_one_to_keep() {
        let data = data_with(vec![edited(1, b"s", 5), edited(2, b"s", 5)], vec![]);
        assert_eq!(data.older_exact_copies(&registry()), vec![id(1)]);
    }

    #[test]
    fn of_three_identical_accounts_only_the_newest_is_not_an_older_copy() {
        let data = data_with(
            vec![
                edited(1, b"s", 10),
                edited(2, b"s", 30),
                edited(3, b"s", 20),
            ],
            vec![],
        );
        let mut older = data.older_exact_copies(&registry());
        older.sort_by_key(ToString::to_string);
        assert_eq!(older, vec![id(1), id(3)]);
    }
}
