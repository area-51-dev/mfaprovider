//! Tells the vault when the computer sleeps or the screen is locked (TASK-0093). Windows sends
//! both as window messages, which Tauri does not pass on.

use tauri::Manager as _;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification,
};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    PBT_APMSUSPEND, WM_POWERBROADCAST, WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK,
};

use mfa_core::vault::SystemEvent;

use crate::ipc::commands::AppState;

const SUBCLASS_ID: usize = 1;

/// Whether the message says the user is leaving: the computer suspends or the session locks.
fn is_leaving(message: u32, wparam: WPARAM) -> bool {
    u32::try_from(wparam).is_ok_and(|reason| {
        (message == WM_POWERBROADCAST && reason == PBT_APMSUSPEND)
            || (message == WM_WTSSESSION_CHANGE && reason == WTS_SESSION_LOCK)
    })
}

/// Call once, on the thread that owns `window`.
pub fn lock_on_suspend(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    let handle: HWND = window.hwnd()?.0.cast();
    // Handed to the window for as long as the process lives, so it is never freed.
    let app = Box::into_raw(Box::new(window.app_handle().clone()));
    // SAFETY: `handle` is this live window, `on_message` has the signature Windows expects, and
    // `app` stays valid for as long as the window can receive messages.
    unsafe {
        SetWindowSubclass(handle, Some(on_message), SUBCLASS_ID, app as usize);
        WTSRegisterSessionNotification(handle, NOTIFY_FOR_THIS_SESSION);
    }
    Ok(())
}

unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    app: usize,
) -> LRESULT {
    if is_leaving(message, wparam) {
        // SAFETY: `app` is the pointer `lock_on_suspend` leaked.
        let app = unsafe { &*(app as *const tauri::AppHandle) };
        if let Some(state) = app.try_state::<AppState>() {
            state.service().notify(SystemEvent::Suspended);
        }
    }
    // SAFETY: passes the message on with the arguments it came with.
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_suspending_and_locking_count_as_leaving() {
        assert!(is_leaving(WM_POWERBROADCAST, PBT_APMSUSPEND as WPARAM));
        assert!(is_leaving(WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK as WPARAM));
        // Resuming (7 and 18) and unlocking (8) are not.
        for other in [
            (WM_POWERBROADCAST, 7),
            (WM_POWERBROADCAST, 18),
            (WM_WTSSESSION_CHANGE, 8),
        ] {
            assert!(!is_leaving(other.0, other.1), "{other:?}");
        }
    }
}
