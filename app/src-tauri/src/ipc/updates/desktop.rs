//! Reads the release list and runs a signed update.

use tauri::{AppHandle, Manager, ipc::Channel};
use tauri_plugin_updater::{Update, UpdaterExt};

use super::super::commands::AppState;
use super::super::error::IpcError;
use super::{DownloadView, NewerView, UpdateView};

const RELEASES_API: &str =
    "https://api.github.com/repos/area-51-dev/mfaprovider/releases?per_page=20";
const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
const MAX_ANSWER: usize = 2 * 1024 * 1024;

/// The public half of the key releases are signed with. Empty until there is one, and then
/// the app only points at the downloads page.
pub const UPDATE_KEY: &str = include_str!("../../../update-key.pub");

pub async fn look(app: &AppHandle) -> Result<UpdateView, IpcError> {
    let newer = match newest_release(app).await? {
        Some(release) => Some(describe(app, release).await),
        None => None,
    };
    Ok(UpdateView {
        can_check: true,
        from_play: false,
        newer,
    })
}

/// Installs `version`, the one the user agreed to, and restarts the app. The vault is locked
/// before the installer runs. On Windows the installer ends this process itself.
pub async fn install(
    app: &AppHandle,
    version: &str,
    progress: Channel<u8>,
) -> Result<(), IpcError> {
    let release = newest_release(app)
        .await?
        .filter(|release| release.version == version)
        .ok_or_else(|| IpcError::invalid_input("that version is no longer the newest"))?;
    let update = signed_update(app, &release)
        .await
        .ok_or_else(|| IpcError::invalid_input("this release cannot be installed from here"))?;
    let bytes = download(&update, progress).await?;
    app.state::<AppState>().service().lock();
    update
        .install(bytes)
        .map_err(|_| IpcError::invalid_input("the update could not be installed"))?;
    app.restart()
}

async fn describe(app: &AppHandle, release: Release) -> NewerView {
    let download = signed_update(app, &release)
        .await
        .and_then(|update| package(&release, update.download_url.as_str()));
    NewerView {
        version: release.version,
        notes: release.notes,
        download,
    }
}

/// The release's package for this installation, if it can be installed from here.
async fn signed_update(app: &AppHandle, release: &Release) -> Option<Update> {
    if UPDATE_KEY.trim().is_empty() {
        return None;
    }
    let manifest = format!("{}latest.json", release.downloads()).parse().ok()?;
    let updater = app.updater_builder().endpoints(vec![manifest]).ok()?;
    let update = updater.build().ok()?.check().await.ok()??;
    (update.version == release.version && package(release, update.download_url.as_str()).is_some())
        .then_some(update)
}

/// The package's bytes; the plugin refuses them if the signature does not match.
async fn download(update: &Update, progress: Channel<u8>) -> Result<Vec<u8>, IpcError> {
    let mut received = 0_u64;
    update
        .download(
            |chunk, total| {
                received += chunk as u64;
                if let Some(total) = total.filter(|total| *total > 0) {
                    let percent = (received.saturating_mul(100) / total).min(100);
                    // A progress message that cannot be delivered changes nothing.
                    let _ = progress.send(percent as u8);
                }
            },
            || {},
        )
        .await
        .map_err(|_| IpcError::invalid_input("the download failed or its signature is not ours"))
}

async fn newest_release(app: &AppHandle) -> Result<Option<Release>, IpcError> {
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
    newest_after(&answer, &app.package_info().version.to_string())
        .ok_or_else(|| IpcError::invalid_input("the releases list could not be read"))
}

const DOWNLOADS: &str = "https://github.com/area-51-dev/mfaprovider/releases/download/";

#[derive(Debug, PartialEq, Eq)]
struct Release {
    tag: String,
    version: String,
    notes: String,
    /// File names and sizes.
    assets: Vec<(String, u64)>,
}

impl Release {
    fn downloads(&self) -> String {
        format!("{DOWNLOADS}{}/", self.tag)
    }
}

/// What the file at `url` is, if it is one of this release's own files.
fn package(release: &Release, url: &str) -> Option<DownloadView> {
    let name = url.strip_prefix(&release.downloads())?;
    let (file, size) = release.assets.iter().find(|(file, _)| file == name)?;
    Some(DownloadView {
        file: file.clone(),
        size: *size,
    })
}

type Version = (u32, u32, u32);

/// `v1.2.3` or `1.2.3`; anything else is not a release of the app.
fn version(text: &str) -> Option<Version> {
    let mut parts = text.strip_prefix('v').unwrap_or(text).split('.');
    let mut next = || parts.next()?.parse().ok();
    let version = (next()?, next()?, next()?);
    parts.next().is_none().then_some(version)
}

/// The highest published release above `current`. Pre-releases count, since the app has no
/// other kind yet. `None` if the list cannot be read.
fn newest_after(releases: &[u8], current: &str) -> Option<Option<Release>> {
    #[derive(serde::Deserialize)]
    struct Listed {
        tag_name: String,
        draft: bool,
        body: Option<String>,
        #[serde(default)]
        assets: Vec<Asset>,
    }
    #[derive(serde::Deserialize)]
    struct Asset {
        name: String,
        size: u64,
    }
    let releases: Vec<Listed> = serde_json::from_slice(releases).ok()?;
    let current = version(current)?;
    Some(
        releases
            .into_iter()
            .filter(|listed| !listed.draft)
            .filter_map(|listed| Some((version(&listed.tag_name)?, listed)))
            .filter(|(found, _)| *found > current)
            .max_by_key(|(found, _)| *found)
            .map(|((major, minor, patch), listed)| Release {
                tag: listed.tag_name,
                version: format!("{major}.{minor}.{patch}"),
                notes: listed.body.unwrap_or_default(),
                assets: listed
                    .assets
                    .into_iter()
                    .map(|asset| (asset.name, asset.size))
                    .collect(),
            }),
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
        let found = newest_after(&list, "0.16.0").unwrap().unwrap();
        assert_eq!(found.version, "0.100.0");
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

    #[test]
    fn only_a_file_of_that_release_in_our_repository_is_taken() {
        let release = Release {
            tag: "v1.2.0".into(),
            version: "1.2.0".into(),
            notes: String::new(),
            assets: vec![("app.deb".into(), 42)],
        };
        let own = format!("{DOWNLOADS}v1.2.0/app.deb");
        assert_eq!(package(&release, &own).map(|found| found.size), Some(42));

        for other in [
            format!("{DOWNLOADS}v1.1.0/app.deb"),
            format!("{DOWNLOADS}v1.2.0/other.deb"),
            format!("{DOWNLOADS}v1.2.0/../v1.1.0/app.deb"),
            "https://example.org/app.deb".to_owned(),
        ] {
            assert_eq!(package(&release, &other), None, "{other}");
        }
    }
}
