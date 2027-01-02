//! Opens one of the app's own web pages in the system's browser. The page never supplies the
//! address: callers pass constants.

#[cfg(desktop)]
pub fn open(_app: &tauri::AppHandle, url: &str) -> bool {
    open::that_detached(url).is_ok()
}

/// Whether Google Play installed this copy.
#[cfg(desktop)]
pub fn from_play(_app: &tauri::AppHandle) -> bool {
    false
}

#[cfg(target_os = "android")]
pub use android::{from_play, init, open};

#[cfg(target_os = "android")]
mod android {
    use serde::{Deserialize, Serialize};
    use tauri::plugin::{PluginHandle, TauriPlugin};
    use tauri::{AppHandle, Manager, Runtime};

    const ANDROID_PACKAGE: &str = "dev.area51.mfaprovider";
    const PLUGIN_CLASS: &str = "LinkPlugin";

    struct Handle<R: Runtime>(PluginHandle<R>);

    #[derive(Serialize)]
    struct OpenArgs<'a> {
        url: &'a str,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Source {
        from_play: bool,
    }

    /// Registers the Kotlin plugin; must be added to the builder.
    pub fn init<R: Runtime>() -> TauriPlugin<R> {
        tauri::plugin::Builder::new("links")
            .setup(|app, api| {
                let handle = api.register_android_plugin(ANDROID_PACKAGE, PLUGIN_CLASS)?;
                app.manage(Handle(handle));
                Ok(())
            })
            .build()
    }

    pub fn from_play<R: Runtime>(app: &AppHandle<R>) -> bool {
        app.state::<Handle<R>>()
            .0
            .run_mobile_plugin::<Source>("fromPlay", ())
            .is_ok_and(|source| source.from_play)
    }

    pub fn open<R: Runtime>(app: &AppHandle<R>, url: &str) -> bool {
        app.state::<Handle<R>>()
            .0
            .run_mobile_plugin::<serde::de::IgnoredAny>("open", OpenArgs { url })
            .is_ok()
    }
}
