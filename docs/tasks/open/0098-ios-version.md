# TASK-0098: An iOS version

- Status: open (asked about; not started)
- Created: 2027-01-02
- Updated: 2027-01-02
- Version: —
- Related ADRs: none yet

## Goal
The user asked: "can we also create the iOS version? though i cannot test it at all..."

## Acceptance criteria
- [ ] An ADR says what is shipped, to whom, and what "untested" means for a security app
- [ ] CI builds the app for the iOS simulator on a macOS runner
- [ ] Swift counterparts of the Kotlin plugins: Keychain with Face ID, file access for sync, device code, links
- [ ] Someone has run it on a real iPhone before it is offered to anyone

## Decisions & notes (append-only, dated)
- 2027-01-02: Building needs macOS with Xcode; this Windows machine cannot. Putting it on a
  phone or the App Store needs an Apple Developer Program membership (paid, yearly).
  `links.rs` has no iOS branch yet, so the shell would not compile for iOS today.

## Progress log (append-only, dated)
- 2027-01-02: Recorded.

## Next step
The user decides whether to start with the simulator build in CI.
