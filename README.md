# Dipole

**Versatile by design. Yours to configure.**

Dipole is customizable firmware for the **Radtel RT-950 Pro**, derived from
[Ferrite](https://github.com/FerriteFW/ferrite), with its own features, roadmap and releases.
Development follows Dipole's needs; changes do not depend on acceptance into Ferrite.
This repository remains a GitHub fork so selected upstream improvements can be incorporated when useful.

Dipole is maintained separately and is not supported by FerriteFW. The original licence and attribution apply.

## Downloads and development status

**Published beta:** [Dipole 1.0.0-beta1](https://github.com/marianomd/dipole/releases/tag/dipole-v1.0.0-beta1),
the first independent version, including the changes below. Use [Dipole Console](https://github.com/marianomd/dipole-console/releases)
and read the release's complete backup, installation and return-to-Ferrite procedure before installing.
Keep a verified full SPI backup and the complete prior firmware package; the backup does not contain the MCU firmware.

The comparison baseline is Ferrite **0.9.7**, commit `940dd42`; this records provenance independently of Dipole's version.
Further betas or release candidates can precede 1.0.0. Product, Console and storage versions are separate.
See [versioning and compatibility](VERSIONING.md).

Brief airband AM Zone Watch noise openings and weak/short-call reception remain under investigation;
this beta does not claim to resolve them. The older [0.9.7-exp.1](https://github.com/marianomd/dipole/releases/tag/v0.9.7-exp.1)
is retained for historical reference.

## Current development after beta1

The source is now **1.0.0-beta2** in development. **MENU 0 1 6 6, Channel SQL**, defaults to **Ignore**:
every memory uses its slot's squelch level in fixed receive, dedicated scans and Zone Watch. **Use** enables
the saved per-memory overrides. Normal squelch changes affect the slot without overwriting those memories.
This option is not in the published beta1 image; use a matching Console build to edit the new setting.

## Changes from Ferrite 0.9.7

### Added features

- **Configurable numeric long presses, LP0-9.** Assign any existing menu item, quick setting or submenu
  from an in-radio browser, with saved assignments and individual reset to factory actions.
- **Zone Watch: A+B+C+Zone and Zone only.** Monitor the active channel slot's zone in the background,
  visiting each eligible zone memory once per pass in Zone only, including the visible channel once if it
  belongs to the zone. The main card stays on its reference until a qualified hit arrives.
  Includes zone-search indicators, a background hit list and a last-hit display. In VFO mode it listens
  only to the selected frequency. See [Zone Watch behavior](CUSTOMIZATION.md#zone-watch) for controls and limits.
- **Faster FM/NFM memory scanning.** Dedicated scanning and Zone Watch use a 28ms window, compared with
  the baseline's 70ms memory-scan dwell, and can reject clearly quiet channels early, normally around 20ms.
  Possible signals receive full qualification. AM/NAM keep a 70ms default; weak/short-call capture still
  needs reception testing.
- **Configurable AM scan speed.** MENU 0 1 6 5, **AM dwell (test)**, adjusts the time per AM/NAM frequency
  from 10 to 200ms in 5ms steps for dedicated and zone scans. This is a temporary test setting: it resets
  to 70ms at power-on. Lower values trade listening time for speed and require reception testing.
- **Live scan-speed indicator.** Home and Scan show completed frequency checks per second (`f/s`),
  including reference revisits, while retaining the clock.
- **Zone size on Home.** Channel headers show the zone's total membership, such as `Aero-PNA (21)`.
- **Signal strength in the activity histogram.** The height of each history bar represents its interval's
  peak received signal: S1-S9 use 1-9 pixels and S9+10 fills the tenth.
- **Dipole Console.** Edit all numeric long presses and Watch modes from the computer, back up custom settings
  in versioned `.dipole` codeplugs and verify signed Dipole firmware packages with Dipole's own release key.

### Receive fixes and usability improvements

- **Correct per-memory receive settings while scanning.** Apply each memory's AM/NAM/FM/NFM modulation,
  bandwidth, squelch and receive tone/tail, including memories sharing a frequency. Home and remote
  receive readback show the received memory's settings.
- **Actual squelch threshold display.** The live editor's marker represents the applied RSSI threshold
  instead of an approximate position. Noise and tone conditions still apply; SQL levels remain independent
  of S units and calibration is unchanged.
- **Shortcut toast flicker fixed.** Shortcut title popups, including LP3 Squelch, remain steady while
  the signal meter and other live fields update underneath.
- **Smoother HF tuning.** Avoid the strong amplifier-switching clicks during continuous SI4732 retunes.
  Held-arrow tuning uses a steady 200ms repeat interval.
- **HF SEEK feedback and band handling.** Show the search frequency and explicit completion states,
  allow BACK to cancel, honor band limits and MW 9/10kHz spacing, and restart from the opposite edge on
  the next press at a limit. Known-station reception checks remain pending.

Detailed implementation history and validation records belong in [DEVELOPMENT-PLAN.md](DEVELOPMENT-PLAN.md).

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

[Dipole Console](https://github.com/marianomd/dipole-console) adds our release-key verification, product-aware
package checks, an LP/Watch editor and versioned `.dipole` codeplugs containing custom settings when read.
It imports legacy Ferrite codeplugs. Firmware settings migrations and Console flash-layout migrations have
different responsibilities, described in [VERSIONING.md](VERSIONING.md#configuration-and-migrations).

Keep a verified whole-radio backup before upgrading or returning to older firmware. Current compatibility
does not promise that future Dipole and Ferrite formats remain interchangeable. See
[storage compatibility](CUSTOMIZATION.md#storage-compatibility-and-upstream-rebases).

## Planned work

These are pending, not features included in the list above:

- Controlled AM weak-signal and short-transmission tests, HF SEEK reception checks and live APRS/KISS coexistence tests.
- Optional fast AM signal prechecks, with missed-call and settling measurements before use.
- HF power-line noise filtering and a discoverable independent BFO adjustment.
- Pixel-aligned font/rendering performance investigation and further scan timing measurements.

The detailed checklist, known limitations and validation records are in [DEVELOPMENT-PLAN.md](DEVELOPMENT-PLAN.md).

## Build Dipole

Follow [DEVELOPING.md](DEVELOPING.md) for the pinned Rust toolchain, Python dependencies and ARM tools, then run:

```sh
FERRITE_PRODUCT_NAME=DIPOLE sh tools/build-custom.sh tx
```

The result is `target/ferrite-tx.ffw`, with the version from Cargo.toml embedded in the firmware and manifest.
For release packaging, `tools/release-dipole.sh` builds standard tx and recovery tools and signs them using
an external `DIPOLE_SIGN_KEY`. See [VERSIONING.md](VERSIONING.md#release-preparation).

This build displays **DIPOLE**, includes the unofficial-build notice and original attribution, and omits
the Ferrite logo. Legacy Rust crate and protocol names remain for now.

Local builds are unsigned. To install one with Ferrite Console, save a current whole-radio backup and choose
**Allow unsigned files** when loading the complete local `.ffw`, which includes the SPI data parts.
Console's offered Ferrite updates belong to the upstream product, not to Dipole's release line.
Signed Dipole packages require Dipole Console and the public key in `dipole-minisign.pub`.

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
