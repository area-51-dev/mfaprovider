package dev.area51.mfaprovider

import android.app.Activity
import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import android.os.Build
import android.os.PersistableBundle
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@InvokeArg
class TextArgs {
  lateinit var text: String
}

/** Puts codes and secrets on the clipboard, marked sensitive, and takes them off. Rust only. */
@TauriPlugin
class ClipboardPlugin(private val host: Activity) : Plugin(host) {
  private val clipboard: ClipboardManager
    get() = host.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager

  @Command
  fun copy(invoke: Invoke) {
    val clip = ClipData.newPlainText("", invoke.parseArgs(TextArgs::class.java).text)
    val key =
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) ClipDescription.EXTRA_IS_SENSITIVE
      else "android.content.extra.IS_SENSITIVE"
    clip.description.extras = PersistableBundle().apply { putBoolean(key, true) }
    clipboard.setPrimaryClip(clip)
    invoke.resolve()
  }

  /** In the background Android shows no clip at all, which counts as "may still hold it". */
  @Command
  fun mayHold(invoke: Invoke) {
    val text = invoke.parseArgs(TextArgs::class.java).text
    val current = clipboard.primaryClip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.text
    invoke.resolve(JSObject().put("mayHold", current == null || current.toString() == text))
  }

  @Command
  fun clear(invoke: Invoke) {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
      clipboard.clearPrimaryClip()
    } else {
      clipboard.setPrimaryClip(ClipData.newPlainText("", ""))
    }
    invoke.resolve()
  }
}
