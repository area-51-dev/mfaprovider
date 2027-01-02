# ADR-0060: Build on the Tauri 3 alpha

- Status: accepted (user, 2027-01-02: "let's do 2 and give a warning on linux")
- Date: 2027-01-02
- Related tasks: TASK-0096

## Context
Tauri 2 uses the GTK 3 bindings 0.18 on Linux, which bring `glib` 0.18 (a Dependabot alert) and `proc-macro-error` (unmaintained). The user wants no open alerts or warnings before publishing.

## Options considered
1. Publish Windows and Android first; Linux when Tauri 3 is stable.
2. Move to the Tauri 3 alpha now.
3. Keep a patched copy of `glib`; the alert would probably stay.

## Decision
Option 2, against Claude's recommendation of option 1: `tauri` 3.0.0-alpha.7 with `tauri-runtime-wry` and GTK 3. The Linux build warns in the app and on the download page that it is a preview. `tauri-plugin-opener` is replaced by the `open` crate and a small Android plugin, which removes the `zbus` crates.

## Consequences
+ `glib` 0.22, no `proc-macro-error`, no `zbus`; `deny.toml` ignores nothing.
- A security app on pre-release software. Each later alpha can break the build or behaviour.
- Checked so far: Windows builds and starts; the Android debug APK builds. Not checked: Linux (only CI builds it), and behaviour on a phone.
- Follow-up: move to Tauri 3 stable when it appears, and drop the Linux warning.
