<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo/dipole-lockup-dark.svg">
    <img alt="Dipole" src="assets/logo/dipole-lockup-light.svg" width="420">
  </picture>
</p>

<p align="center"><b>Versatile by design. Yours to configure.</b></p>

Dipole is customizable firmware for the **Radtel RT-950 Pro**, built on
[Ferrite](https://github.com/FerriteFW/ferrite). It incorporates Ferrite's fixes and improvements
and adds customizable shortcuts, Zone Watch, receiver controls, HF tools and display options.

## Downloads

### Console online

**[Open Dipole Console in your browser](https://marianomd.github.io/dipole-console/)**

Use desktop **Chrome or Edge** to connect by programming cable or Bluetooth.
The online Console follows the latest **development build**. The downloads below include the exact
firmware for the published release.

### Release downloads

**Current release:** [Dipole 1.3.0](https://github.com/marianomd/dipole/releases/tag/dipole-v1.3.0).
**Windows:** download [Dipole Console 1.3.0 — portable x64](https://github.com/marianomd/dipole/releases/download/dipole-v1.3.0/dipole-console-1.3.0-windows-x64.exe)
from the firmware release and run the executable. It includes the matching signed firmware and recovery tools.
Verify it with `SHA256SUMS-windows.txt` from the same release.

**Browser alternative:** the [Console HTML ZIP](https://github.com/marianomd/dipole/releases/download/dipole-v1.3.0/dipole-console-1.3.0-html.zip)
is also included. Extract it and open `dipole-console.html` in desktop Chrome or Edge.
Read the release's complete backup, installation and return-to-Ferrite procedure before installing.
Keep a verified full SPI backup and the complete prior firmware package; the backup does not contain the MCU firmware.

Firmware and Console share the same release version. **Dipole 1.3.0 integrates Ferrite 0.9.16**
and reviewed fixes through `88d29705`, excluding Ferrite XL and RM-08 support. Each release names its
own Ferrite baseline; the online Console follows development.
See the [release notes](https://github.com/marianomd/dipole/releases/tag/dipole-v1.3.0) for changes and installation details.

## User guide

The [complete user guide](https://marianomd.github.io/dipole/manual/) covers everyday operation,
with a **Changes from Ferrite** view and topic search.
An [offline copy](https://github.com/marianomd/dipole/releases/download/dipole-v1.3.0/dipole-user-guide-1.3.0.html)
is included in the release.

## Changes from Ferrite

- **RTTY/FSK text on HF.** Read open Baudot/ITA2 and asynchronous ASCII transmissions on the radio.
  Open with **# in Stations** or **MENU 0 4 6**. **Auto** finds the tones and tests supported speeds,
  polarity and alphabets before showing text. See whether it is searching, has a possible match or has locked
  the framing. Presets and Manual remain available; fine-tune with the knob, pause and scroll the text.

  <p><img src="docs/images/rtty-open-text.png" alt="RTTY terminal rendered with synthetic clear-text test data" width="240"> <img src="docs/images/rtty-options.png" alt="RTTY automatic setup, presets and manual options" width="240"></p>

- **HF station guide.** Browse broadcast and utility stations, including numbers stations, military markers,
  time signals, Morse and radiofax. See local schedules, countdowns, language, country and transmitter distance.
  Filter by **Now/All** and **AM/USB/LSB/CW**, then tune immediately with the knob or **▲/▼**.
  **V/M** cycles **Radio → Stations → Memories → Radio**, with shared RF signal history.
  Browse saved memories by zone; active station names appear while tuning.
  Save the playing station with **hold 9** and edit the tuned memory with **hold ABC**.
  The catalogue is included with firmware and can be updated through Console.

  <p><img src="docs/images/hf-station-name.png" alt="HF radio view with station name and hold 7 Recent" width="240"> <img src="docs/images/hf-stations-playing.png" alt="Resident HF station list with RF history, modulation and transmitter distance" width="240"></p>

- **Low-band access from home.** Enter frequencies down to 1.8 MHz on the Beken VFO, including 6.000 MHz.
  Find saved shortwave channels in **Low band** or use low-frequency range presets.

### Features

- **Smoother scopes and an SDR-style waterfall.** Turning the dial shifts the existing spectrum and waterfall
  instead of clearing them. Waterfall history scrolls down with a richer noise-relative colour palette.
  Available in VHF/UHF and HF scopes, with waterfall history in Console too.

  <p><img src="docs/images/scope-radio-lcd.jpg" alt="Photograph of an RT-950 Pro displaying the spectrum and SDR-style waterfall" width="320"></p>

  Actual RT-950 Pro LCD. Other interface examples use synthetic simulator data.

- **Configurable scope listening.** Choose **Open** or **Squelch** at **MENU 0 3 1 7**.
  Open forces manual listening; automatic listening follows the dotted threshold line.
  Squelch uses the selected receiver method and level. The choice is saved and assignable to a long press.
  Signal levels update live while listening.

  <p><img src="docs/images/scope-listen-audio.png" alt="Saved scope Listen audio choice set to Squelch" width="240"></p>

- **Live receiver controls.** Adjust squelch without losing the current Zone Watch reception.
  **BACK** keeps changes; **\*** undoes them.

- **Adaptive software squelch.** Learns the background noise floor, with adjustable RSSI margin,
  noise gates and opening/closing times. Choose **Chip, Calibrated or Adaptive** in one menu;
  inactive controls are greyed out.

  <p><img src="docs/images/sql-chip.png" alt="Unified Squelch method with inactive adaptive controls" width="240"> <img src="docs/images/sql-noise-base.png" alt="Live learned noise floor" width="240"> <img src="docs/images/sql-adaptive-live.png" alt="Adaptive reference in the live squelch editor" width="240"></p>

- **Customizable numeric long presses, LP0-9.** Assign menu destinations, quick settings or submenus
  from an in-radio browser. Option lists cycle directly; numeric and text fields open their editor.

  <p><img src="docs/images/shortcuts.png" alt="Numeric long-press assignments" width="240"> <img src="docs/images/shortcut-target.png" alt="Browsing a menu destination for LP8" width="240"></p>

- **Skip toggle from Home.** Assign **MENU 0 1 6 7** to a numeric long press to exclude or restore the
  displayed channel, including a received Zone Watch hit. A red **SKIP** label identifies excluded channels.

  <p><img src="docs/images/channel-skip.png" alt="A skipped channel marked in red on the Home screen" width="240"></p>

- **Slot squelch across memories.** Choose one slot-level squelch for all memories or use per-channel
  overrides. **MENU 0 1 6 6, Channel SQL**, defaults to **Ignore** and applies to fixed reception,
  dedicated Scan and Zone Watch.

- **AM noise-burst filtering.** Software squelch is enabled by default and helps reject brief noise bursts
  during fixed reception and scanning. **MENU 0 9 5** also offers Chip squelch; Monitor and SQL0 allow open reception.

- **Zone Watch: A+B+C+Zone and Zone only.** Check the active channel's zone in the background,
  with a hit list and last-hit display. The main card shows your selected channel until a signal is detected;
  Zone only visits each eligible memory once per pass.
  **Zone after RX: Return / Stay** chooses whether to restore the original channel or keep the heard memory.
  See [Zone Watch controls](CUSTOMIZATION.md#zone-watch).

  <p><img src="docs/images/zone-after-rx.png" alt="Zone after RX set to Stay in the Scan menu" width="240"></p>

  <p><img src="docs/images/zone-watch.png" alt="Zone only with the selected channel visible" width="240"> <img src="docs/images/watch-hits.png" alt="Watch hit list with BACK returning Home" width="240"></p>

- **Faster FM/NFM memory scanning.** Dedicated Scan and Zone Watch use shorter listening windows
  and reject quiet channels early.
- **Configurable AM scan speed.** Set listening time from **10–200 ms** for dedicated Scan and Zone Watch
  at **MENU 0 1 6 5, AM dwell**. Default **50 ms**, saved across restarts.
  Shorter times can miss weak or brief signals.
- **Optional Fast AM scanning.** Select **Normal** or **Fast** at **MENU 0 1 6 8**.
  Fast favours scanning speed; Normal is the default. The choice is saved and assignable to a long press.

  <p><img src="docs/images/am-scan-fast.png" alt="Saved AM scan Normal or Fast selection" width="240"></p>

  <p><img src="docs/images/am-scan-speed.png" alt="AM scan listening-time adjustment" width="240"></p>

- **Live scan-speed indicator.** Home and Scan show frequency checks per second (`f/s`).

  <p><img src="docs/images/scan-speed.png" alt="Dedicated Scan with frequency checks per second in the status bar" width="240"></p>

- **Zone size on Home.** Channel headers show the zone's total membership, such as `Example (12)`.
- **Proportional battery indicator.** A compact icon follows estimated charge, with a small percentage
  beside it when space permits. The estimate uses battery voltage and its discharge curve.

  <p><img src="docs/images/battery-indicator.png" alt="Battery indicator and estimated charge percentage on Status" width="240"></p>

- **Signal strength in the activity histogram.** Bar height shows the peak received signal in each
  interval, from S1 to S9+10.

  <p><img src="docs/images/signal-history.png" alt="Activity history with signal-strength bar heights" width="240"></p>

- **Readable ACARS messages.** Interpret supported flight progress, position, arrival, weather and data-link reports,
  including ADS-C position/speed/weather groups. Switch to the original text with OK. An opened message stays
  fixed while new receptions arrive; scroll and browse at your own pace.

- **Dipole Console.** Edit shortcuts, Watch modes and receiver preferences, back up settings and memories,
  view the radio remotely and install signed firmware. Custom settings travel with **.dipole** codeplugs.

### Reception and usability improvements

- **Pixel-perfect UI refinements.** Centred text, clean rounded badges, aligned tags and consistent
  padding make the display easier to read.

  Simulator comparisons of the HF badge and S-meter spacing:

  | Detail | Before | Dipole |
  | --- | --- | --- |
  | HF mode tag | <img src="docs/images/hf-tag-ferrite.png" alt="Ferrite AM tag before badge and text alignment refinements" width="272"> | <img src="docs/images/hf-tag-dipole.png" alt="Dipole AM tag with symmetric corners and centred text, aligned with filter and AGC" width="272"> |
  | S-meter spacing | <img src="docs/images/smeter-spacing-before.png" alt="Previous S0 label close to the card's right border" width="195"> | <img src="docs/images/smeter-spacing-after.png" alt="S0 label inset from the card's right border" width="195"> |

- **Consistent channel exclusions.** Skip changes stay consistent between the channel browser,
  active slots and saved memories.
- **Live squelch adjustment during Zone Watch.** Inspect and adjust the channel being heard while background
  hopping pauses. The live editor marks the applied RSSI threshold.

  <p><img src="docs/images/squelch.png" alt="Live squelch editor with its signal threshold" width="240"></p>

- **Stable shortcut popups.** Shortcut titles, including LP3 Squelch, remain steady while live signal
  readings update.
- **Configurable HF tuning speed.** Set the held-arrow repeat interval
  from 30 to 1000ms in **HF options > Arrow repeat** (hold MENU in HF). The default is 150ms;
  your choice is saved across restarts.

  <p><img src="docs/images/hf-tuning-speed.png" alt="HF arrow repeat interval in the HF options" width="240"></p>

- **HF SEEK with visible progress.** Follow the search frequency and result, or cancel with **BACK**.
  Repeating a search at a band edge starts from the opposite edge.

  <p><img src="docs/images/hf-seek.png" alt="HF SEEK frequency and search result" width="240"></p>

- **Faster SSB startup.** USB, LSB and CW load more quickly, with a clean loading panel and visible progress.
- **Manual SSB/CW BFO.** Hold **SIDE1 + knob** to adjust received pitch in 25 Hz steps across ±3 kHz
  without changing the displayed frequency. **LP2** resets to zero; offsets are remembered per band.
- **HF AC filter.** **LP8** toggles the SI4732 AM receiver's 100 Hz audio high-pass, with a saved preference.
  Hold MENU in HF for BFO and AC filter controls; inactive receiver modes show them greyed.

  <p><img src="docs/images/hf-bfo-manual.png" alt="Manual BFO correction without changing RF frequency" width="240"> <img src="docs/images/hf-bfo-options.png" alt="HF BFO control and inactive AM-only filter" width="240"> <img src="docs/images/hf-ac-filter.png" alt="SI4732 AM with the AC filter enabled" width="240"></p>

- **HF scope on the SI4732.** Sweep **30, 60 or 120 points** around the HF frequency in AM, USB, LSB or CW.
  Select a bar to listen, then resume or return to your original frequency.
  Open **HF options > HF scope** or **MENU 0 3 9 4**; point spacing and settling time are saved.
  Reception is muted while sweeping.

- **Dipole boot logo.** Matching Dipole artwork on the radio, in Console and in this project.

- **Additional display themes.** Nine colour and LCD palettes alongside Ferrite's themes.

## Display themes

Choose **MENU 0 7 1**. Ferrite's **Dark, Daylight, Night red, Cyberpunk and Colour** themes are available.
Added themes: **Yaesu, Kenwood, Yellow/black, Orange, Green LCD, Orange LCD, Graphite and Emerald**.
**Inspirados en VDP.** **Olive LCD** adds a personal LCD palette, available alongside Green LCD.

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
**LP4** toggles Watch on/off. Assign **MENU 0 1 1** to cycle Watch modes instead.
More controls and examples are in the [user guide](https://marianomd.github.io/dipole/manual/).

## Console and configuration compatibility

Use **Dipole Console** for Dipole-specific settings, backups and firmware updates.
It supports custom **.dipole** codeplugs and imports legacy Ferrite codeplugs.
Older tools may omit settings they do not understand; see [compatibility and rollback](VERSIONING.md).

## Planned work

See the [development plan](DEVELOPMENT-PLAN.md) for the roadmap and reception-validation checklist.

## Build Dipole

Follow [DEVELOPING.md](DEVELOPING.md) for the pinned Rust toolchain, Python dependencies and ARM tools, then run:

```sh
FERRITE_PRODUCT_NAME=DIPOLE sh tools/build-custom.sh tx
```

The result is `target/ferrite-tx.ffw`. See [release preparation](VERSIONING.md#release-preparation)
for signed packages, [implementation notes](CUSTOMIZATION.md) for technical details and
[guide maintenance](docs/manual/README.md) for documentation sources.

## Upstream relationship

Ferrite provides the underlying radio platform, including three VFO slots, channels and zones,
dedicated scanning, APRS, FM broadcast and HF reception. Dipole adds customizations while incorporating
upstream improvements. Release notes identify the Ferrite baseline and any replaced behaviour.
Ferrite's [documentation](https://github.com/FerriteFW/docs) covers the original firmware.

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
