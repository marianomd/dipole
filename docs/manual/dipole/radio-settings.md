### Dipole controls

The Dipole settings section represents custom LP assignments, all five Watch choices, saved **HF Arrow repeat / AM dwell**, **AM scan Normal/Fast and HF AC filter**, Channel SQL policy, the optional ACARS frequency list and the unified **Chip / Calibrated / Adaptive** detector with its parameters. Read from radio before editing; unavailable settings are shown as unsupported rather than invented defaults. The radio's existing HF memory record retains BFO offsets.

Writing uses the radio's supported configuration records and verifies the result. Export a **Dipole custom codeplug** to retain these additions; an ordinary Ferrite codeplug cannot carry every custom field. Backup-format versions and firmware versions are separate, and the guide's update procedure explains downgrade precautions.

Console also edits HF scope Bars, Step and Settle. These use an optional
record: older firmware cannot accept them. A custom codeplug containing these fields requires matching support
before any restore writes begin. Reading or writing these preferences never keys the transmitter.

### Airband display and startup

**MENU 0 7 3 5 — Airband 8.33** chooses ICAO channel names or actual frequencies.
It affects entry and display at the 8.33 kHz step; the default remains ICAO names. **MENU 0 7 3 4 — Colour**
keeps its existing number and shortcut meaning. The owner card can remain visible for eight seconds at
power-on and any key skips it; the ordinary Dipole logo retains its shorter startup.

### Screen, keys and regional defaults

- **MENU 0 7 4 6, Dim:** reduce the backlight to level 1 at the usual backlight timeout, before going dark.
- **MENU 0 7 4 7, Dark after:** Never, 1/5/15/30 minutes or one hour after dimming. Dim defaults Off.
- **MENU 0 9 1 4, PTT B:** keep Slot B or choose Off. Off disables that key; it does not change PTT A.
- The owner e-mail field now holds up to 40 characters; the name and phone fields retain their limits.
- Region includes China, Latin America and the Philippines. Upgrading keeps the region already selected.
  Latin America selects the Americas' broadcast defaults, including 10 kHz MW spacing and FM de-emphasis.

The same controls appear in matching Dipole Console. A wake key restores normal brightness.

### APRS and pictures

APRS **MENU 0 5 6 6** opens Smart beacon settings: Walking, Cycling, Driving or Custom, with slow/fast
speeds and intervals plus turn angle, slope and time. Custom values are retained while using a preset.
The APRS frequency can also use 430–440 MHz; receiver ownership and sharing still apply. Incoming
stations appear in the Heard list while it is open, without moving the cursor.

SSTV offers two pictures to send (slots 0/1) and two received-picture slots (2/3). The receiver can keep
decoding after a lost sync, follows slant from repeated syncs and respects a mode selected manually.
Matching Console shows the same slots and settings.

### Microphones and audio

**MENU 0 8 3, Mic gain** controls the internal microphone. **MENU 0 8 9, Speaker mic gain** sets
the external microphone separately, from 1 to 12 (default 9). The programming link stays quiet while
an external microphone is connected.

**MENU 0 7 5 8, Permit volume** adjusts the talk-permit sequence relative to Beep volume.
**MENU 0 7 5 9, RX noise gate** enables the Beken's FM voice noise gate (default On); it does
not select or replace Chip/Calibrated/Adaptive squelch. The transmission timeout warns 30 seconds
before the configured limit. All three settings are available in matching Console.

Crossband's **Direction** chooses both ways, A to B or B to A. One-way operation listens on the
source and forwards to the destination. Its existing frequency, power and timeout restrictions still apply.
