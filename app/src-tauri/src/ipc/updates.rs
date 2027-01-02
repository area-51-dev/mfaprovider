//! Finds the newest release (ADR-0056) and installs it when the user agrees (ADR-0061). Desktop
//! only: phones carry no network permission.
//!
//! The release list and the update manifest are not signed, so nothing in them is trusted beyond
//! this: a package is only taken from the project's own release of that version, and only run if
//! it carries our signature for that version.

use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct UpdateView {
    /// Whether this build can ask at all.
    pub can_check: bool,
    /// Whether Google Play installed this copy.
    pub from_play: bool,
    /// The newest released version, if it is newer than the one running.
    pub newer: Option<NewerView>,
}

#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct NewerView {
    pub version: String,
    /// The release notes, as plain text.
    pub notes: String,
    /// The package this installation can update itself with; without one the user downloads it.
    pub download: Option<DownloadView>,
}

#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct DownloadView {
    pub file: String,
    #[ts(type = "number")]
    pub size: u64,
}

#[cfg(desktop)]
mod desktop;
#[cfg(desktop)]
pub use desktop::{UPDATE_KEY, install, look};
