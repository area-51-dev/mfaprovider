# ADR-0062: Codes and secrets are copied and cleared by native code

- Status: accepted
- Date: 2027-01-02
- Related tasks: TASK-0072

## Context
The web view may only touch the clipboard while it has focus, so the timed clear failed when the user had switched to the app they paste into (confirmed by the user on Windows).

## Decision
The shell writes and clears the clipboard: `arboard` on computers, a Kotlin plugin on Android. Copies are marked to stay out of clipboard history and cloud clipboards, as far as the system offers that. A copy is cleared after the chosen time, when the app exits and when the user presses Lock. It is **not** cleared by an automatic lock: minimising the app to paste the code locks it.

## Consequences
+ The clear no longer depends on focus.
- A new dependency on computers. A frozen background process on Android may clear late.
