# Dipole

**Versatile by design. Yours to configure.**

Dipole is customizable firmware for the **Radtel RT-950 Pro**, derived from
[Ferrite](https://github.com/FerriteFW/ferrite), with its own features, roadmap and releases.
Development follows Dipole's needs; changes do not depend on acceptance into Ferrite.
This repository remains a GitHub fork so selected upstream improvements can be incorporated when useful.

Dipole is maintained separately and is not supported by FerriteFW. The original licence and attribution apply.

## Downloads and development status

**Latest published experimental release:** [Dipole 0.9.7-exp.1](https://github.com/marianomd/dipole/releases/tag/v0.9.7-exp.1).
Read its backup, installation and return-to-Ferrite procedure before installing.

**The changes below describe the current development source, not everything in that older download.**
The receive, HF and Zone Watch work has not yet been published in a release.
The comparison baseline is Ferrite **0.9.7**, commit `940dd42`; this is provenance, not Dipole's future version number.

The proposed first independent release is **Dipole 1.0.0-beta.1**, followed by further betas or release
candidates as needed before 1.0.0. Product, Console and storage versions are separate.
See [versioning and release preparation](VERSIONING.md); the proposal has not yet changed the embedded
version, update format or release tooling.

## Changes from Ferrite 0.9.7

### Shortcuts and controls

- **Configurable numeric long presses, LP0-9.** An in-radio assignment list and menu browser can target any
  existing full-menu item, quick setting or submenu. Assignments survive restart and can be reset per key.
  Normal menu restrictions and confirmations still apply.
- **Watch selection preserved by LP4.** The factory shortcut switches Watch off and back to the chosen mode,
  including either zone mode. Assigning MENU 0 1 1 to a custom LP opens its editor without changing the selection.
- **Stable shortcut popups.** Live signal/status redraws no longer erase the centered title toast; adjusting
  the value dismisses it so the new value is visible. The fix has been confirmed on the radio.

### Zone Watch and scanning

- **Two additional Watch modes:** **A+B+C+Zone** and **Zone only**, alongside Off, A+B and A+B+C in MENU 0 1 1.
  They monitor the active channel slot's selected zone in the background while leaving the reference card steady.
  A qualified hit brings the received memory onto that card until reception ends.
- **Reference priority.** Both zone modes revisit the visible reference between zone candidates. Zone only
  gives no Watch turns to the other slots. A matching reference memory is excluded from duplicate candidate visits.
- **Explicit VFO behavior.** A VFO slot listens to its current frequency, without scanning its saved zone or
  sweeping its band. The selected zone and Watch mode are retained; zone searching resumes in channel mode.
- **Zone Watch status and scope.** ZW/ZO indicate the zone search, ZP a pause, and the card shows `watching`
  while searching. Channel headers show total zone membership, such as `Aero-PNA (21)`, retaining the count
  when a long name must be shortened. The count includes members excluded by scan rules.
- **Data and radio ownership respected.** Zone searching pauses for APRS/KISS/Tracker/Pager ownership,
  RF tools, monitor, squelch editing, Low Power Mode and dedicated scans. It excludes skipped, APRS-marked
  and HF-path memories and does not switch the relay. Active zone searching keeps RX awake; Watch and
  Battery Save help explain why Battery Save does not lower its scan rate.
- **Qualified background hits.** Zone Watch records its own hit list and last-hit footer while Home remains
  visible. BACK opens the hits; OK tunes a selected hit. Carrier activity alone is not a qualified hit.
- **Consistent tuning and stop controls.** Manual tuning discards stale candidate updates, restores the
  complete reference and waits 500ms before resuming. BACK returns to a backgrounded dedicated scan or opens
  Watch hits; another BACK stops it. Holding BACK on Home stops the search directly.
- **Dedicated SIDE2 scanning retained.** Channel and VFO-range scanning remain a separate tool. It temporarily
  takes the receiver from Zone Watch without replacing the chosen Watch mode. An explicit BACK stop also
  disables background zone searching so it cannot immediately restart.
- **Complete receive profiles during memory scans.** Each memory applies its AM/NAM/FM/NFM modulation,
  bandwidth, squelch, receive tone and tail settings, including consecutive memories at the same frequency.
  Home layouts and remote receive readback reflect the actual received memory. A held zone hit uses that
  memory's normal transmit checks, offset, tones and RX-only restrictions.
- **Less scan scheduling overhead.** Pending channel requests run before expensive display redraws;
  polling accounts for IO time without catch-up bursts. The listening window restarts when a scan regains
  the receiver after another Watch turn.
- **Guarded early rejection for FM/NFM memory scans.** Both SIDE2 and zone searches can leave a clearly
  quiet channel after two fresh samples, normally around 20ms, instead of the full 28ms window. Borderline
  samples, receiver changes and possible signals take the full qualification path. AM/NAM retain a 70ms
  default and do not use early rejection. Faster movement alone does not establish reception sensitivity.
- **Temporary AM timing control.** MENU 0 1 6 5, **AM dwell (test)**, adjusts AM/NAM checks from 10 to 200ms
  in 5ms steps for measurements. It applies to dedicated and zone scans, resets to 70ms at power-on and
  does not alter saved configuration. Lower values still require reception testing.

### Signal display and HF reception

- **Live scan throughput.** Home and Scan show completed frequency checks per second (`f/s`) after the Watch
  indicator, including reference revisits. The clock remains visible, with a dot for status overflow.
  This measures checks, not unique channels or successfully decoded transmissions.
- **Signal-strength history.** The activity histogram now stores peak received strength in each of its
  32 intervals of 1.875 seconds. S1-S9 occupy 1-9 pixels; S9+10 and above fill the tenth. Carrier/TX eligibility
  is unchanged, so a bar need not create a scan hit. This history uses volatile RAM, not new flash records.
- **Applied squelch indication.** The live editor shows the receiver profile and its applied factory RSSI
  threshold; header and signal updates redraw independently. Original per-band RSSI/noise thresholds and
  qualification remain in use: SQL1-9 are sensitivity levels, not S1-9; SQL0 stays open. Calibration is unchanged.
- **HF retuning click fix.** Continuous SI4732 retunes keep the amplifier powered, preserving muting for
  receiver/mode transitions and failures. The owner confirmed the strong tuning clicks are gone.
- **Predictable held-arrow HF tuning.** Held up/down tuning repeats at 200ms without catch-up bursts;
  taps and knob tuning keep their normal behavior. Remote held keys follow the physical keypad cadence.
- **Visible, cancellable HF SEEK.** The screen reports search frequency and found/no-station/timeout/error
  outcomes, with BACK to cancel. Search uses explicit band limits, MW 9/10kHz spacing and SW antenna settings.
  After stopping at a band edge, a new press starts from the opposite edge. Full-range SW stays on its HF
  receiver path at 1.8MHz rather than being mistaken for MW. Known-station reception checks remain pending.

### Identity and configuration

- **Dipole identity.** A Dipole boot wordmark and About identity replace the Ferrite product presentation,
  retaining the unofficial-derivative notice and required attribution.
- **Versioned Dipole settings.** Identified extensions preserve LP assignments and the additional Watch modes,
  and read older Dipole and baseline upstream records. They use the existing settings area, without a new
  flash region or calibration writes. Future format changes require explicit migration review.
- **Regression and preservation checks.** Added host and simulator coverage includes shortcut routing,
  cold boots, zone transitions, receive profiles, scan timing, display behavior and older state records.
  Radio installations have compared settings, channels, zones, presets, LPs and saved-state CRCs against backups.
  These checks do not replace weak-signal, short-transmission or live data-service reception tests.

## Configure long presses

Open **MENU 0 9 1 3 (System > Keys and lock > Shortcuts)** on the radio.

- Select a digit with **0-9**, up/down, or the knob.
- Press **Right** to browse destinations, then choose the menu item.
- **Star** can assign an entire group or submenu.
- **OK** on the shortcut list runs the selected assignment; **#** restores that digit's factory action.

For **LP8 -> HF mode (MENU 0 3 3)**, open the list and press **8, Right, 3, 3**.
Full behavior and storage details are in [CUSTOMIZATION.md](CUSTOMIZATION.md).

## Console and configuration compatibility

The current standard settings record retains the Ferrite baseline's format. A matching Ferrite Console can
edit normal settings, but its UI and settings/codeplug exports do not include Dipole's LP assignments or
extra Watch modes. A whole-radio flash backup includes the saved custom state. An explicit Watch write from
stock Console selects an ordinary Watch mode; its display cannot represent both Dipole zone modes.

A separate **Dipole Console** is planned for product-aware updates, Dipole release signatures, full custom
settings import/export and future migrations. It has not yet been published; a local upstream Console
checkout is not a Dipole Console release. Firmware settings migrations and Console flash-layout migrations
have different responsibilities, described in [VERSIONING.md](VERSIONING.md#configuration-and-migrations).

Keep a verified whole-radio backup before upgrading or returning to older firmware. Current compatibility
does not promise that future Dipole and Ferrite formats remain interchangeable. See
[storage compatibility](CUSTOMIZATION.md#storage-compatibility-and-upstream-rebases).

## Planned work

These are pending, not features included in the list above:

- Independent firmware version/release tooling and Dipole Console, including custom settings backup/export.
- Controlled AM weak-signal and short-transmission tests, HF SEEK reception checks and live APRS/KISS coexistence tests.
- HF power-line noise filtering and a discoverable independent BFO adjustment.
- Pixel-aligned font/rendering performance investigation and further scan timing measurements.

The detailed checklist, known limitations and validation records are in [DEVELOPMENT-PLAN.md](DEVELOPMENT-PLAN.md).

## Build Dipole

Follow [DEVELOPING.md](DEVELOPING.md) for the pinned Rust toolchain, Python dependencies and ARM tools, then run:

```sh
FERRITE_PRODUCT_NAME=DIPOLE sh tools/build-custom.sh tx
```

The result is `target/ferrite-tx.ffw`. The current build still embeds the inherited version from Cargo.toml;
renaming the download does not change that version. The first independent release must update the embedded
version and manifests together. See [VERSIONING.md](VERSIONING.md#first-independent-release).

This build displays **DIPOLE**, includes the unofficial-build notice and original attribution, and omits
the Ferrite logo. Legacy Rust crate and protocol names remain for now.

Local builds are unsigned. To install one with Ferrite Console, save a current whole-radio backup and choose
**Allow unsigned files** when loading the complete local `.ffw`, which includes the SPI data parts.
Console's offered Ferrite updates belong to the upstream product, not to Dipole's release line.
Dipole does not yet publish a release signed with its own key.

## Upstream relationship

The development remotes are:

- `origin`: [marianomd/dipole](https://github.com/marianomd/dipole)
- `upstream`: [FerriteFW/ferrite](https://github.com/FerriteFW/ferrite)

Keeping the fork and history makes selective integration possible; tracking every Ferrite release is not a
requirement. Before incorporating a change, review its radio behavior, storage formats, flash map and migrations,
then run the appropriate checks in [DEVELOPING.md](DEVELOPING.md). Upstream submission is optional and does not
constrain Dipole's design or release schedule.

Ferrite supplies the original radio platform: three VFO slots, channels and zones, dedicated scanning, APRS,
FM broadcast, HF reception and other tools. Its [documentation repository](https://github.com/FerriteFW/docs)
describes the base firmware; this repository documents Dipole's differences.

## Bugs and contributions

Report Dipole problems and ideas in [this repository's issues](https://github.com/marianomd/dipole/issues).
Include the firmware version/build, the steps you followed and what you expected.
See [CONTRIBUTING.md](CONTRIBUTING.md) for contribution and validation guidance.

## Attribution and licence

Dipole is derived from Ferrite. The original [PolyForm Noncommercial 1.0.0 licence](LICENSE.md),
required notices and [third-party licences](THIRD-PARTY-LICENSES.md) remain in place.
See [TRADEMARKS.md](TRADEMARKS.md) for Ferrite's names and logo policy.

Required Notice: Copyright 2026 Alex Harvey (https://ferritefw.dev)
