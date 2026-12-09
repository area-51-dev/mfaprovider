//! The activity history as the page sees it (ADR-0043): names and counts only, newest first,
//! and a way to clear it.

use mfa_core::vault::{Clock, Event, Rng, Storage};
use serde::Serialize;
use ts_rs::TS;

use super::error::IpcError;
use super::service::VaultService;

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct HistoryEventView {
    /// When it happened, in milliseconds since 1970.
    #[ts(type = "number")]
    pub at_ms: i64,
    /// "sync", "account", "folder" or "vault".
    pub kind: String,
    /// One line saying what happened.
    pub text: String,
    /// Details, such as what a sync brought in.
    pub lines: Vec<String>,
}

fn view(event: &Event) -> HistoryEventView {
    HistoryEventView {
        at_ms: event.at,
        kind: event.kind.code().to_owned(),
        text: event.text.clone(),
        lines: event.lines.clone(),
    }
}

impl<S: Storage, C: Clock + Clone, R: Rng> VaultService<S, C, R> {
    pub fn history(&mut self) -> Result<Vec<HistoryEventView>, IpcError> {
        self.require_unlocked()?;
        Ok(self
            .session
            .data()?
            .history
            .newest_first()
            .map(view)
            .collect())
    }

    pub fn clear_history(&mut self) -> Result<(), IpcError> {
        self.require_unlocked()?;
        Ok(self.session.edit(|data| data.history.clear())?)
    }
}

#[cfg(test)]
mod tests {
    use super::super::service::test_support::{totp_request, unlocked};

    #[test]
    fn what_was_done_is_listed_newest_first_with_names() {
        let (mut service, _, clock) = unlocked();
        service.add_entry(totp_request("a")).unwrap();
        clock.advance_secs(60);
        service.add_entry(totp_request("b")).unwrap();

        let events = service.history().unwrap();

        let texts: Vec<&str> = events.iter().map(|e| e.text.as_str()).collect();
        assert_eq!(
            texts,
            ["Added account Example · b", "Added account Example · a"]
        );
        assert_eq!(events[0].kind, "account");
        assert!(events[0].at_ms > events[1].at_ms);
    }

    #[test]
    fn a_fresh_vault_has_nothing_in_its_history() {
        let (mut service, _, _) = unlocked();
        assert!(service.history().unwrap().is_empty());
    }

    #[test]
    fn clearing_removes_every_event() {
        let (mut service, _, _) = unlocked();
        service.add_entry(totp_request("a")).unwrap();

        service.clear_history().unwrap();

        assert!(service.history().unwrap().is_empty());
    }

    #[test]
    fn a_locked_vault_shows_no_history() {
        let (mut service, _, _) = unlocked();
        service.lock();
        assert!(service.history().is_err());
        assert!(service.clear_history().is_err());
    }

    #[test]
    fn no_event_holds_the_secret() {
        let (mut service, _, _) = unlocked();
        service.add_entry(totp_request("a")).unwrap();
        let text = format!("{:?}", service.history().unwrap());
        assert!(!text.contains("GEZDGNBVGY3TQOJQ"));
    }
}
