//! Copies codes and secrets to the system clipboard and takes them off again (ADR-0062). The web
//! view cannot: it may only touch the clipboard while it has the focus.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use tauri::{AppHandle, Manager as _};
use zeroize::Zeroizing;

/// The system's clipboard, as far as clearing a copy needs it.
trait SystemClipboard: Send {
    /// Puts `text` there, marked to stay out of histories where the system knows such a mark.
    fn put(&mut self, text: &str) -> bool;
    /// `false` only if it can be seen that something else is there now.
    fn may_still_hold(&mut self, text: &str) -> bool;
    fn empty(&mut self);
}

/// The copy that is still to be cleared.
struct Copies<C> {
    clipboard: C,
    made: u64,
    held: Option<Zeroizing<String>>,
}

impl<C: SystemClipboard> Copies<C> {
    const fn new(clipboard: C) -> Self {
        Self {
            clipboard,
            made: 0,
            held: None,
        }
    }

    /// The number of this copy, to clear it by; `None` if nothing was copied.
    fn copy(&mut self, text: Zeroizing<String>) -> Option<u64> {
        if !self.clipboard.put(&text) {
            return None;
        }
        self.made += 1;
        self.held = Some(text);
        Some(self.made)
    }

    /// Clears the copy with this number, unless a later one replaced it.
    fn expire(&mut self, number: u64) {
        if number == self.made {
            self.clear();
        }
    }

    fn clear(&mut self) {
        if let Some(text) = self.held.take()
            && self.clipboard.may_still_hold(&text)
        {
            self.clipboard.empty();
        }
    }
}

pub struct ClipboardState(Mutex<Copies<platform::Clipboard>>);

/// Call once at start.
pub fn manage(app: &AppHandle) {
    let clipboard = platform::Clipboard::new(app);
    app.manage(ClipboardState(Mutex::new(Copies::new(clipboard))));
}

/// Copies `text` and clears it after `clear_after`. `false` if the system refused the copy.
pub fn copy(app: &AppHandle, text: Zeroizing<String>, clear_after: Duration) -> bool {
    let Some(number) = with(app, |copies| copies.copy(text)).flatten() else {
        return false;
    };
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(clear_after);
        with(&app, |copies| copies.expire(number));
    });
    true
}

/// Takes the app's copy off the clipboard now, if it is still there.
pub fn clear(app: &AppHandle) {
    with(app, Copies::clear);
}

fn with<T>(
    app: &AppHandle,
    action: impl FnOnce(&mut Copies<platform::Clipboard>) -> T,
) -> Option<T> {
    let state = app.try_state::<ClipboardState>()?;
    let mut copies = state.0.lock().unwrap_or_else(PoisonError::into_inner);
    Some(action(&mut copies))
}

#[cfg(desktop)]
mod platform {
    use super::SystemClipboard;

    /// Kept open for the life of the app: on Linux the copy is gone once its owner is.
    pub struct Clipboard(Option<arboard::Clipboard>);

    impl Clipboard {
        pub fn new(_app: &tauri::AppHandle) -> Self {
            Self(None)
        }

        fn open(&mut self) -> Option<&mut arboard::Clipboard> {
            if self.0.is_none() {
                self.0 = arboard::Clipboard::new().ok();
            }
            self.0.as_mut()
        }
    }

    impl SystemClipboard for Clipboard {
        fn put(&mut self, text: &str) -> bool {
            let Some(clipboard) = self.open() else {
                return false;
            };
            let set = clipboard.set();
            #[cfg(windows)]
            let set = {
                use arboard::SetExtWindows as _;
                set.exclude_from_history()
                    .exclude_from_cloud()
                    .exclude_from_monitoring()
            };
            #[cfg(target_os = "linux")]
            let set = {
                use arboard::SetExtLinux as _;
                set.exclude_from_history()
            };
            set.text(text).is_ok()
        }

        fn may_still_hold(&mut self, text: &str) -> bool {
            let Some(clipboard) = self.open() else {
                return true;
            };
            match clipboard.get_text() {
                Ok(current) => zeroize::Zeroizing::new(current).as_str() == text,
                // Something that is not text, so not ours.
                Err(arboard::Error::ContentNotAvailable) => false,
                Err(_) => true,
            }
        }

