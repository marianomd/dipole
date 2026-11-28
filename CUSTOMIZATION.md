# Dipole: configurable long presses

This is an unofficial, noncommercial customization of Ferrite, based on upstream commit
`940dd42` (0.9.7). It is not supported by FerriteFW. The original copyright and
PolyForm Noncommercial 1.0.0 licence apply; see LICENSE.md and TRADEMARKS.md.

## Assign a numeric long press

Open **MENU 0 9 1 3 (System > Keys and lock > Shortcuts)**.

- The list shows all ten numeric long presses, with the current target for each.
- Pick a digit with **0-9**, **up/down**, or the knob.
- **Right** opens the target picker. It mirrors the actual MENU 0 tree.
- The **Quick settings** entry below the nine full-menu groups also offers MENU 1-9. These targets
  open their editors; a whole Quick settings page can be assigned with Star.
- **OK**, **Right**, or a menu digit enters a group/list; OK or the digit on a leaf assigns it.
- **Star** assigns the highlighted item, including an entire group or submenu.
- **BACK/Left** goes up in the picker. Leaving without assigning keeps the old binding.
- Back on the list, **OK** runs the selected shortcut; **#** restores its factory action.

For **LP8 -> MENU 0 3 3 (HF mode)**: open the list, press **8, Right, 3, 3**.
Return home and hold **8**. A dot marks a customized binding; the footer shows its full menu path.

Assignments survive power cycles. Radios without saved assignments keep the factory shortcuts.
Short numeric presses still enter frequencies or channel numbers.

## Behavior rules

- **LP-1:** Each home numeric long press can target any current MENU 0 item or quick setting. The list, popup and quick
  help reflect the binding. Zero means the original factory action, restored independently per digit.
- **LP-2:** The picker only browses; it never runs a tool or changes a value. Invoking a tool uses normal
  menu routing and checks. A scalar setting opens its containing list on that row without toggling it.
  Lock, channel-only mode, Low Power Mode, target-specific restrictions and confirmations still apply.
- **LP-3:** Ten packed u16 paths are appended to the local app-state record (20 bytes). Existing byte offsets
  stay unchanged. Missing, malformed or unavailable paths fall back to the factory action.
- **LP-4:** Those 20 bytes are local to the radio's app state in flash. The settings record exported to Console
  keeps the upstream format and length, and ordinary settings writes preserve LP assignments. Use a
  Console matching the upstream firmware version. Its Settings screen and settings/codeplug exports do
  not include the custom LP assignments; a whole-radio flash backup does. A PC-based LP editor would
  need a Console extension and a dedicated firmware interface to read/write these assignments.

## Receive fixes under development

Channel/zone scans apply each memory's AM/FM/NFM mode, squelch and receive tone/tail, including when two memories
share a frequency. The reference settings are preserved for returning from the scan.

Dipole's squelch levels 1-9 now mean S1-S9 on its live S-meter; 0 remains always open. Noise and receive tones
still apply, and the calibrated opening/closing hysteresis prevents chatter. The blue line shows the applied
RSSI opening threshold. The calibration sector is read, never rewritten by this change.

Saved SQL numbers are retained but use this new scale: for example, SQL6 now opens from S6 instead of the
lower factory-calibrated threshold. Choose the desired S level after installing this development build.

Continuous SI4732 retuning keeps the amplifier powered. Receiver/mode transitions, failures and returning from
TX retain their muting. The owner confirmed the strong retuning clicks are gone on the radio.

Holding Up/Down to tune in HF uses a first repeat after 400 ms, then a 200 ms cadence in the keyboard scheduler.
Each repeat schedules the next from its actual dispatch; late UI processing never produces a catch-up burst.
There is no second timer filtering 100 ms events. Options navigation and Left/Right step selection retain normal
keyboard repetition. Short presses and the dial keep their existing behavior. Receiver/audio timing is measured
separately from this input cadence; the bench build records the last 16 HF command start/end times in RAM.

AM SEEK (hold 3 up, hold 1 down) shows the current search frequency and supports BACK to cancel while staying
in HF. Completion distinguishes a found station, the band edge with no station, timeout, cancellation and a
receiver error. MW searches respect an explicitly selected 9/10 kHz step; finer steps use the regional raster.
LW and recognized shortwave broadcast bands use their own search limits. Progress stays in RAM, and only the
final frequency is saved. These receive changes add no persistent fields or flash regions.

## Storage compatibility and upstream rebases

This implementation is tested against upstream 0.9.7 at `940dd42`. The combined settings/state payload grows
from 593 to 613 bytes within the existing 1024-byte limit and settings sectors. It allocates no new flash region.

**Known limitation:** the 20-byte LP extension currently shares app-state version 2 with upstream. If upstream
adds fields at that position, saved records can be interpreted incorrectly after a rebase, even if Git merges
the source without a conflict. The current tests establish compatibility with this base, not future formats.

Before rebasing onto state-format changes, replace this shared tail with a separately identified, versioned
Dipole record and an explicit migration. Its flash allocation must be checked against upstream's map; if that
map changes, the build/checks must stop until the allocation and migration are reviewed. A currently free
address is not a permanent reservation. Tests must cover old upstream, old Dipole and new records.

## Build and verification

Use the toolchain in rust-toolchain.toml and the setup in DEVELOPING.md.
Run **FERRITE_PRODUCT_NAME=DIPOLE sh tools/build-custom.sh tx** for the unofficial radio image.
It identifies itself as DIPOLE, keeps the unofficial marker and attribution, and omits the Ferrite logo.
The build script takes the name from FERRITE_PRODUCT_NAME so another name needs no source changes.

The implementation includes host tests for every picker page, routing and restrictions, old app-state
records and malformed paths; simulator journeys save through the flash store and cold-boot the result.
Run `cargo test -p ferrite-app --lib` and `cargo test -p ferrite-sim --test shortcuts`.
Set `LP_SCREENSHOT_DIR` when running the latter to save screenshots of the assignment journey.
