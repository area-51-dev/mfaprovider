//! The dialog in which the person saves an export file (ADR-0052, TASK-0078). It is opened here
//! so the page never supplies a path the app will write to (ADR-0026), and the encrypted bytes
//! never pass through the page.

use crate::ipc::error::{IpcError, IpcErrorCode};

#[cfg(any(desktop, target_os = "android"))]
const SUGGESTED_NAME: &str = "mfa-provider.mfaexport";

/// Writes `bytes` where the person chose. `None` when the dialog was cancelled; the returned
/// name is only for display.
#[cfg(desktop)]
pub async fn save(window: &tauri::Window, bytes: &[u8]) -> Result<Option<String>, IpcError> {
    let dialog = rfd::AsyncFileDialog::new()
        .set_parent(window)
        .add_filter("Export file", &["mfaexport"])
        .set_title("Where to save the export")
        .set_file_name(SUGGESTED_NAME);
    let Some(file) = dialog.save_file().await else {
        return Ok(None);
    };
    let path = file.path();
    std::fs::write(path, bytes).map_err(|_| IpcError::new(IpcErrorCode::StorageFailed))?;
    Ok(Some(display_name(path)))
}

#[cfg(desktop)]
fn display_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| SUGGESTED_NAME.to_owned())
}

/// Phones use the system's file picker, which hands out a document (ADR-0029).
#[cfg(target_os = "android")]
pub async fn save(window: &tauri::Window, bytes: &[u8]) -> Result<Option<String>, IpcError> {
    use crate::documents::AndroidDocuments;
    use crate::ipc::sync_file::DocumentAccess;
    use tauri::Manager;

    let app = window.app_handle();
    let Some(uri) = crate::documents::pick_export(&app).await else {
        return Ok(None);
    };
    AndroidDocuments::from_app(&app)
        .write(&uri, bytes)
        .map_err(|_| IpcError::new(IpcErrorCode::StorageFailed))?;
    // A document address ends in an opaque id; it is shown as the name and nothing else.
    Ok(Some(
        uri.rsplit('/')
            .next()
            .filter(|last| !last.is_empty())
            .unwrap_or(SUGGESTED_NAME)
            .to_owned(),
    ))
}

#[cfg(all(mobile, not(target_os = "android")))]
pub async fn save(_window: &tauri::Window, _bytes: &[u8]) -> Result<Option<String>, IpcError> {
    Ok(None)
}