        fn empty(&mut self) {
            if let Some(clipboard) = self.open() {
                // There is nothing more to do if the system refuses.
                let _ = clipboard.clear();
            }
        }
    }
}

#[cfg(target_os = "android")]
pub use platform::init;

#[cfg(target_os = "android")]
mod platform {
    use serde::{Deserialize, Serialize};
    use tauri::plugin::{PluginHandle, TauriPlugin};
    use tauri::{AppHandle, Manager as _, Runtime};

    use super::SystemClipboard;

    const ANDROID_PACKAGE: &str = "dev.area51.mfaprovider";
    const PLUGIN_CLASS: &str = "ClipboardPlugin";

    struct Handle<R: Runtime>(PluginHandle<R>);

    #[derive(Serialize)]
    struct TextArgs<'a> {
        text: &'a str,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Held {
        may_hold: bool,
    }

    /// Registers the Kotlin plugin; must be added to the builder.
    pub fn init<R: Runtime>() -> TauriPlugin<R> {
        tauri::plugin::Builder::new("clipboard")
            .setup(|app, api| {
                let handle = api.register_android_plugin(ANDROID_PACKAGE, PLUGIN_CLASS)?;
                app.manage(Handle(handle));
                Ok(())
            })
            .build()
    }

    pub struct Clipboard(AppHandle);

    impl Clipboard {
        pub fn new(app: &AppHandle) -> Self {
            Self(app.clone())
        }

        fn run<T: serde::de::DeserializeOwned>(
            &self,
            command: &str,
            args: impl Serialize,
        ) -> Option<T> {
            run_plugin(&self.0, command, args)
        }
    }

    /// Generic so that the runtime is whichever the app handle has.
    fn run_plugin<R: Runtime, T: serde::de::DeserializeOwned>(
        app: &AppHandle<R>,
        command: &str,
        args: impl Serialize,
    ) -> Option<T> {
        app.state::<Handle<R>>()
            .0
            .run_mobile_plugin(command, args)
            .ok()
    }

    impl SystemClipboard for Clipboard {
        fn put(&mut self, text: &str) -> bool {
            self.run::<serde::de::IgnoredAny>("copy", TextArgs { text })
                .is_some()
        }

        fn may_still_hold(&mut self, text: &str) -> bool {
            self.run::<Held>("mayHold", TextArgs { text })
                .is_none_or(|held| held.may_hold)
        }

        fn empty(&mut self) {
            let _ = self.run::<serde::de::IgnoredAny>("clear", ());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        content: String,
        unreadable: bool,
    }

    impl SystemClipboard for Fake {
        fn put(&mut self, text: &str) -> bool {
            text.clone_into(&mut self.content);
            true
        }

        fn may_still_hold(&mut self, text: &str) -> bool {
            self.unreadable || self.content == text
        }

        fn empty(&mut self) {
            self.content.clear();
        }
    }

    fn copied(text: &str) -> (Copies<Fake>, u64) {
        let mut copies = Copies::new(Fake::default());
        let number = copies.copy(Zeroizing::new(text.to_owned())).unwrap();
        (copies, number)
    }

    #[test]
    fn a_copy_is_cleared_when_its_time_is_up() {
        let (mut copies, number) = copied("123456");
        copies.expire(number);
        assert_eq!(copies.clipboard.content, "");
    }

    #[test]
    fn the_time_of_an_earlier_copy_does_not_clear_a_later_one() {
        let (mut copies, first) = copied("111111");
        copies.copy(Zeroizing::new("222222".to_owned())).unwrap();
        copies.expire(first);
        assert_eq!(copies.clipboard.content, "222222");
    }

    #[test]
    fn what_someone_else_copied_since_stays() {
        let (mut copies, _) = copied("123456");
        copies.clipboard.content = "a shopping list".to_owned();
        copies.clear();
        assert_eq!(copies.clipboard.content, "a shopping list");
    }

    #[test]
    fn a_clipboard_that_cannot_be_read_is_cleared_anyway() {
        let (mut copies, _) = copied("123456");
        copies.clipboard.unreadable = true;
        copies.clear();
        assert_eq!(copies.clipboard.content, "");
    }
}
