//! Opens one of the app's own web pages in the system's browser. The page never supplies the
//! address: callers pass constants.

#[cfg(desktop)]
pub fn open(_app: &tauri::AppHandle, url: &str) -> bool {
    open::that_detached(url).is_ok()
}

#[cfg(target_os = "android")]
pub use android::{init, open};

#[cfg(target_os = "android")]
mod android {
    use serde::Serialize;
    use tauri::plugin::{PluginHandle, TauriPlugin};
    use tauri::{AppHandle, Manager, Runtime};

    const ANDROID_PACKAGE: &str = "dev.area51.mfaprovider";
    const PLUGIN_CLASS: &str = "LinkPlugin";

    struct Handle<R: Runtime>(PluginHandle<R>);

    #[derive(Serialize)]
    struct OpenArgs<'a> {
        url: &'a str,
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

    pub fn open<R: Runtime>(app: &AppHandle<R>, url: &str) -> bool {
        app.state::<Handle<R>>()
            .0
            .run_mobile_plugin::<serde::de::IgnoredAny>("open", OpenArgs { url })
            .is_ok()
    }
}
