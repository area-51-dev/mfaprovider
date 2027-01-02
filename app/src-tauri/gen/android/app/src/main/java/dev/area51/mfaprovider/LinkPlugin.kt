package dev.area51.mfaprovider

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Build
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@InvokeArg
class OpenArgs {
  lateinit var url: String
}

/** Hands one of the app's own web pages to the browser. Only the Rust side asks. */
@TauriPlugin
class LinkPlugin(private val host: Activity) : Plugin(host) {
  /** Whether Google Play installed this copy, and so is where its updates come from. */
  @Command
  fun fromPlay(invoke: Invoke) {
    val manager = host.packageManager
    val installer =
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
        manager.getInstallSourceInfo(host.packageName).installingPackageName
      } else {
        @Suppress("DEPRECATION") manager.getInstallerPackageName(host.packageName)
      }
    invoke.resolve(JSObject().put("fromPlay", installer == "com.android.vending"))
  }

  @Command
  fun open(invoke: Invoke) {
    val url = invoke.parseArgs(OpenArgs::class.java).url
    try {
      host.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
      invoke.resolve()
    } catch (error: Exception) {
      invoke.reject("no app can open the page")
    }
  }
}
