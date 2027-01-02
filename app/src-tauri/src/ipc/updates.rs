//! Asks GitHub which release is newest (ADR-0056). Desktop only: phones carry no network
//! permission. Nothing from the answer is opened or downloaded; only a version number is kept.

use serde::Serialize;
use ts_rs::TS;

#[cfg(desktop)]
use super::error::IpcError;

#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct UpdateView {
    /// Whether this build can ask at all.
    pub can_check: bool,
    /// The newest released version, if it is newer than the one running.
    pub newer: Option<String>,
}

#[cfg(desktop)]
const RELEASES_API: &str =
    "https://api.github.com/repos/area-51-dev/mfaprovider/releases?per_page=20";
#[cfg(desktop)]
const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
#[cfg(desktop)]
const MAX_ANSWER: usize = 2 * 1024 * 1024;

#[cfg(desktop)]
pub async fn newer_release(current: &str) -> Result<Option<String>, IpcError> {
    let unreachable = |_| IpcError::invalid_input("the releases page could not be reached");
    let client = reqwest::Client::builder()
        .timeout(TIMEOUT)
        .user_agent("mfa-provider")
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(unreachable)?;
    let mut response = client
        .get(RELEASES_API)
        .header("accept", "application/vnd.github+json")
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(unreachable)?;
    let mut answer = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(unreachable)? {
        if answer.len() + chunk.len() > MAX_ANSWER {
            return Err(IpcError::invalid_input("the releases list is too large"));
        }
        answer.extend_from_slice(&chunk);
    }
    newest_after(&answer, current)
        .ok_or_else(|| IpcError::invalid_input("the releases list could not be read"))
}

type Version = (u32, u32, u32);

/// `v1.2.3` or `1.2.3`; anything else is not a release of the app.
fn version(text: &str) -> Option<Version> {
    let mut parts = text.strip_prefix('v').unwrap_or(text).split('.');
    let mut next = || parts.next()?.parse().ok();
    let version = (next()?, next()?, next()?);
    parts.next().is_none().then_some(version)
}

/// The highest published version above `current`. Pre-releases count, since the app has no
/// other kind yet. `None` if the list cannot be read.
fn newest_after(releases: &[u8], current: &str) -> Option<Option<String>> {
    #[derive(serde::Deserialize)]
    struct Release {
        tag_name: String,
        draft: bool,
    }
    let releases: Vec<Release> = serde_json::from_slice(releases).ok()?;
    let current = version(current)?;
    Some(
        releases
            .iter()
            .filter(|release| !release.draft)
            .filter_map(|release| version(&release.tag_name))
            .filter(|found| *found > current)
            .max()
            .map(|(major, minor, patch)| format!("{major}.{minor}.{patch}")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn releases(tags: &[(&str, bool)]) -> Vec<u8> {
        let list: Vec<_> = tags
            .iter()
            .map(|(tag, draft)| serde_json::json!({ "tag_name": tag, "draft": draft }))
            .collect();
        serde_json::to_vec(&list).unwrap()
    }

    #[test]
    fn the_highest_newer_release_is_named_by_number_not_by_text() {
        let list = releases(&[("v0.9.0", false), ("v0.100.0", false), ("v0.17.0", false)]);
        assert_eq!(newest_after(&list, "0.16.0"), Some(Some("0.100.0".into())));
    }

    #[test]
    fn drafts_older_versions_and_other_tags_are_ignored() {
        let list = releases(&[("v9.0.0", true), ("v0.16.0", false), ("nightly", false)]);
        assert_eq!(newest_after(&list, "0.16.0"), Some(None));
    }

    #[test]
    fn an_answer_that_is_not_a_release_list_is_not_taken_as_up_to_date() {
        assert_eq!(
            newest_after(b"{\"message\":\"rate limit\"}", "0.16.0"),
            None
        );
    }
}
