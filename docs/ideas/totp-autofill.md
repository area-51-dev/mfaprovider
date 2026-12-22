# Idea: autofill TOTP codes into other apps and browsers

- Status: idea, not committed (no task, no ADR yet)
- Created: 2026-12-22
- Discussed: 2026-12-22 (session with the user)

## The idea

Tell the operating system that this app is a password manager, so that when the user logs into a site (e.g. gandi.net) and reaches the two-factor field, the app can supply the current code for the matching account and it gets filled in automatically — after the user has identified themselves to the app (unlock/biometrics). The code for "gandi" would be suggested for the gandi.net page.

## Findings (2026-12-22)

Note: web research at the time returned no usable results; the platform details below are from prior knowledge and **must be verified against current documentation before any build**. In particular, whether Google has shipped a TOTP autofill hook on Android since is unknown.

### The premise does not hold on our platforms

The "OS knows this app is a password manager and lets it fill codes" mechanism exists today only on **Apple's AutoFill** (iOS/macOS): password managers ship an AutoFill provider extension and Safari/apps request codes from it (1Password, Bitwarden do this). We do not target iOS yet.

- **Windows**: there is no OS-level autofill API for third-party apps. The "Credential Manager" in Control Panel is Windows' own vault, unrelated. Every desktop password manager fills browser fields through a **browser extension** (with a native-messaging bridge to the app), not through an OS feature. So filling Chrome/Edge on gandi.net would require building a companion extension: a large, security-sensitive project of its own (the extension sees every page the user visits).
- **Android**: there is an Autofill Framework — apps can register as an `AutofillService` (this is how password managers fill password fields), and the service learns the requesting app's package name. But the framework has **no standard "this field is a TOTP code" marker**: websites and apps must announce fillable fields, and the web's `autocomplete="one-time-code"` (WebOTP) is wired to **SMS** codes, not TOTP from an authenticator. A 2FA field on a site would not identify itself to us. Registering as the system autofill service is also a large trust ask that collides with the user's existing password manager, and Google Play scrutinises autofill services heavily.

### Domain matching

"Fetch the code for gandi.net" requires knowing the *other* app's URL or package. That information only arrives through the hooks above (browser extension → URL; autofill service → package name). Without them, matching by domain is guesswork; reading foreground window titles on Windows is unreliable and a privacy problem in itself.

### What is practical instead, in order of effort

1. **Copy → paste** (what we have): universal, zero permissions. TASK-0072 (native clipboard) polishes it.
2. **Android code widget** (TASK-0046, already a task): the code sits on the home screen, tap to copy. Removes most of the friction without new permissions.
3. **Desktop global hotkey** (later): a hotkey copies the code of the account the user searched or selected. No domain matching, but fast.
4. **Browser extension companion** (post-1.0, own ADR and threat model): the only true "autofill the gandi code" on Windows. Big scope.
5. **Android autofill service** (speculative): worth revisiting only if Google or Play ships a real TOTP autofill hook; verify current docs first.

### Security notes for any channel

An on-demand "give me the code" channel means the app must still require unlock/biometrics per request (or a short, explicit grace period), and the code must never sit anywhere readable without authentication. The vault-unlock design covers this, but whichever channel is chosen would need a new entry in `docs/threat-model.md`.

## Open questions before this becomes a task

- Current state of Android autofill for one-time codes (has Google added a TOTP hook? does Play policy allow an authenticator app as autofill service?).
- Whether a browser-extension companion is acceptable scope after 1.0, and what its threat model would look like.
- Whether the iOS AutoFill route matters if an iOS app is ever built.