### Dipole controls

The Dipole settings section represents custom LP assignments, all five Watch choices, saved **HF Arrow repeat / AM dwell**, **AM scan Normal/Fast and HF AC filter**, Channel SQL policy, the optional ACARS frequency list and the unified **Chip / Calibrated / Adaptive** detector with its parameters. Read from radio before editing; unavailable settings are shown as unsupported rather than invented defaults. The radio's existing HF memory record retains BFO offsets.

Writing uses the radio's supported configuration records and verifies the result. Export a **Dipole custom codeplug** to retain these additions; an ordinary Ferrite codeplug cannot carry every custom field. Backup-format versions and firmware versions are separate, and the guide's update procedure explains downgrade precautions.

With Dipole 1.0.1 and Console 1.0.2, Console also edits HF scope Bars, Step and Settle. These use an optional
record: older firmware cannot accept them. A custom codeplug containing these fields requires matching support
before any restore writes begin. Reading or writing these preferences never keys the transmitter.

### Development source: airband display and startup

After Dipole 1.0.1, **MENU 0 7 3 5 — Airband 8.33** chooses ICAO channel names or actual frequencies.
It affects entry and display at the 8.33 kHz step; the default remains ICAO names. **MENU 0 7 3 4 — Colour**
keeps its existing number and shortcut meaning. The owner card can remain visible for eight seconds at
power-on and any key skips it; the ordinary Dipole logo retains its shorter startup.
