# ADR-0044: One notice component with four tones

- Status: accepted
- Date: 2026-12-09
- Related tasks: TASK-0056

## Context
Messages to the person are drawn in many ways: errors as plain red text, "Code copied" as small grey text, warnings and notices each with their own border. Informative messages are easy to miss and the person cannot tell at a glance which ones matter.

## Options considered
1. Restyle each message where it is. Cheap, but the styles drift apart again.
2. One `Notice` component with a tone (info, success, warning, error): tinted background, border, icon and text colour per tone, the ARIA role chosen by the tone.
3. A toast library for transient messages. A new dependency and messages that vanish before they are read.

## Decision
Option 2. `Notice` lives in `components/notice.tsx`. Tones: info (blue), success (green), warning (amber), error (red). Each has an icon as well as a colour, so colour is never the only signal. Colours are design tokens (`--notice-<tone>`, `--notice-<tone>-foreground`) defined for light and dark mode. Roles: `status` for info and success, `alert` for warning and error. A `compact` variant (no border box, a tinted pill) keeps transient feedback such as "Code copied" from moving the layout. The sync state colours and icons (`STATE_COLOR`, `STATE_ICON`) stay the single source for sync states and are reused by the tones where they match.

## Consequences
- Every message looks the same wherever it appears; a new message picks a tone instead of a style.
- Tests that find messages by role keep working (roles are unchanged).
- Inline field errors beside inputs also use `Notice` for consistency; they stay short.
