//! The activity history (ADR-0043): what happened on this device, newest last in memory and
//! shown newest first. Kept inside the encrypted vault, never shared by sync. An event holds
//! names and counts only; never a secret or a one-time code.

/// The newest events kept; older ones fall off.
pub const MAX_EVENTS: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    Sync,
    Account,
    Folder,
    Vault,
}

impl EventKind {
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Sync => "sync",
            Self::Account => "account",
            Self::Folder => "folder",
            Self::Vault => "vault",
        }
    }

    /// A kind written by a newer version reads as a general vault event rather than failing.
    pub(super) fn from_code(code: &str) -> Self {
        match code {
            "sync" => Self::Sync,
            "account" => Self::Account,
            "folder" => Self::Folder,
            _ => Self::Vault,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// Unix milliseconds.
    pub at: i64,
    pub kind: EventKind,
    /// One line saying what happened.
    pub text: String,
    /// Detail lines, such as one per sync target.
    pub lines: Vec<String>,
}

impl Event {
    #[must_use]
    pub fn new(at: i64, kind: EventKind, text: impl Into<String>) -> Self {
        Self {
            at,
            kind,
            text: text.into(),
            lines: Vec::new(),
        }
    }

    /// What a sync round did: what came in, what is to be sent, and any notices. A round
    /// that did nothing says so in the text and has no lines.
    pub(super) fn sync_round(
        at: i64,
        verb: &str,
        name: &str,
        came_in: &super::changes::Changes,
        to_send: &super::changes::Changes,
        notices: &[&str],
    ) -> Self {
        let mut lines = Vec::new();
        if !came_in.is_empty() {
            lines.push(format!("Came in: {}", came_in.phrases().join("; ")));
        }
        if !to_send.is_empty() {
            lines.push(format!("To send: {}", to_send.phrases().join("; ")));
        }
        lines.extend(notices.iter().map(|notice| (*notice).to_owned()));
        let text = if lines.is_empty() {
            format!("{verb} {name}: nothing new")
        } else {
            format!("{verb} {name}")
        };
        Self::new(at, EventKind::Sync, text).with_lines(lines)
    }

    #[must_use]
    pub fn with_lines(mut self, lines: Vec<String>) -> Self {
        self.lines = lines;
        self
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct History {
    /// Oldest first.
    events: Vec<Event>,
}

impl History {
    /// A history from stored events, oldest first; only the newest `MAX_EVENTS` are kept.
    #[must_use]
    pub fn from_events(mut events: Vec<Event>) -> Self {
        let surplus = events.len().saturating_sub(MAX_EVENTS);
        events.drain(..surplus);
        Self { events }
    }

    pub fn record(&mut self, event: Event) {
        self.events.push(event);
        let surplus = self.events.len().saturating_sub(MAX_EVENTS);
        self.events.drain(..surplus);
    }

    /// Like [`History::record`], but when the newest event says the same thing the time of
    /// that one is renewed instead, so a sync that finds nothing new, again and again, takes
    /// one line.
    pub fn record_refreshing(&mut self, event: Event) -> bool {
        match self.events.last_mut() {
            Some(last)
                if last.kind == event.kind
                    && last.text == event.text
                    && last.lines == event.lines =>
            {
                last.at = event.at;
                false
            }
            _ => {
                self.record(event);
                true
            }
        }
    }

    pub fn clear(&mut self) {
        self.events.clear();
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.events.len()
    }

    /// Oldest first, as stored.
    #[must_use]
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn newest_first(&self) -> impl Iterator<Item = &Event> {
        self.events.iter().rev()
    }
}

use super::model::{EntryId, VaultData};

impl VaultData {
    pub(super) fn note(&mut self, at: i64, kind: EventKind, text: impl Into<String>) {
        self.history.record(Event::new(at, kind, text));
    }

    /// How the person knows an account, for a history line.
    pub(super) fn account_label(&self, id: EntryId) -> String {
        self.entry(id)
            .map(super::model::Entry::label)
            .filter(|label| !label.is_empty())
            .unwrap_or_else(|| "an account".to_owned())
    }

    pub(super) fn folder_label(&self, id: EntryId) -> String {
        self.folders
            .iter()
            .find(|folder| folder.id == id)
            .map_or_else(|| "a folder".to_owned(), |folder| folder.name.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(at: i64) -> Event {
        Event::new(at, EventKind::Account, format!("event {at}"))
    }

    #[test]
    fn events_are_listed_newest_first() {
        let mut history = History::default();
        history.record(event(1));
        history.record(event(2));
        let times: Vec<i64> = history.newest_first().map(|e| e.at).collect();
        assert_eq!(times, [2, 1]);
    }

    #[test]
    fn only_the_newest_events_are_kept() {
        let mut history = History::default();
        for at in 0..i64::try_from(MAX_EVENTS + 3).unwrap() {
            history.record(event(at));
        }
        assert_eq!(history.len(), MAX_EVENTS);
        assert_eq!(history.events()[0].at, 3);
    }

    #[test]
    fn stored_events_beyond_the_limit_are_trimmed_from_the_old_end() {
        let stored: Vec<Event> = (0..i64::try_from(MAX_EVENTS + 1).unwrap())
            .map(event)
            .collect();
        let history = History::from_events(stored);
        assert_eq!(history.len(), MAX_EVENTS);
        assert_eq!(history.events()[0].at, 1);
    }

    #[test]
    fn an_event_that_repeats_the_newest_only_renews_its_time() {
        let mut history = History::default();
        assert!(history.record_refreshing(event(1)));
        assert!(!history.record_refreshing(Event { at: 2, ..event(1) }));
        assert_eq!(history.len(), 1);
        assert_eq!(history.events()[0].at, 2);
        assert!(history.record_refreshing(event(3)));
        assert_eq!(history.len(), 2);
    }

    #[test]
    fn clearing_empties_the_history() {
        let mut history = History::default();
        history.record(event(1));
        history.clear();
        assert!(history.is_empty());
    }

    #[test]
    fn an_unknown_kind_reads_as_a_vault_event() {
        assert_eq!(EventKind::from_code("from-the-future"), EventKind::Vault);
        assert_eq!(
            EventKind::from_code(EventKind::Sync.code()),
            EventKind::Sync
        );
    }
}
