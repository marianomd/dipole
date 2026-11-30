Squelch keeps the speaker quiet until a signal meets the selected detector's requirements. Raising SQL is stricter; SQL numbers are **not S-meter units**. RSSI, noise, tones and confirmation times can all matter.

- Hold **SIDE 1 and turn the knob**, or open **MENU 1** / factory **LP 3**, to adjust the active slot's level.
- **BACK or OK keeps** a live edit. **\* Undo** restores the value from when the editor opened.
- SQL 0 and monitor permit open reception. A scan with open squelch can hold on noise.
- **MENU 0 1 6 6 — Channel SQL** defaults to **Ignore**: use the slot's SQL on every memory. **Use** enables each memory's stored override. Values in the memories are retained either way.

### Choose the detector

Open **MENU 0 9 5 — Squelch**. **Method** offers:

| Method | Behaviour |
| --- | --- |
| Chip | The receiver chip decides whether the signal passes. |
| Calibrated | Dipole's software uses the receiver readings and existing factory-derived thresholds. This is the default for new settings. |
| Adaptive | Dipole's software compares readings with a learned quiet noise floor, plus configurable RSSI and noise gates. |

Software AM reception confirms candidates before admitting audio, to reject brief noise bursts. Stricter settings and shorter scan listening windows can miss real weak or short calls: compare using actual traffic before tightening them.

Timing and Learning are inside the same Squelch menu. Adaptive controls are greyed in the other methods. The live editor reports the signal/reference; it does not imply that RSSI alone controls audio.

![Squelch method](../../images/sql-chip.png)
