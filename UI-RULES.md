# Dipole's UI rules

These rules are adapted from Ferrite for Dipole's independent interface and customisation. Preserve accepted behaviour and stable menu paths; use CUSTOMIZATION.md and VERSIONING.md alongside the inherited manual.

## Hard rules

A branch that breaks one of these isn't merged until it's fixed.

1. **A key means the same thing everywhere.** BACK backs out, hold BACK goes home, MENU is OK and hold MENU opens this screen's options, PTT transmits. Numeric long presses can be assigned in Shortcuts. Option-list shortcuts cycle their values; other targets open their editor or tool. Preserve the default LP4 watch toggle.
2. **Menus never change shape.** A menu number opens the same item in every mode, on every screen. An item that doesn't apply is shown greyed, not hidden. New items go at the end of their group. From 1.0.0, existing numbers stay put until 2.0.
3. **Lists behave alike.** In every list the knob and ▲▼ move the selection, one row a step, and the list wraps at both ends. A level (volume, brightness, 1–10 and the like) stops at its ends instead.
4. **Only destructive actions confirm.** Deleting or overwriting (a channel, a zone, the inbox, a reset) asks first on the shared confirm screen (`screens/confirm.rs`), naming what goes and what's kept: OK (MENU) confirms, BACK cancels. Nothing else asks; a change takes effect as it is made.
5. **Nothing moves on its own.** The active slot, the screen and the selection change only when the user changes them. Zone Watch may temporarily show a detected channel without replacing the saved reference selection. When the user selects Zone after RX = Stay, a completed confirmed reception explicitly updates that reference to the heard memory. Activity shows where it is: on the slot's card, as a toast, in the inbox.
6. **The status bar stays short.** Only the clock, the screen's name, key lock, scan, the inbox count, Bluetooth and the battery, the scan rate in f/s, plus anything that changes what a key does right now. Everything else goes on the Status screen.
7. **Keep overlays stable.** Ordinary toasts are one line for 3 s over the hint bar. Existing live-level editors and loading panels may use their dedicated overlay; background redraws must not erase them.
8. **The screen is 240 × 320 portrait.** Status bar rows 0–19, content 20–299, hint bar 300–319. Nothing draws outside its area. No text is cut off unless it's fitted on purpose (`w::fit`); the simulator's clip check fails otherwise.
9. **Every screen has hints.** The hint bar shows the keys that work on this screen now, as keycaps (`BACK Back`), and only those.
10. **Fonts and colours come from the kit.** JetBrains Mono for text, Ferrite Mono Tight for frequency digits. Colours come from the theme's tokens, and must read in every theme.
11. **One name for one thing.** A thing has the same name on the radio, in the manual and in Dipole Console. A new word for something that already has one is a bug.
12. **Transmit only on PTT.** The documented automatic transmissions (beacons and the like) are the only exceptions. No new default weakens a safety setting.

## Dipole receiver controls

Squelch at MENU 0 9 5 combines Chip, Calibrated and Adaptive in one Method selector. Timing and Learning link to the same settings as the older addresses; stored shortcut identifiers remain valid. Grey adaptive controls outside Adaptive. Live value editors keep on BACK or OK and use * for explicit undo. Returning from an editor must not restart a scanner or scope over an admitted reception.

## Guidance

HF Stations tunes immediately with the knob or up/down; its highlight identifies the playing entry.
SIDE2 cycles AM/USB/LSB/CW and filters the catalogue by the current receiver modulation, combined with Now/All.
Left/right page without tuning, and OK opens HF options. Memories keeps the knob for immediate tuning,
up/down for browsing, and OK to tune its highlighted entry. V/M cycles Radio, Stations,
Memories and Radio; # opens RTTY/FSK from Stations. Stations follows its
Now/All filter; Memories follows its selected zone. Both wrap at their ends. * chooses the station filter
or opens the memory zone picker. BACK returns to the full HF receiver. Hold ABC opens the standard channel
editor on the tuned memory. Browsing another row does not change any menu's channel target. The editor and
its nested menus share that tuned context; moving a zone or renaming never retunes the receiver.
Idle expiry returns menus and editors over HF to their resident receiver view, keeping reception running.
Channel and VFO editors follow Menu timeout, including Off; opening an editor starts a fresh timeout.
Explicit hold BACK still returns to Home.

The RF history shares its 56 samples across Radio HF, Stations and Memories. Radio HF uses compact digits
with the selected tuning digit underlined and places the history to their right; HF options hide the graph.

These are matters of judgement. A reviewer may ask about them.

- **Fewest presses for the common task.** Home first (channel and frequency, no menu), then this channel's settings (MENU), then the full menu (MENU 0).
- **One good way, not an option.** Pick sensible behaviour over adding a setting. A new setting needs a reason a user would give.
- **Number paths are the fast lane.** Rows show their digits, and typing ahead works.
- **Hold a key and turn the knob** for a level (squelch, volume, steps), rather than a menu trip.
- **Fit the screen.** A settings page or an editor fits without scrolling where it can; long lists (channels, the inbox, heard stations) scroll.
- **Status-bar spacing.** Keep 3 px between the visible right-side indicators and 4 px after the battery. The battery stays compact and filled, with an optional 9 px percentage on its left. Measure visible ink, including transparent icon padding; omit the percentage before crowding the clock or required indicators.
- **Calm screens.** Redraw only what changed. No animation for its own sake. A screen looks the same each time it opens.
- **Show the state where it applies:** on the card, the row, the value. Details go one press away, not on the main screen.
- **Looks may vary; behaviour may not.** Home layouts and themes change what you see, never what a key does.
- **Words:** English with Canadian spelling (colour, centre, licence), plain and short. No rule IDs, codes or developer terms on the radio. Use "Dipole Console" for the companion application.

## Before you send it

- [ ] The simulator shots for the screens you touched look right, and nothing else changed (`cargo sim`).
- [ ] The UI tests pass (`just uitest`), and new screens have a journey test.
- [ ] Every string you added fits, and its characters are in the fonts (the tests check both).
- [ ] The manual chapter for the feature says what the screen does.

RTTY/FSK is a receive-only HF terminal at MENU 0 4 6. OK pauses/resumes, hold MENU configures the modem,
up/down scroll text and left/right page while paused, * confirms a RAM-text clear, and BACK returns.
Its knob uses 100 Hz RF tuning, or 10 Hz with SIDE1 held. It reuses the hidden HF list's scratch RAM;
returning to a list rebuilds its filter before displaying entries.
RTTY starts with automatic tone/format acquisition. Tentative characters stay hidden until repeated framing
qualifies; the state names say Searching, Two tones, Possible RTTY or RTTY framing locked, not a confirmed
station identity. Hold MENU selects Setup (new item 6); presets and Manual are there. Existing fine-adjustment
numbers 1–5 remain unchanged and grey outside Manual. Retuning and pausing invalidate old DSP reports.
