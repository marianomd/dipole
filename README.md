<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo/dipole-lockup-dark.svg">
    <img alt="Dipole" src="assets/logo/dipole-lockup-light.svg" width="420">
  </picture>
</p>

<p align="center"><b>Versatile by design. Yours to configure.</b></p>

Dipole builds on [Ferrite](https://github.com/FerriteFW/ferrite) for the **Radtel RT-950 Pro**, keeping up
with its fixes and improvements while adding more ways to customize your radio.

It adds a layer of customization: assignable shortcuts, Zone Watch, receiver controls and display options,
while continuing to incorporate improvements from Ferrite.

Dipole 1.2.0 is **up to date with Ferrite 0.9.14**, including its tuning, APRS, storage and reliability
improvements. Dipole retains its receiver controls, Zone Watch, HF browser, shortcuts, themes and scopes.
Release notes name the included Ferrite version and explain any replaced behaviour;
see [source compatibility](VERSIONING.md#ferrite-0914-integration).

## Downloads

### Console online

**[Open Dipole Console in your browser](https://marianomd.github.io/dipole-console/)**

Use desktop **Chrome or Edge** to connect by programming cable or Bluetooth.
The online Console follows the latest **development build**. The downloads below include the exact
firmware for the published release.

### Release downloads

**Current release:** [Dipole 1.2.0](https://github.com/marianomd/dipole/releases/tag/dipole-v1.2.0).
**Windows:** download [Dipole Console 1.2.0 — portable x64](https://github.com/marianomd/dipole/releases/download/dipole-v1.2.0/dipole-console-1.2.0-windows-x64.exe)
from the firmware release and run the executable. It includes the matching signed firmware and recovery tools.
Verify it with `SHA256SUMS-windows.txt` from the same release.

**Browser alternative:** the [Console HTML ZIP](https://github.com/marianomd/dipole/releases/download/dipole-v1.2.0/dipole-console-1.2.0-html.zip)
is also included. Extract it and open `dipole-console.html` in desktop Chrome or Edge.
Read the release's complete backup, installation and return-to-Ferrite procedure before installing.
Keep a verified full SPI backup and the complete prior firmware package; the backup does not contain the MCU firmware.

Firmware and Console share the same release version. Storage and codeplug schemas are versioned separately.
See [versioning and compatibility](VERSIONING.md).

AM reception qualifies brief openings before admitting audio. Software squelch is available for AM and FM;
weak and very short calls still need broader reception testing. The older
[0.9.7-exp.1](https://github.com/marianomd/dipole/releases/tag/v0.9.7-exp.1) is retained for historical reference.

## User guide

The [complete Dipole user guide](https://marianomd.github.io/dipole/manual/) covers everyday operation and
includes a **Changes from Ferrite** view, topic search and visible Dipole markers in the relevant chapters.
The [updated offline HTML](https://github.com/marianomd/dipole/releases/download/dipole-v1.2.0/dipole-user-guide-1.2.0.html)
is attached to the release. [Guide sources and maintenance](docs/manual/README.md) keep our
topic adaptations separate from the pinned reference.

## Changes from Ferrite

- **RTTY/FSK text on HF.** Read open Baudot/ITA2 and asynchronous ASCII transmissions directly on the radio.
  Press **# in Stations**, or open **MENU 0 4 6**. Match baud, tone spacing, high tone and polarity in
  **hold MENU**; pause and scroll the received text with **OK** and the arrows. The knob fine-tunes without
  leaving the decoder. Text and decoder options are session-only; this is not an FT8/FT4 or encrypted-message decoder.

  <p><img src="docs/images/rtty-open-text.png" alt="RTTY terminal with synthetic clear-text test data" width="240"> <img src="docs/images/rtty-options.png" alt="RTTY baud, tone spacing, high tone, polarity and alphabet options" width="240"></p>

- **HF station guide.** Browse names, languages, countries and local programme times from EiBi, with
  countdowns and a **Now** filter. Tune immediately with the knob or **▲/▼**. **SIDE2** cycles
  **AM → USB → LSB → CW**, showing only entries in that modulation, combined with Now/All.
  **V/M** cycles **Radio → Stations → Memories → Radio**, sharing reception and RF history, also visible beside the frequency in Radio HF. The offline catalogue includes numbers stations, military markers, time signals, Morse, radiofax and other utility services. Browse pages with **◀/▶**, and choose a memory
  zone with **\***. Memories recalls your saved HF channels directly; **hold 9** saves the playing frequency
  with its station name filled in, returning to the same list.
  **Hold ABC** to edit the tuned memory with the standard channel editor, including its zone, name, frequency and mode.
  Follow reception in the RF signal history beside the frequency. Station names appear above the HF frequency while scheduled; the list
  scrolls in the LCD's memory, retaining unchanged rows. Distance to known transmitting sites follows the
  radio's Units setting. The catalogue is included with firmware and can also be updated separately through
  Dipole Console for offline use. **V/M in HF**, or **HF options → Stations**.

  <p><img src="docs/images/hf-station-name.png" alt="HF radio view with station name and hold 7 Recent" width="240"> <img src="docs/images/hf-stations-playing.png" alt="Resident HF station list with RF history, modulation and transmitter distance" width="240"></p>

- **Low-band access from home.** Enter frequencies down to 1.8 MHz on the Beken VFO, including 6.000 MHz.
  A **Low band** channel view and low-frequency range presets make saved shortwave channels easier to find.
  The SI4732 HF receiver remains available separately.

The scope photograph below shows the radio's actual LCD. Other UI examples use synthetic simulator data.

### Features

- **Smoother scopes and an SDR-style waterfall.** Turning the dial reuses measurements already in view.
  New waterfall rows appear at the top while history scrolls down, with a richer noise-relative colour
  gradient. Applies to the VHF/UHF and HF scopes, with waterfall history in Console too.

  <p><img src="docs/images/scope-radio-lcd.jpg" alt="Photograph of an RT-950 Pro displaying the spectrum and SDR-style waterfall" width="320"></p>

  Spectrum and waterfall photographed on an RT-950 Pro; a frame from a real radio recording.

- **Configurable scope listening.** **MENU 0 3 1 7, Listen audio**, selects Open or Squelch. Open makes manual
  Listen an audio monitor and automatic listening follows the dotted red line. Squelch retains squelched
  listening using the selected receiver method and level. The choice is saved, supported in Console and
  assignable to an LP. The held frequency's signal meter updates live.

  <p><img src="docs/images/scope-listen-audio.png" alt="Saved scope Listen audio choice set to Squelch" width="240"></p>

- **Live receiver controls.** BACK keeps live edits; * explicitly undoes. Leaving the squelch editor preserves an ongoing Zone Watch reception and its reply window.

- **Adaptive software squelch.** Learns the quiet noise floor by MHz, mode and receiver, with adjustable RSSI margin, noise gates and opening/closing times. A single Method selector groups Chip, Calibrated and Adaptive under Squelch, with inactive parameters greyed. Live reference status helps compare the software methods.

  <p><img src="docs/images/sql-chip.png" alt="Unified Squelch method with inactive adaptive controls" width="240"> <img src="docs/images/sql-noise-base.png" alt="Live learned noise floor" width="240"> <img src="docs/images/sql-adaptive-live.png" alt="Adaptive reference in the live squelch editor" width="240"></p>

- **Customizable numeric long presses, LP0-9.** Assign full-menu destinations, quick settings or submenus
  from an in-radio browser. Option lists cycle directly with a popup showing the selected value;
  numeric/text fields open their editor. Assignments are saved and each digit can be reset to its factory action.

  <p><img src="docs/images/shortcuts.png" alt="Numeric long-press assignments" width="240"> <img src="docs/images/shortcut-target.png" alt="Browsing a menu destination for LP8" width="240"></p>

- **Skip toggle from Home.** Assign **MENU 0 1 6 7** to a numeric long press to exclude or restore the
  displayed channel, including a received Zone Watch hit. A red **SKIP** label identifies excluded channels.

  <p><img src="docs/images/channel-skip.png" alt="A skipped channel marked in red on the Home screen" width="240"></p>

- **Slot squelch across memories.** **MENU 0 1 6 6, Channel SQL**, defaults to **Ignore**: use the slot's
  squelch level on every memory in fixed reception, dedicated Scan and Zone Watch. **Use** enables saved
  per-memory overrides. Both modes preserve the values stored in those memories.

- **AM noise-burst filtering.** Software squelch extends to AM and is enabled by default; **MENU 0 9 5** keeps Chip available. AM audio requires continuous
  passing readings before opening or reopening, helping reject brief noise bursts during fixed reception
  and scans. Monitor and SQL0 remain available for open reception.

- **Zone Watch: A+B+C+Zone and Zone only.** Monitor the active channel slot's zone in the background,
  with a hit list and last-hit display. The main card shows the selected channel until a signal is detected.
  Zone only visits each eligible zone memory once per pass. Factory **LP4** switches Watch off/on and restores
  the last enabled mode. Assign **MENU 0 1 1** to any LP to cycle all five Watch modes instead.
  Choose **Zone after RX: Return / Stay** at **MENU 0 1 6 9**: keep the original channel
  or select the heard memory after reception while Watch continues.
  See [Zone Watch behavior](CUSTOMIZATION.md#zone-watch) for controls and limits.

  <p><img src="docs/images/zone-after-rx.png" alt="Zone after RX set to Stay in the Scan menu" width="240"></p>

  <p><img src="docs/images/zone-watch.png" alt="Zone only with the selected channel visible" width="240"> <img src="docs/images/watch-hits.png" alt="Watch hit list with BACK returning Home" width="240"></p>

- **Faster FM/NFM memory scanning.** Dedicated Scan and Zone Watch use shorter listening windows
  and reject quiet channels early.
- **Configurable AM scan speed.** Adjust AM/NAM listening time from 10 to 200ms in dedicated Scan
  and Zone Watch with **MENU 0 1 6 5, AM dwell**. The selected value is saved across restarts, with a 50ms default;
  shorter listening times can miss weak or brief signals.
- **Optional Fast AM scanning.** **MENU 0 1 6 8, AM scan**, selects Normal or Fast for dedicated Scan and
  Zone Watch. Fast can reject clearly weak frequencies after two fresh RSSI readings; candidates keep
  full squelch confirmation. The choice is saved and assignable to an LP. Normal remains the default;
  reliable weak/short-call capture in Fast still needs hardware comparison.

  <p><img src="docs/images/am-scan-fast.png" alt="Saved AM scan Normal or Fast selection" width="240"></p>

  <p><img src="docs/images/am-scan-speed.png" alt="AM scan listening-time adjustment" width="240"></p>

- **Live scan-speed indicator.** Home and Scan show frequency checks per second (`f/s`).

  <p><img src="docs/images/scan-speed.png" alt="Dedicated Scan with frequency checks per second in the status bar" width="240"></p>

- **Zone size on Home.** Channel headers show the zone's total membership, such as `Example (12)`.
- **Proportional battery indicator.** A compact, filled icon follows the estimated charge. A small percentage
  appears to its left when the status marks leave room. Charge is estimated from battery voltage and its discharge curve.

  <p><img src="docs/images/battery-indicator.png" alt="Battery indicator and estimated charge percentage on Status" width="240"></p>

- **Signal strength in the activity histogram.** Bar height shows the peak received signal in each
  interval, from S1 to S9+10.

  <p><img src="docs/images/signal-history.png" alt="Activity history with signal-strength bar heights" width="240"></p>

- **Readable ACARS messages.** Interpret supported flight progress, position, arrival, weather and data-link reports,
  including ADS-C position/speed/weather groups. Switch to the original text with OK. An opened message stays
  fixed while new receptions arrive; scroll and browse at your own pace.

- **Dipole Console.** Edit numeric long presses, Watch modes and saved HF/AM timing preferences, back up custom settings
  in versioned `.dipole` codeplugs and verify signed Dipole firmware packages with Dipole's own release key.

### Reception and usability improvements

- **Pixel-perfect UI refinements.** Adjustments to text centring, badge geometry, tag alignment and
  signal-label padding aim for a cleaner, consistently aligned interface. HF mode badges have evenly
  rounded corners and sit level with the filter and AGC tags; S-meter labels keep a clear right inset.

  Enlarged simulator details: the HF row compares Ferrite's original badge with Dipole; the S-meter row
  compares previous and current spacing.

  | Detail | Before | Dipole |
  | --- | --- | --- |
  | HF mode tag | <img src="docs/images/hf-tag-ferrite.png" alt="Ferrite AM tag before badge and text alignment refinements" width="272"> | <img src="docs/images/hf-tag-dipole.png" alt="Dipole AM tag with symmetric corners and centred text, aligned with filter and AGC" width="272"> |
  | S-meter spacing | <img src="docs/images/smeter-spacing-before.png" alt="Previous S0 label close to the card's right border" width="195"> | <img src="docs/images/smeter-spacing-after.png" alt="S0 label inset from the card's right border" width="195"> |

- **Consistent channel exclusions.** Skip changes in the channel browser update the active slots too,
  so editing another setting keeps the selected exclusion state.
- **Live squelch adjustment during Zone Watch.** Inspect and adjust the channel being heard while background
  hopping pauses. The live editor marks the applied RSSI threshold.

  <p><img src="docs/images/squelch.png" alt="Live squelch editor with its signal threshold" width="240"></p>

- **Stable shortcut popups.** Shortcut titles, including LP3 Squelch, remain steady while live signal
  readings update.
- **Configurable HF tuning speed.** Set the held-arrow repeat interval
  from 30 to 1000ms in **HF options > Arrow repeat** (hold MENU in HF). The default is 150ms;
  your choice is saved across restarts.

  <p><img src="docs/images/hf-tuning-speed.png" alt="HF arrow repeat interval in the HF options" width="240"></p>

- **HF SEEK with visible progress.** See the search frequency and result, and cancel with **BACK**.
  Searches respect band limits and MW 9/10kHz spacing; the next search at a limit starts from the opposite edge.

  <p><img src="docs/images/hf-seek.png" alt="HF SEEK frequency and search result" width="240"></p>

- **Faster SSB startup.** USB, LSB and CW load more quickly, with a clean loading panel and visible progress.
- **Manual SSB/CW BFO.** Hold **SIDE1 + knob** to adjust received pitch in 25 Hz steps across ±3 kHz
  without changing the displayed frequency. **LP2** resets to zero; offsets are remembered per band.
- **HF AC filter.** **LP8** toggles the SI4732 AM receiver's 100 Hz audio high-pass, with a saved preference.
  Hold MENU in HF for BFO and AC filter controls; inactive receiver modes show them greyed.

  <p><img src="docs/images/hf-bfo-manual.png" alt="Manual BFO correction without changing RF frequency" width="240"> <img src="docs/images/hf-bfo-options.png" alt="HF BFO control and inactive AM-only filter" width="240"> <img src="docs/images/hf-ac-filter.png" alt="SI4732 AM with the AC filter enabled" width="240"></p>

- **HF scope on the SI4732.** Sweep 30, 60 or 120 points around the HF frequency in AM, USB, LSB or CW.
  Select a bar to listen, then resume the sweep or return to the original HF frequency without reloading SSB support.
  Open **HF options > HF scope** or **MENU 0 3 9 4**; point spacing and extra settling time are saved separately
  from the Beken scope. This is a sequential, muted survey, with sweep progress and duration shown on screen.

- **Dipole boot logo.** The radio starts with Dipole's own artwork, matching Console and this project.

- **Additional display themes.** Nine colour and LCD palettes alongside Ferrite's themes.

## Display themes

Choose **MENU 0 7 1**. The original **Dark, Daylight, Night red and Cyberpunk** themes remain available.
Added themes: **Yaesu, Kenwood, Yellow/black, Orange, Green LCD, Orange LCD, Graphite and Emerald**.
**Inspirados en VDP.** **Olive LCD** adds a personal LCD palette, available alongside Green LCD. Theme selection uses the existing settings field.

<details>
<summary>Theme previews</summary>

| Theme | Preview | Theme | Preview |
| --- | --- | --- | --- |
| Yaesu | <img src="docs/images/themes/yaesu.png" alt="Yaesu theme" width="160"> | Kenwood | <img src="docs/images/themes/kenwood.png" alt="Kenwood theme" width="160"> |
| Yellow/black | <img src="docs/images/themes/yellow-black.png" alt="Yellow/black theme" width="160"> | Orange | <img src="docs/images/themes/orange.png" alt="Orange theme" width="160"> |
| Green LCD | <img src="docs/images/themes/green-lcd.png" alt="Green LCD theme" width="160"> | Orange LCD | <img src="docs/images/themes/orange-lcd.png" alt="Orange LCD theme" width="160"> |
| Graphite | <img src="docs/images/themes/graphite.png" alt="Graphite theme" width="160"> | Emerald | <img src="docs/images/themes/emerald.png" alt="Emerald theme" width="160"> |
| Olive LCD | <img src="docs/images/themes/lcd-personal.png" alt="Olive LCD theme" width="160"> | | |

</details>

## Configure long presses

Open **MENU 0 9 1 3 (System > Keys and lock > Shortcuts)** on the radio.

- Select a digit with **0-9**, up/down, or the knob.
- Press **Right** to browse destinations, then choose the menu item.
- **Star** can assign an entire group or submenu.
- **OK** on the shortcut list runs the selected assignment; **#** restores that digit's factory action.

For **LP8 -> HF mode (MENU 0 3 3)**, open the list and press **8, Right, 3, 3**.
Assign **MENU 0 7 1** to cycle themes, **MENU 0 7 2** for Home layouts, or any other option list to cycle its values.
Factory **LP4** remains Watch off/on; explicitly assigning **MENU 0 1 1** changes it to Watch mode selection.
Full behavior and storage details are in [CUSTOMIZATION.md](CUSTOMIZATION.md).

## Console and configuration compatibility

Use the matching Dipole Console for configuration and updates. Dipole preserves supported older settings
through migrations, while its current record includes additional preferences and its own identified extensions.
Ferrite Console cannot represent Dipole's LP assignments or extra Watch modes, and older fixed-length writers
may omit newer fields. A whole-radio flash backup includes the saved custom state. An explicit Watch write from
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
- Repeated cold SSB starts and transfer-time measurements on hardware.
- Fast AM missed-call and settling measurements on hardware.
- HF scope sensitivity, acquisition time and listening/restoration checks on hardware.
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

Dipole is a community customization of Ferrite. Dipole-specific questions and reports belong in this
project's issues. The original [PolyForm Noncommercial 1.0.0 licence](LICENSE.md),
required notices and [third-party licences](THIRD-PARTY-LICENSES.md) remain in place.
See [TRADEMARKS.md](TRADEMARKS.md) for Ferrite's names and logo policy.

The original Ferrite work is credited to Alex Harvey. Additional Dipole customizations are credited to
their respective contributors, as recorded in the project history. The upstream notice below is retained
as required by Ferrite's licence.

Required Notice: Copyright 2026 Alex Harvey (https://ferritefw.dev)
