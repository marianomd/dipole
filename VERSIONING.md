# Dipole versions and compatibility

Dipole has its own roadmap and releases. The GitHub fork and history remain available for selective upstream
integration; neither a Ferrite release nor upstream acceptance is a prerequisite for Dipole development.
The original source baseline is Ferrite 0.9.7 at `940dd42`. Release 1.0.0-beta5 integrates
Ferrite 0.9.8 and subsequent commits through `18e79592`. Provenance is independent of the Dipole version.

## Product versions

The first independent prerelease is **Dipole 1.0.0-beta1**, tag **`dipole-v1.0.0-beta1`** and firmware file
**`dipole-1.0.0-beta1.ffw`**. Additional betas and `1.0.0-rc1` can precede final 1.0.0 as reception and recovery
validation completes. Suffixes have no dot before the number.

Use [Semantic Versioning](https://semver.org/spec/v2.0.0.html): patches for compatible fixes, minor versions for
compatible features and major versions for incompatible supported public contracts. These contracts include
configuration import/export and upgrade paths, published remote-control interfaces and Console compatibility.
A schema change with a supported migration is not automatically a major product release.

Firmware versions agree in Cargo.toml/Cargo.lock, About, remote replies, the update manifest and release files.
The git build ID identifies exact source separately. `+` marks a dirty local tree; release images come from a
clean tagged commit. Keep inherited tags and historical `v0.9.7-exp.1` intact. Never move a published tag or
silently replace a published asset; use another release for corrections.

**Firmware and Dipole Console share one release version from 1.0.3 onward.** Every published correction
advances both, including a Console-only fix. Tags retain their product prefixes (`dipole-v1.0.3` and
`dipole-console-v1.0.3`), with the same number. The earlier Console 1.0.2 and firmware 1.0.1 remain unchanged;
firmware skips 1.0.2 to align them. Storage and codeplug schemas remain independently versioned.

Use `python tools/release-version.py --set VERSION` from the firmware checkout to update both workspaces,
Cargo lockfiles, npm manifests and Tauri metadata together. The default Console directory is the sibling
`ferrite-console`; `--console PATH` selects another. `--expect VERSION --check-pin` checks the requested
release number and exact `firmware-revision`. Both release builders refuse mismatched versions; the Windows
workflow takes one version and derives both tags. Attachment also rejects a different Console version.

## Beta1 compatibility

| Identifier | Beta1 |
| --- | --- |
| Firmware product/version | `dipole`, 1.0.0-beta1 |
| Console version | 1.0.0-beta1 |
| Link protocol | 1; existing HELLO/INFO lengths unchanged |
| Dipole configuration API | v1: `READ`/`WRITE` kind 0x70, `DPI1` discovery and `DPC1` settings |
| SPI layout | 3, unchanged |
| Common app-state schema | 2, unchanged |
| Persistent custom extensions | DPLE v1 and optional DPLW v1, unchanged |
| Update container | `ferrite-update-1` with authenticated `product: dipole` |
| New Console codeplug | `dipole-codeplug` v1, extension `.dipole` |
| Custom codeplug part | `dipole-custom-settings` v1, LP0-9 and Watch |
| Legacy codeplug import | `ferrite-codeplug` v1/v2 |

See [DIPOLE-API.md](DIPOLE-API.md) for the wire contract. Small firmware settings migrations and physical flash
layout migrations have different responsibilities. Public version numbers must never select flash addresses.

## Beta5 compatibility

Beta5 retains layout 3, common settings length 424 bytes, app-state schema 2 and the existing
DPLE/DPLW/DPLR/DPLT extensions. HF repeat and AM dwell defaults remain 150ms and 50ms. Scan profiles and
software squelch remain Dipole's implementation.

Upstream's optional ACARS list occupies 32 previously reserved bytes at SPI 0x004FC0–0x004FDF, after the DTMF
names and before the sector's scratch-footer room. It is separate from SETTINGS (0x001000–0x002FFF), and adds
READ/WRITE kind 16, index 0, with a 32-byte payload. It does not move any region or require a layout migration.
Older firmware ignores this list. Older Console cannot edit it; new Console probes the optional record and
shows unavailable fields as read only on older firmware. Settings backups and codeplugs carry it as optional
extras. Earlier firmware releases and signed packages are unchanged.

The development source also includes the upstream chip-owner coordination, DSP stack reductions, Watch fixes,
PIN wait correction and satellite fixes through `18e79592`. Dipole keeps its qualified audio routing, complete
per-memory receive profiles, configurable scan timing and Zone Watch scheduling. The detector and learned-noise
parameters are unchanged by this integration.

Update packages now include `airlines.bin` in the already reserved AIRLINES region, SPI 0x0C0000–0x0C7FFF.
It has an independent FAIR/version/count/CRC header; it does not move settings, channels, custom extensions or
calibration, and does not change layout 3. Matching Dipole Console validates this optional part before planning
any writes. Earlier Console builds reject a package containing it; use the matching Console to install one.
The PIN wait uses its existing fields as a duration capped at 30 seconds rather than an uptime deadline.

DSP stack budgets and the runtime 64-byte floor guard accompany the integration. The optional nested-interrupt
analysis remains a separate diagnostic: passing the per-task budgets is not proof that every combined interrupt
and UI path fits. Retain this limitation until the combined stack analysis and reception tests are complete.

## Configuration and migrations

Beta2 retains the beta1 protocol, layout and custom-state identifiers. `Skip toggle` is the menu destination
**0 1 6 7**, stored using the existing LP path encoding. It adds no configuration field or flash region.
Software SQL can be selected for AM as well as FM; the existing selector is reused, with Chip remaining
the default. In beta2, AM dwell defaults to 50 ms and remains volatile.

Beta2 adds `Channel SQL` at MENU 0 1 6 6. The default Ignore policy uses the slot's existing
level for all memories; Use restores individual overrides. Saved memory values are retained. The policy uses
previously unused bit6 of the existing settings flag byte, tested to leave record length and all other bytes
unchanged. Older records select Ignore. No flash region or calibration data is added or moved.
Use Dipole Console 1.0.0-beta2 to edit this policy; beta1 Console does not expose it and its older
settings writer can clear the Use flag. The published beta1 artifacts and their pinned source remain unchanged.

**Renumbering the product does not migrate or reset configuration.** Current custom fields remain in the existing
settings/state area: 622 bytes, or 631 for Zone only, within the 1024-byte payload limit. No new flash region or
calibration writes are introduced. The loader reads reviewed baseline, legacy LP and identified Dipole records;
see [storage compatibility](CUSTOMIZATION.md#storage-compatibility-and-upstream-rebases).

Firmware migrates its small logical records by source/destination schema, preserving unrelated data through
the durable store. Before introducing another schema, add an unknown/newer-schema write guard and fixtures for
old, malformed and interrupted saves. The current extension reader can fall back to defaults; that is not a
guarantee of safe downgrade. If menu items move, remap saved LP paths or convert them to stable action IDs.

Console coordinates verified full backups, versioned import/export and bulk physical-layout migration.
It retains the reviewed layout 2->3 migration mechanism. Own codeplugs include the custom state when that part
has been read/loaded; original upstream codeplugs do not. A full SPI backup includes the saved custom state
but does not contain the running MCU executable: keep the complete firmware package as well.

When formats diverge, use family + format/version: a future Dipole layout 4 must not be mistaken for Ferrite
layout 4. Review upstream storage changes before integrating them, with no obligation to adopt their layout.
Each release documents supported source/destination combinations and refuses unsupported conversions.

## Signing and updates

Dipole packages, reader and restorer use a separate minisign release key. The public key is
[`dipole-minisign.pub`](dipole-minisign.pub); private signing material stays outside source control. The inherited
`minisign.pub` remains Ferrite's key under its original identity. Dipole Console requires the package product
and Dipole signature; an untrusted signature is not treated as an unsigned file.

Beta1 disables online firmware/app update offers. Console carries the matching firmware and recovery tools
and accepts an explicitly selected local file. Correct SemVer comparison includes prereleases. Native operating
system application signing is separate from firmware-package signing; do not claim notarization or an OS code
signature merely because bundled firmware is signed. Existing hardware bootloader requirements remain unchanged.

## Release preparation

Firmware and Console release notes start with **What's new in Dipole**: the release's own new features and
fixes, described by their effect on the user. Follow with **Ferrite changes included**, naming the Ferrite
release and explicitly listing any omissions or replacements and their reasons. Downloads and installation
instructions follow those sections. Use [.github/RELEASE_TEMPLATE.md](.github/RELEASE_TEMPLATE.md).

`UPSTREAM.json` pins the published tag's commit, the integrated revision and all additional commits. Its
optional `exceptions` list records objects with `change` and `reason` text for deliberate upstream omissions
or replacements. `python tools/upstream-notes.py` verifies the tag, ancestry and exact commit list and prints
the Ferrite section to paste **below Dipole's own highlights**. Administrative commit metadata (including
CLA declarations) and test-only changes stay out of that public summary; provenance retains the full list.
The release builder also attaches the generated section as `UPSTREAM.md` and includes it in the signed
checksums. An incomplete baseline must be described with its exceptions, never as unqualified parity.
Existing published firmware images and tags remain unchanged.

### Optional HF/scan receive preferences

Manual BFO reuses the existing HF `bfo` and signed per-band 25 Hz values, limited to ±3000 Hz. No common
settings or HF-memory fields move. AC filter and AM scan Normal/Fast append optional **DPLF v1**, a 2-byte
body after an 8-byte header, to the existing app-state record. Missing tails retain Off/Normal defaults;
invalid/truncated or unknown tails remain protected by the existing read-only policy. Layout 3 and calibration
are unchanged. Optional API **0x70/index5, DPR1** is six bytes: magic plus canonical AC/AM-fast booleans.
Console custom JSON v5 backs them up; v1–v4 remain readable and restoring absent fields leaves them alone.

### HF scope preferences

SI4732 HF scope appends optional **DPLX v1**, an eight-byte header and a 12-byte body, only when preferences
differ from their defaults. The body is DPE1's body from API 0x70/index6: an opaque seven-byte reserved prefix
followed by five acquisition bytes. Readers preserve the prefix without interpreting it. The common
424-byte Settings prefix, existing tails, HF memory offsets and layout 3 remain unchanged.
Missing tails select default HF acquisition; malformed, truncated or unknown tails use the existing
read-only guard rather than overwriting newer state. Tests cover prefix preservation, complete roundtrip
and every truncation of the new tail. Console custom JSON v7 transports the optional preferences and reads
earlier formats, including their reserved bytes.

HF scope reuses the resident SI4732, sequentially awaiting tune completion and extra settling before reading
each point. It restores the listening frequency without a patch reload.

### Packaging

Build standard branded **tx**, not the diagnostic **tx-bench** image. Retain the unofficial-Ferrite notice;
never set `FERRITE_OFFICIAL=1` to imply upstream endorsement. The inherited `.forgejo/workflows` pipeline is
not this fork's GitHub release automation. `tools/release-dipole.sh` builds and signs from a clean source tree
using an external signing-key path; the release is published after validation and complete asset staging.

Every firmware release carries its matching **Console Windows x64 executable** and `SHA256SUMS-windows.txt`,
with Windows as the primary download. Keep the Console HTML ZIP and `SHA256SUMS-html.txt` as the browser alternative.
The compatible Console version can differ from the firmware version: Console **1.0.1** fixes Windows startup
and still bundles firmware **1.0.0**. The unchanged browser distribution **1.0.0** remains compatible too.
After both releases and the Windows CI build are published, run:

```sh
python3 tools/attach-console.py --version 1.0.0 --console-version 1.0.1 --format windows
```

For releases with identical versions, omit `--console-version`; omit `--format` to attach both distributions.
Replacing an older
same-named checksum requires explicit `--replace`; remove a superseded broken executable only after
the corrected download has been verified. Never move a published version tag to different source.

The helper checks source-release digests, distribution checksums, the Windows PE/x64 header and HTML notices,
then attaches and verifies identical files on the firmware release. It preserves identical existing assets
and refuses replacements with different content unless `--replace` is specified. Windows CI also requires
the built application to open its main window and remain running before uploading it.
The older `attach-console-html.py` entry point remains
available for HTML-only attachment. Firmware installation notes link directly to the Windows executable
first, then the HTML alternative. Console distributions have their own checksums; firmware signing remains separate.

Checks cover host/driver/simulator behavior, relevant ARM lint and placement, package hashes/signatures,
product/version/build matching and config backup/readback. Disclose remaining weak/short AM, known-station SEEK
and live data-service reception checks in beta notes; final 1.0.0 follows completed reception/update/recovery checks.

Before installation, keep a verified full backup and the complete prior firmware package. Returning to Ferrite
uses its matching original Console and official `.ffw`, with the saved configuration/backups as needed.
Older writers may discard Dipole extensions; upgrade support does not imply downgrade support. Back to stock
restores the manufacturer's firmware, not Ferrite. Never infer rollback safety from version numbers alone.

### Saved tuning intervals

These preferences ship in **1.0.0-beta4**, with matching Console **1.0.0-beta4**. Existing beta1–beta3 settings,
memories and LP assignments load without a reset. Their unsaved timing preferences start at the defaults.

HF arrow repeat defaults to 150 ms (30–1000 ms); AM dwell defaults to 50 ms (10–200 ms). Non-default choices
append an optional `DPLT` v1 tail with a three-byte body to the existing app-state. All earlier offsets and
the 424-byte common Settings record stay unchanged. Including the existing Watch tail, the maximum combined
settings/state payload is 642/1024 bytes. Incomplete, invalid or unknown tuning tails keep the defaults.
Older readers retain the preceding fields but can discard the new tail on save; keep a backup before downgrading.

API record 0x70/index2 exposes these fields as `DPT1`. Matching Console exports custom JSON v2 when timing
preferences are present and still imports v1. Legacy imports preserve the target radio's timing preferences.

### 1.0.0-beta3 software-squelch default

Software is the default for new settings and the first load of pre-beta3 settings. Bit 7 of the existing
settings flag byte marks that the policy upgrade has been applied. New writes set the mark; an unmarked
record selects Software after its fields are read. A marked record preserves an explicit Chip choice.
The selector byte retains its meaning, and record length, slot state, channels, zones and calibration stay
unchanged. Use matching beta3 Console: older writers clear the policy mark, so the next load reapplies the
Software default. Returning to older firmware requires reviewing the desired selector and configuration.

### Optional learned-noise policy

Non-default adaptive preferences append `DPLS` v1 (18-byte body) after existing tagged extensions. Common Settings remains 424 bytes, app-state version 2 and SPI layout 3. The maximum combined payload is 668/1024 bytes; no partition, channel, calibration or option-byte addresses change. Missing DPLS loads the calibrated profile. Unknown, invalid or incomplete extensions lock common settings/state persistence against overwrite; supported readers can recover the original record. Older firmware predating this guard may discard the tail when saving, so downgrades still require backups. Learned references occupy bounded RAM only.

Optional API 0x70/index3 uses DPS1; matching Console custom backups use JSON format3 and preserve older backups without resetting fields absent from the file.

### Unified Squelch navigation

Method at MENU 0 9 5 1 combines the existing Chip/Software flag and Calibrated/Adaptive profile. No Settings, DPLS, DPLE or SPI-layout bytes change. Optional DPM1/index4 provides the same selection atomically; Console JSON v4 adds its `method`. Older custom backup formats remain readable. The visible adaptive controls move under Squelch; stored u16 shortcut IDs retain aliases, including the old scan-group addresses. Live value editors now keep on BACK; * is explicit undo.

## 1.0.0

The first numbered release follows the reviewed upstream integration through `18e79592` and the HF startup
frame/S-meter alignment fixes. It retains SPI layout 3, common Settings size 424, app-state version 2 and all
recognized Dipole extensions. No new partition or storage migration is introduced. Learned noise references
remain RAM-only. Version 1.0.0 does not imply broader field validation of every reception/data combination;
the combined nested-stack analysis remains tracked in DEVELOPMENT-PLAN.md.

The complete user guide adapts a pinned Ferrite website reference through separately fingerprinted Dipole
topics. Its offline HTML is included in firmware/Console release assets; the source and update procedure are
in docs/manual/. Console's User guide links target the Dipole guide.

## Development integration: 2026-12-02

Current development incorporates Ferrite 0.9.9 and subsequent commits through `4ccb6df2` (31 non-merge commits
after `18e79592`). Dipole retains its product version, signing identity, qualified audio routing, software
squelch, saved dwell, Zone Watch scheduling, HF patch loader and existing shortcut paths.

The shared-chip Watch fix counts a slot's turn while its chip owns the receive path. Ordinary channel scans
can scan 18–64 MHz channels when the relay already selects that range, and report mixed-zone exclusions.
Zone Watch retains its existing supported bands and scheduling. The squelch algorithms and scan timings
are unchanged. HF band changes preserve SSB/CW, with Dipole's SIDE1 action still deferred until release.

POCSAG names occupy upstream's newly allocated, formerly free `0x00C000–0x00CFFF` sector. Settings, channels,
SSB patch, migration marker and calibration regions do not move; layout remains 3. The optional name records
use READ/WRITE kind 17. Whole-chip backups include them; matching Console exposes them as an optional list.

Dipole's common Settings prefix grows from 424 to 426 bytes: `theme_color` at offset 424 and `pocsag_named`
at 425. Existing 424-byte records load both defaults. Flag bit 6 remains Channel SQL and bit 7 retains the
software-SQL migration mark; upstream's Named only flag is deliberately stored in the appended byte instead.
Tests cover independent flags and loading the older prefix. The app-state schemas and DPLE/DPLW/DPLR/DPLT/
DPLS/DPLF/DPLX extensions retain their offsets within their own record. Older clients which require a fixed
Settings length must use the matching Console rather than write a shortened record.

Saved theme IDs remain stable, including retired ID 12 and Olive LCD at 13. The new Colour theme uses 14;
its nine palettes are selected at MENU 0 7 3 4. MENU 0 7 1 remains the theme choice and LP target, preserving
saved assignments. No experimental AM/DSB transmitter is included in this integration.

The renderer's temporary command recording buffer is 3072 bytes (previously 3840); overflow retains its existing full-redraw fallback. The reviewed TX build's UI path estimate is 25600 bytes within 26268 bytes of stack room. The stack checker now rejects a single UI/Radio/input path exceeding available room. Simulator pixel, repaint and flicker checks pass. This does not resolve the separately tracked combined nested-interrupt worst case.

Unmarked Ferrite 0.9.9 records are identified by their 425-byte length when a bounded source is available. Their Named only bit and Colour theme ID are translated without enabling Dipole Channel SQL; native marked records retain their existing meanings. Console uses the same bounded loader. Import and subsequent native save/reload are covered by regression tests.


## Dipole 1.0.1 and Console 1.0.2

Firmware 1.0.1 packages the integrated source described above, with normal TX and the optional persistent
receiver trace, without bench commands or the parked AM/DSB prototypes. Console 1.0.2 pins this source and
includes its firmware, signed reader/restorer and guide. Windows x64 and the HTML alternative are attached
to the firmware release. Existing released tags/assets remain immutable.

Back up the whole radio and export the custom codeplug before updating. Preserve the previous complete
firmware package as well: a SPI backup does not contain its MCU executable. Rollback uses that earlier
firmware and the backup made before this update, rather than writing a newer configuration with an older
fixed-length editor. Layout 3 remains; the two added settings bytes and Pager names are covered above.

## Upstream integration: 2026-12-03

Development incorporates all of Ferrite 0.9.10 (`b5fd2a7b`) and subsequent changes through `2b07690d`.
`UPSTREAM.json` records the exact published baseline and the six additional feature commits. The added
physical-PTT cable interlock follows upstream: an active Console cable session blocks local PTT until about
ten seconds after the last message; remote PTT, Bluetooth and Dry TX retain the documented exceptions.
Panel writes use the stock strobe order. No receiver detector, AM qualification or scan-timing policy changes.

Subsequent changes add channel distance/bearing, ICAO/frequency airband display, Ultraviolet, a skippable
eight-second owner card, the 26-row waterfall and scope-strip suspension during active scans. The waterfall
is On for fresh settings; a saved Off remains Off. HF scope retains its SI4732 receiver and separate acquisition
preferences. Zone Watch continues to own its receive path and preserves the reference and accepted controls.

Common Settings grows append-only from 426 to 427 bytes. Native offsets 0–425 remain unchanged; Airband
is byte 426. Native marked 424/426-byte records retain SQL policy, themes and Pager settings. Unmarked official
425-byte records (0.9.9/0.9.10) and 426-byte post-release records map the upstream Named-only bit, Colour theme
ID and Airband byte explicitly. Imported settings save back as marked native records. App-state version 2,
custom tails, SPI layout 3 and all physical flash regions stay unchanged; calibration is never written.
Regression cases cover both Airband values, Named-only values, native upgrade and official import/reload.

Dipole's Colour menu remains 0 7 3 4 so stored LP bindings keep their meaning. Airband 8.33 is appended at
0 7 3 5. Theme IDs remain stable and Ultraviolet extends the Colour palette list. The matching Console follows
the same 427-byte loader/menu and keeps older native fixtures as migration coverage; upstream's official
fixture bytes are not substituted for Dipole records. Release-number-only commits do not change product versions.


## Shared release 1.0.3

Firmware and Console 1.0.3 include the reviewed Ferrite 0.9.10 integration above. Native Settings remains
427 bytes; layout 3 and app-state 2 are unchanged. The product version bump does not migrate configuration.
Existing 1.0.1 firmware and 1.0.2 Console downloads remain immutable. The shared version guard, single Windows
workflow input and bundle/attachment checks prevent future mismatches.


## Shared release 1.0.4

Firmware and Console 1.0.4 include Ferrite 0.9.10 and all subsequent main-branch changes through
`73bd383c`: eight-block ACARS joining, 240-character POCSAG pages, APRS read synchronisation, transfer LEDs
and the external-microphone cable correction. Matching Console also incorporates the reviewed long-page
joining from upstream `efb8442`/`e1996e8`; native Dipole fixtures remain migration coverage.
The receiver detector, qualification, dwell and Zone Watch scheduling policies are retained.

The HF station catalogue uses the existing reserved `0x0C8000–0x0DFFFF` region with an independent
validated header and CRC. Packages include the catalogue; matching Console can replace it using seasonal
EiBi data. No calibration, channel or custom-settings region moves. Programme times remain UTC in the
catalogue and use the radio's existing time-zone setting on screen. Full UTC date/time is needed for
calendar filters and countdowns; scheduled does not imply RF reception.

Settings remains 427 bytes, app-state version 2 and SPI layout 3. Zone after RX and scope Listen audio
use optional tagged custom preferences and APIs; earlier records retain defaults, existing prefixes and
extensions retain their meanings, and unknown/newer tails stay guarded against overwrite. Keep a fresh
full backup and complete prior firmware before upgrading or returning to an older writer.

POCSAG continuation records use formerly unused flag bits within existing 128-byte log records.
Old records remain whole events; no log partition or erase layout changes. The matching Console joins
long pages and hides continuation rows. ACARS eight-block reassembly shares the existing bounded text
pool rather than allocating large stack copies. Combined nested-interrupt stack analysis remains open.

## Ferrite 0.9.11 and current development integration

The development tree integrates Ferrite 0.9.11 and every subsequent main-branch change through
`4c7ea0d373eb0bf7a18a99321f995730ff8f5850`. UPSTREAM.json records the exact release and additional commits.
Dipole retains its receiver admission, Adaptive/Calibrated controls, Zone Watch, HF station/memory browser,
scrolling scope waterfall, themes, shortcuts and menu addresses. Inherited scan resume timers now begin
when the admitted carrier drops, including Zone Watch; a continuing carrier is not interrupted by the timer.

Native Settings grows from 427 to 479 bytes by appending 20 e-mail bytes, the 25-byte talk-permit sequence
and seven PTT/display/audio controls. The existing 427-byte prefix, policy marker, Named-only byte and all
Dipole custom extensions keep their meanings. Unmarked Ferrite records omit that native Named-only byte;
the loader reads their tail separately. The store's length-delimited settings boundary keeps the App state
separate. The largest current payload is 723 bytes, within the same 1024-byte settings record. SPI layout 3,
channel/zone formats, calibration and MCU option bytes are unchanged.

The APRS record appends nine bytes for the high frequency byte, SmartBeacon preset and seven Custom values.
Older records retain their frequency and receive the Walking defaults; matching Console handles both lengths.
No feature is enabled just by upgrading. PTT B retains Slot B, Dim is Off, the FM audio filters are On and
talk permit is Off. Existing region, receiver method, tuning timings, Watch and LP assignments are preserved.

HF SSB keeps the existing 10/50/100/1000 Hz step IDs and appends 500 Hz as ID 4. Per-band memories use
previously unused bit 30 for its extra index bit; no field moves. On older Dipole, that new step falls back
to 10 Hz. Saved 50 and 100 Hz values retain their original meanings. Low-band repeater memories use their
TX frequency, power, tone and RX-only flag when recalled through the resident HF receiver.

The matching Console integrates upstream through `01d4199`, including long-stream sequence handling,
channel sorting and arrangement, zone/channel deletion, recoverable pre-write backups, old-data recovery,
SSTV slots, expanded APRS controls and shared display palette. Dipole signing, codeplug extras, catalogue
and live HF/scope readback remain available. Existing release tags and downloads are unchanged.

Combined Console backups also retain Dipole preferences and the optional `pager.json` name list.
Older codeplugs remain readable; use the matching Console to open files with these additional parts.

Released Ferrite settings through 0.9.11 retain the original SSB step order. Extended main-line records
(from the 40-character e-mail tail, at least 446 bytes) use the revised upstream order; imports map those
current and per-band SSB indices into Dipole's stable IDs. Marked native records never take that conversion.


## Ferrite 0.9.14 integration

Dipole 1.2.0 includes Ferrite 0.9.14 (`a399b6da`) and matching Console 0.9.14 (`6885d95`).
`UPSTREAM.json` records the release and deliberate adaptations. No later upstream commits are claimed.
Dipole's own ACARS reader/interpretation and navigation fixes remain included; experimental AM/DSB/SSB
transmit branches remain separate from the normal firmware.

Dipole retains its qualified receive routing, Calibrated/Adaptive SQL defaults, full per-memory receive
profiles, Zone Watch, scan timing, shortcuts, HF controls/browser/memories, themes and both scrolling scopes.
Upstream's SSB frequency sign/grid and patch-lifetime fixes are included with Dipole's fast transfer and
frame-before-upload behaviour. The native SSB step IDs remain 10/50/100/1000/500 Hz; new 10/100 kHz
steps append as IDs 5/6. Imports translate Ferrite's six SSB step IDs without reinterpreting native records.

Settings remains 479 bytes and all existing native extensions retain their encodings. The largest complete
settings-and-state payload, including every optional Dipole tail, is 771 bytes within the existing 1024-byte
record limit. The smaller upstream save buffer is sized for that complete Dipole payload. The table-based
codec is checked against the previous field-by-field encoding, including truncated and arbitrary records.
Channels, zones, trims, calibration and MCU option bytes are not moved. SPI layout remains 3.

The name-font and APRS-symbol assets occupy the two reserved 32 KiB halves at SPI 0x280000 and 0x288000.
They are supplied by the matching update package and do not overlap the HF station catalogue or user data.
The VT100 terminal asset is retired. Normal firmware uses the binary Console protocol; text commands remain
available in bench builds and the simulator, following upstream's flash-space reduction.
MCU clock stays at MENU 0 9 9 4, the legacy terminal-colour row is inactive and numeric LP targets remain stable.

The APRS Heard record now stores the full symbol and its table. As in Ferrite 0.9.14, pre-update Heard
history is rebuilt once because the record CRC body changed. This concerns reception history, not programmed
channels or settings; the verified full backup retains the prior records for rollback.

Both products retain their shared release number. Existing published 1.1.0 tags and assets remain unchanged;
Dipole 1.2.0 publishes this integration with a matching Console and an exact firmware source pin.


## Dipole 1.2.0 upgrade and rollback

The upgrade from 1.1.0 keeps native 479-byte settings, app-state schema 2 and SPI layout 3, including
Dipole shortcuts, Watch and receiver preferences. Only APRS Heard is rebuilt once for the new symbol field.
Before updating, keep a verified complete SPI backup, a Dipole codeplug, the previous complete firmware
package and its matching Console. The SPI backup does not contain the MCU executable.

Current installers enforce the reviewed 948 KiB preventive MCU image limit. Some earlier Dipole packages
are larger and are refused by this version. Returning to one of those packages requires its original
matching Console and the pre-update backup; this release does not disable that size guard. Restoration
uses the selected version's complete package and recovery procedure, rather than mixing assets or importing
new settings through an older writer. Calibration and MCU option bytes must remain untouched.

## Reviewed Ferrite 0.9.16 integration

The development branch reviews upstream through `88d29705`, including Ferrite 0.9.15/0.9.16 and
the additional changes listed in `UPSTREAM.json`. Hardware/model and XL drawing layers, the
multi-model updater, and the XL-only ACARS layout are excluded. Functional changes are adapted
to Dipole's existing receiver, scrolling scopes, menu paths and BLE serialization budget.

Native settings append external mic gain, talk-permit volume and FM RX noise gate: 479 to 482 bytes.
The native marker and explicit Named-only byte stay in place. Marked 479-byte records default only
the three missing fields; unmarked Ferrite 481-byte records use the reviewed flag-aware import.
The largest settings/state payload is 774 bytes within the existing 1 KiB record and layout 3.
No region, channel, custom extension or calibration address moves. Mic gain remains MENU 0 8 3;
external mic gain uses 0 8 9. Matching Console uses the same codec and keeps legacy fixtures.

The restorer embeds the Dipole logo so it can display it without valid SPI artwork. Protection of
calibration and MCU option bytes remains in place. Desktop simulator window sizing, native macOS
menus and the optional macOS Bluetooth bridge are included without adding radio firmware RAM.

## Dipole 1.3.0 upgrade and rollback

Firmware and Console share version 1.3.0. The release includes the reviewed Ferrite 0.9.16
functional integration and the additional changes/exceptions in UPSTREAM.json.
Upgrading from released Dipole 1.2.0 appends three native settings bytes (479 to 482), with
external mic gain 9, permit volume +0 and FM noise gate On as the missing-field defaults.
App-state schema 2 and SPI layout 3 are unchanged. No channel, custom-extension or calibration
region moves. The new HF catalogue includes utility categories and merged overlapping schedules.

Keep a verified complete SPI backup, a Dipole codeplug, the previous complete firmware package
and its matching Console. Use this release's matching Console for upgrades. A downgrade uses
the destination version's full package, matching Console and pre-upgrade backup; older writers
can discard appended settings. The current 948 KiB image guard remains enforced.
