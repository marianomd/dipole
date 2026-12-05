# Dipole customizations

Dipole adds a layer of customization to Ferrite while continuing to incorporate its fixes and improvements.
See VERSIONING.md for reviewed source provenance and docs/manual/ for the complete user guide. Dipole-specific
questions belong in this project's issues. The original copyright and PolyForm Noncommercial 1.0.0 licence
apply; see LICENSE.md and TRADEMARKS.md.

## HF receive controls and Fast AM

### HF station catalogue

HF LP5 and options row9 open the seasonal EiBi station browser. The optional `FSTN` SPI part occupies
`0x0C8000–0x0DFFFF`, the former 96 KiB free region after the airline table and before the bootloader fonts.
No record moves, settings schema or calibration writes are involved. Its build header and CRC are checked
at mount; a missing or damaged part leaves an explicit unavailable screen. The 96,335-byte B26 body stays
off MCU flash and is read on demand. A 1 KiB bitset builds the UTC filter in bounded batches; catalogue metadata
is held once, outside the navigation stack. UTC days, seasonal validity and overnight programmes are honoured.
Unknown/irregular day rules never claim a confirmed schedule match.
Programme times are rendered through the existing radio time zone; existing settings and programme rows stay unchanged.
Countdowns search the programme's calendar, and HF names require an exact frequency scheduled at the current
UTC instant. List scrolling reuses the waterfall's LCD mapping in both directions and retains per-row dirty
state; no framebuffer or navigation-state allocation is added.

The optional HFGL location trailer shares signed 1e-7-degree latitude/longitude pairs and bit-packs one site
ID per programme (zero means unknown). Header byte 55, formerly season padding, marks the trailer; the first
three season bytes and every legacy row/string offset retain their meaning. Older readers ignore the trailer;
new readers still accept catalogues without it. Validation bounds offsets, IDs, coordinates and the slot size
and rejects truncated trailers. The bundled EiBi README reference identifies actual relay sites; multiple or
unknown references are left unlocated. Optional locations yield space before any programme is dropped when
packing a larger season. Distance uses great-circle maths and the existing Units preference, without new
settings, configuration migrations or additional SPI regions.

`tools/mkstations.py` refreshes the bundled data; source URL, hash, season and reuse permission accompany it.
Console imports EiBi CSV using the same format and writes only this region with CRC readback, followed by
a restart. No firmware reflash is required for a database-only update. Home VFO entry and range presets
accept 1.8 MHz, matching the existing Beken band-stepping path; channel-browser Low band appends without
renumbering existing views. SI4732 mode selection and TX limits remain separate.

In HF, SIDE1 + knob adjusts an independent USB/LSB/CW BFO in 25 Hz steps, limited to ±3000 Hz. LP2 resets
it. Existing per-band HF memory bytes retain the offset; the displayed RF frequency does not change. SIDE1
without knob movement changes bands on release (short: next; long: previous), and SIDE2 + knob still tunes by
1 MHz. Turning the knob consumes SIDE1 even after a long hold or during patch loading. Hold MENU rows 6/7 expose
BFO and the AC filter without changing the existing option numbers. LP8 toggles the SI4732 AM 100 Hz audio
high-pass. It is inactive in SSB/CW and on the Beken path; the preference survives mode changes and restarts.

MENU 0 1 6 8 adds saved AM scan Normal/Fast. Fast starts its RSSI precheck no earlier than 30 ms and requires
another distinct quiet sample at least 10 ms later, or the end of full dwell. Chip/Calibrated use a 12 dB RSSI
guard; Adaptive uses 6 dB below its applied gate so a quiet learned floor can take the fast path. Low SQL
margins, SQL0, unknown/zero RSSI, unsettled readings and pending/admitted carriers retain full detection.
Candidates still require ordinary squelch/tone qualification, with full acquisition on wake, mode change and
watch returns. FM/NFM timing and scan priorities are unchanged. Compare weak/brief calls before relying on Fast.

The two booleans use optional DPLF v1 (2-byte body) in the existing app-state record. Standard Settings, the HF
memory layout and every existing extension remain intact. API 0x70/index5 exposes DPR1. Console custom JSON v5
includes these preferences; older backups omit them and do not reset them when restored. Unknown or torn tails
make the state read-only, preserving data on an older reader. No partition or calibration change is involved.

## Dedicated scope listening

MENU 0 3 1 7, Listen audio, selects Open (the default) or Squelch. Open makes manual SIDE1/SIDE2 Listen an
open audio monitor. Automatic listening uses
the dotted red line alone: the absolute level is captured against the sweep floor, then fresh readings
at the held frequency open it and close it with 2 dB hysteresis and a 100 ms hold. The point meter updates
live. Hold 1–9 updates the line, including while listening; hold 0 clears it and resumes sweeping.
Squelch uses the configured receiver method and level for manual and automatically triggered listening;
the red line selects an automatic candidate, as in Ferrite's squelched listening behaviour.
The saved choice uses an optional nine-byte DPLG v1 extension, with one canonical boolean after its eight-byte
header. It is omitted for Open. Old records default to Open; malformed/unknown tails remain read-only. There
is no new flash region and the 427-byte common Settings record is unchanged. API 0x70/index8 exposes DPG1;
Console JSON v9 includes `scopeSql`. Omitted fields from older backups preserve the existing choice.
It does not change the Single + scope
strip's selected squelch, ordinary reception, Zone Watch or dedicated Scan.

## HF scope

The SI4732 scope is a sequential, muted survey inside resident HF mode. HF hold MENU row 8 and MENU 0 3 9 4
open the shared Scope view with independent Bars/Step/Settle at 0 3 9 1–3. The chip completes each tune before
the extra settling interval and measurement; listening pauses acquisition. BACK resumes a held sweep, then
returns to the original HF frequency. OK adopts the marker. The patch and BFO survive the scope roundtrip.
This receiver cannot survey and listen simultaneously, or run alongside ordinary slot Watch.

Optional DPLX v1 carries a 12-byte body after its eight-byte header in the existing app-state record. API
0x70/index6 exposes DPE1. The first seven body bytes are reserved and preserved without interpretation;
the last five carry HF scope acquisition settings. Console JSON v7 backs up these preferences and imports
earlier custom formats. The common prefix, existing extensions, HF memories and physical storage layout
are unchanged. Unknown/torn tails remain read-only. See DIPOLE-API.md for the byte contract.

## Battery indicator

The icon fills in proportion to the estimated charge percentage, rounded to its 13-pixel width. A nonzero
charge keeps a visible sliver, and only 100% fills it completely. The existing colour thresholds and red,
blinking cut-off warning still apply. Colour palettes can give those roles different hues.

The percentage is an estimate from the calibrated voltage/discharge curve, smoothed over time and held
during transmission and recovery from its voltage drop. It is not a measurement of remaining mAh; the
firmware has no accumulated-current reading. Battery ageing, load and temperature can affect the estimate.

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

For **LP8 -> Skip toggle (MENU 0 1 6 7)**, press **8, Right, 1, 6, 7** in the shortcut list.
On Home, the action alternates the displayed memory's permanent scan exclusion and confirms **Skip ON/OFF**
with its name. During a confirmed Zone Watch hit, it targets that exact memory and resumes the search when
excluded; between hits it targets the selected reference. A VFO scan uses its range preset's exclusion list,
or the current scan's temporary skip when it has no preset. A fixed VFO must be saved as a channel first.

Assignments survive power cycles. Radios without saved assignments keep the factory shortcuts.
Short numeric presses still enter frequencies or channel numbers.

## Behavior rules

- **LP-1:** Each home numeric long press can target any current MENU 0 item or quick setting. The list, popup and quick
  help reflect the binding. Zero means the original factory action, restored independently per digit.
- **LP-2:** The picker only browses; it never runs a tool or changes a value. An assigned option list advances
  directly and wraps at its end, with the selected value in a popup. This follows the menu's setting type,
  including themes, layouts, Watch, named levels, On/Off settings and quick-menu options. Numeric levels
  and text fields open their editor; tools and submenus use normal menu routing.
  Lock, channel-only mode, Low Power Mode, target-specific restrictions and confirmations still apply.
- **LP-3:** Ten packed u16 paths live in the identified, versioned Dipole app-state extension. Existing common
  byte offsets stay unchanged. Missing, malformed or unavailable paths fall back to the factory action.
- **LP-4:** Assignments live in the radio's app state. Dipole Console reads/writes them through configuration
  API v1 and includes them in `.dipole` codeplugs when the custom settings part has been read/loaded.
  A whole-radio SPI backup also includes them. Stock Console cannot represent these bindings or extra Watch
  modes; its ordinary settings writes preserve them, but normal stock codeplug exports omit them.

## Zone Watch

**MENU 0 1 1 (Scan and watch > Watch)** offers **Off / A+B / A+B+C / A+B+C+Zone / Zone only**.
Factory **LP4** at Home switches Watch **off/on**, restoring the last enabled mode, including after a reboot.
Assign **MENU 0 1 1** to any LP to cycle **Off → A+B → A+B+C → A+B+C+Zone → Zone only → Off** instead.
The popup names each selected mode; MENU 0 1 1 and the shortcut list show the same value.

- Zone is the manually active slot's selected zone in **channel mode**, including Local. In VFO mode the
  slot watches only its current frequency; its saved zone is retained but not scanned. A+B+C+Zone keeps its
  ordinary A/B/C watch, while Zone only listens only to the active VFO. The selected Watch mode survives a
  VFO/channel switch and the zone automatically resumes on returning to a channel. No members means no zone scan.
- Home channel headers append the zone's total membership, for example `2 Example (12)`. This is the total
  number of stored members, including any that scan rules exclude. When space is short the name is shortened
  before the count; the count remains visible. A VFO header names its band, not a scan range.
- The active slot walks the zone without extra priority revisits. Combined watch includes the reference once
  per pass and removes its duplicate zone visit; B/C retain their ordinary watch turns. Hearing a memory
  never selects a different slot. By default the saved reference is retained; Zone after RX = Stay updates it after a confirmed reception ends.
- Home keeps the reference name, frequency and settings throughout background probes. Only a confirmed zone
  hit is brought onto that card. **MENU 0 1 6 9, Zone after RX**, chooses **Return** (default: keep the original reference) or **Stay** (select the exact heard memory after the ordinary reply window). Watch continues in either mode, without interrupting admitted audio. Stay applies to both zone modes and can be assigned to an LP. The background search shows
  ZW, without the manual Scan tool's SCN, changing channel names or hit counter.
- Each memory uses its own RX modulation, squelch and tone/tail. Skip, APRS and HF-path memories are excluded;
  automatic watch never moves the relay. A matching reference memory is not visited a second time as a candidate.
- A hit holds until the carrier drops plus the normal two-second resume wait. The zone's ordinary scan setting
  "Stop on hit" does not turn this continuous watch off.
- **ZW** in the bar means Zone Watch is running; **ZP** means its extra zone is paused. APRS, active KISS,
  Tracker beacons and Pager ownership of slot C suspend the extra zone for their whole ownership, rather than
  repeatedly interrupting packets. Ordinary A/B/C watch keeps its existing data priorities. Status explains
  data suspension and VFO-only operation. RF tools, monitor, watch pauses, Low Power Mode and manual scans
  suspend the extra zone too.
- Running zone scans keep the receiver awake, so Battery Save does not lower their f/s. While the zone is
  inactive in VFO mode, ordinary receiver sleep remains available subject to the other receive/data activity.
  Watch and Battery Save menu help state this distinction.
- The Single + scope strip does not sweep while this combined watch mode is selected: it uses the same RF path.
- PTT on a held zone hit uses that exact memory, including split/offset, tone and RX-only restrictions, through
  the ordinary transmit checks. Key-up or refusal restores the reference with Return, or retains the heard memory with Stay. Between hits PTT uses the reference.
- SIDE2 remains the independent Scan tool, with its original start/stop screen and resume rules. It temporarily
  takes RF from the background zone search, without changing the selected Watch mode. After it is stopped and
  its screen is left, Zone Watch resumes. Factory LP4 switches Watch off/on; an LP assigned to
  MENU 0 1 1 cycles the five modes directly.
- BACK on Home opens Watch hits. BACK in that list returns Home with Zone Watch still running.
  Hold BACK on Home or SIDE2 in Watch hits explicitly stops Watch. Factory LP4 switches it off or restores
  the last enabled mode.

Adding a zone increases the revisit time. The two Beken chips have band-specific RF paths and share a selected
receive path; this mode does not claim four simultaneous receivers. Reliable detection of weak/short calls and
data coexistence still need on-radio traffic checks.

## SSB patch loading

SSB/CW startup first uploads the installed patch with a dedicated I²C profile: 1.5 us minimum SCL low,
1.0 us high, with master-transmitted high bits actively driven. SDA is released for every slave ACK and
status bit. These programmed delays cap the clock at 400 kHz; GPIO, interrupts and execution add time.
Every eight-byte record retains its CTS/error check. The patch remains in the existing SPI storage and is
streamed through a 64-byte RAM buffer; the firmware does not bundle a patch.

If startup or upload fails, the receiver is physically reset and the whole download is retried once using
the prior 3 us, pull-up-based profile. A failed retry clears the cached SSB mode. Ordinary bus timing is
restored on every return. The crystal-settling interval overlaps the upload. Progress yields occur every
1,024 bytes on the fast path and every 256 bytes on the conservative retry.

The loading panel is announced during receiver reset. Streaming waits for its first completed display
frame, with an 80 ms limit if the panel is hidden or asleep. Subsequent progress changes repaint the bar
and percentage; the title and explanation stay intact.

The transfer profile and GPIO handoffs have host waveform tests. Actual startup latency, signal rise time
and repeated cold-start reliability require measurements on a radio.
Timing limits are in the [device data sheet, Table 4](https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/data-sheets/Si4730-31-34-35-D60.pdf);
the record/CTS/reset sequence follows [AN332, section 7.2](https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/application-notes/AN332.pdf).

## Scan scheduling

### AM squelch

**MENU 0 9 5** selects Software (the default) or Chip for both AM and FM. The selection is global.
On the first load of settings from before beta3, Dipole selects Software. Later explicit Chip choices
survive saves and restarts. The existing settings flag byte records that this upgrade has been applied;
record length, channel data and calibration are unchanged.
AM admission requires fresh, continuously passing readings before opening audio, including reopenings
during a scan's carrier-drop wait. Unqualified noise does not restart that wait. SQL0 and monitor bypass
the admission filter. FM retains its existing software decision rules.

AM/NAM dwell defaults to **50 ms**; **MENU 0 1 6 5** selects 10–200 ms and saves the choice across restarts.
Quiet channels keep the selected dwell; a plausible AM signal can extend its check briefly to
complete qualification. Test weak and short calls as well as noise before choosing a shorter dwell.

Home and the dedicated Scan screen show completed frequency checks per second as `f/s`, immediately after
the watch indicator. The clock stays visible. A dot at the end of the left status area means some indicators
do not fit; items are shown whole, without spilling into the clock. The redundant Scan title gives way to
the SCN/watch indicators and rate. The rate updates about once a second from receiver-task counters, including
reference and priority revisits; it counts visits rather than distinct frequencies. Holding on a signal
reduces it to zero. No settings record or scan dwell/resume policy changes are involved.

Shortcut title popups protect their rounded rectangle while live views continue drawing around them. Signal
updates no longer erase and repaint a shortcut's title. A key or knob step dismisses an editor's title popup
so the change is visible immediately; the PTT-stuck warning keeps its existing behavior.

AM/NAM memories and AM ranges default to a 50ms full-squelch window without early rejection.
MENU 0 1 6 5, **AM dwell**, changes that window from 10 to 200ms in 5ms steps for SD2 and Zone Watch.
The knob changes it live, # restores 50ms, and the chosen interval survives power-on. Shorter windows can miss
weak or brief signals. The existing 10ms polling and register IO affect the
measured interval, so a 5ms adjustment may not change the displayed rate on every step.
Warm FM/NFM memory scans retain the experimental 28ms window and can reject clearly quiet memories earlier.
The half-step rule accepts a squelch hit from half the selected AM window (25ms by default) or14ms in FM;
this is step age, not continuous carrier qualification. Polling
and IO add to wall time. Cross-band settling and weak/short-call capture still require hardware validation.
Scan polls count register IO
inside their 10ms period, with at least 2ms yielded after an overrun and no catch-up burst. The separate fast-step
deadline wake remains disabled. Channel requests are answered and sent before an LCD redraw, while the existing
late-tick path remains for other hosts. Regaining a channel scanner's receiver restarts its step/priority check:
time spent watching another slot is not counted as listening to this channel. Compare actual retunes with the same list/watch configuration; these
changes alone do not establish sensitivity or guarantee a particular channels-per-second rate.

AM timing validation must distinguish acquisition from revisit time. First alternate a quiet frequency and
a continuous AM test carrier, comparing strong, weak and borderline levels with fixed squelch and RF settings.
Count successful qualified openings over repeated visits while reducing the window (70, 60, 50, 40, 35, 30ms),
and include a strong adjacent channel before the weak target to test recovery. Then use timed bursts with
varied phase relative to the sweep, several zone sizes, and mixed receive profiles. Record missed bursts,
false stops and detection latency alongside f/s; alternate the default and candidate timings to detect drift.
A signal generator through a cabled test path provides repeatable input. A simultaneous SDR recording of real
traffic is an alternative reference, with receiver sensitivity differences accounted for. Select a timing
with margin after matching baseline detection, not solely from the largest f/s reading. AM early rejection
remains disabled until its acquisition behavior has been measured.

HF SEEK still stops at the selected band's limit. Pressing seek again in that direction at the limit first
retunes to the opposite edge, then starts a new search; it does not wrap automatically during a search.
The restart preserves the selected band's 9/10kHz MW or 5kHz SW raster. A downward restart of the full SW
range stays below the 18MHz receiver-path boundary. At 1.8MHz the range stays SW rather than switching to MW.

Build `365930d` passed the UI and native storage checks with unchanged settings, channels, zones,
presets and LP8. A matched A+B-watch channel scan measured a modest 2-3% increase over `b13d040`, with similar
results when the LCD slept. 2,492 workspace tests passed (24 ignored), including a flash-store cold boot of the
combined mode and LP map. Weak/short-call reception and real APRS/KISS traffic remain hardware checks.

FM/NFM channel scans (SD2, A+B+C+Zone and Zone only) use a separate early rejection probe. The immediate retune
sample is ignored. Two clearly quiet samples at least10ms apart can advance early, normally at20ms with the
existing10ms polling. The probe uses the memory's applied RSSI/noise limits, with6dB RSSI and8-count noise guards;
SQL0, a chip carrier, unknown limits and borderline signals take the full confirmation path. A plausible probe
never counts as a hit: the next sample must pass the normal squelch and receive tone. Confirmation keeps the
original28ms deadline rather than adding another28ms after the probe. Receiver wake, watch return and AM/FM or
bandwidth changes use full confirmation; only actually sampled slots can advance. FM ranges retain the
existing15ms RSSI-floor algorithm; AM ranges use full50ms squelch checks. No100ms LCD throttle or new setting.

COM7 build `b0c69a8` passed2,506 workspace tests (24 ignored), host/ARM clippy and firmware placement/packing.
Matched six-second movement samples on the current zone changed Zone only from33.29 to40.11 frequency changes/s
and SD2 from33.35 to39.67/s (about20.5% and19.0%). Mean actual steps changed from30ms to25.3/25.6ms because
possible signals and receiver/mode changes still receive full checks. Native probe counters confirmed both quiet
and candidate paths. Combined zone watch, background reference display, independent SD2 and LP4 checks passed;
settings, all records, reference slots and LP map matched their backups, and the saved payload stayed631 bytes.
The scanner remains60 bytes; the bench diagnostic counters add16 bytes of RAM and linked code grew504 bytes.
Movement rate does not establish weak/short-call capture; that still needs real traffic or a controlled source.

## Receive fixes under development

Channel/zone scans apply each memory's AM/FM/NFM mode, squelch and receive tone/tail, including when two memories
share a frequency. The reference settings are preserved for returning from the scan.

Squelch1-9 uses Ferrite's original per-band factory RSSI/noise thresholds and receiver/software qualification.
SQL0 remains open. SQL numbers are sensitivity levels, independent of S units: SQL6 does not mean S6.
Saved SQL numbers retain their original meaning. The blue line shows the applied RSSI threshold; noise and
receive tones still apply. Calibration is read, never rewritten. The earlier experimental SQL=S-meter mapping
has been removed. The squelch editor pauses zone searching and redraws the heading and live meter independently.

Continuous SI4732 retuning keeps the amplifier powered. Receiver/mode transitions, failures and returning from
TX retain their muting. The owner confirmed the strong retuning clicks are gone on the radio.

Holding Up/Down to tune in HF uses a first repeat after 400 ms, then a configurable cadence in the keyboard scheduler.
Hold MENU in HF, then select **Arrow repeat**, to choose 30–1000 ms in 10 ms steps, with a
150 ms default restored by #. The choice is saved across restarts. The UI wakes for the next repeat deadline.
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

The common app-state remains version 2, with its existing offsets. Its Watch byte is capped at A+B+C for stock
readers; the extra Zone flag belongs to Dipole. The tail starts with `DPLE`, format version 1 and a little-endian
body length (21 bytes). Its eight-byte header and body hold the ten LP bindings and Zone flag. The combined
settings/state payload is 622 bytes, within the existing 1024-byte limit and settings sectors: no new flash
region, channel area or calibration write is introduced.

Zone only appends a second identified extension, `DPLW`, version 1, body length 1, with the selected Watch value
4. The existing DPLE prefix and LP map stay unchanged. Its common Watch byte is 0 (active slot only), so an older
Dipole reader retains LPs and safely falls back to that choice. Other modes keep their existing 622-byte payload;
Zone only uses 631/1024 bytes. Unknown/truncated DPLW data keeps the common mode and valid LP bindings.

Non-default HF arrow-repeat or AM dwell values append `DPLT`, version 1, body length 3: a little-endian u16
HF interval and a u8 AM dwell. Maximum usage is 642/1024 bytes with the Watch tail. An absent, incomplete,
invalid or unknown tuning tail keeps the 150/50 ms defaults. Existing field offsets and the common Settings
record stay unchanged. Older readers can discard these preferences when saving; back up before downgrading.

The loader accepts upstream records with no tail, the old Dipole tail of exactly 20 valid LP bytes, and the new
identified extension. Truncated/unknown identified formats keep defaults; a longer unknown tail is never read
as old LPs. Because the historical tail had no identity, an unrelated tail of exactly 20 valid shortcut bytes
would be inherently ambiguous; future upstream state changes still require deliberate format/map review.

Stock Console shows A+B+C for the combined mode and Watch Off (active slot only) for Zone only. An explicit
Console Watch write selects the corresponding ordinary mode; ordinary Settings writes preserve the extension.
Stock exports do not include the Dipole extension. Before
rolling back to old Dipole or upstream, keep a whole-radio backup: an older writer may discard or misread a
newer tail. The identified format prevents guessing future Dipole fields, not all future upstream collisions.

## Zone only

MENU 0 1 1 includes Zone only after A+B+C+Zone. Zone only visits each eligible member once per pass: the
visible channel counts once if it belongs to the zone, with no added reference visits. Combined watch includes
the reference once per pass, skips its duplicate zone entry and retains B/C watch. This supersedes the earlier
reference-priority behavior. Skip, APRS-marked memories and unsupported paths remain excluded. Other slots keep their saved
channels/VFOs and enabled flags but receive no watch turns in Zone only.

Home keeps the reference visible until a qualified hit and shows watching while searching, RX on reception. The
top indicator is ZO for Zone only, ZW for the combined mode and ZP when zone searching is paused. SD2 continues
to open the independent Scan tool; stopping/leaving it resumes the selected zone mode. Factory LP4 switches Watch
off/on; an LP assigned to MENU 0 1 1 cycles the five Watch choices.
Data ownership (APRS/KISS/Tracker/Pager), RF tools and power/relay restrictions still pause zone searching;
this mode does not disable configured data services to take their receiver.

Manual channel/band changes stop the old feed, mute its candidate, sync the complete reference and allow500ms
on that selection before resuming. Late snapshots cannot replace the selection or flash SCN/ZP.
Qualified hits are recorded in the background while Home is visible. The activity histogram keeps Ferrite's
carrier/TX semantics, so a mark is not necessarily a qualified hit. Watch + activity shows the last hit below
the histograms. Short BACK on Home opens Watch hits without stopping watch; BACK again or SIDE2 stops it.
Hold BACK on Home stops it directly. The list keeps the last16 distinct frequencies, counts and stop duration;
OK tunes a selected hit. Tone/counter tool results are cleared before resuming this frequency list.

The activity history has32 columns of1.875seconds, covering one minute. Bar height now keeps the peak received
S level in each interval: S1-S9 use1-9pixels and S9+10 or higher fills the tenth pixel. A detected carrier below
S1 still has one pixel; no activity leaves only the dotted baseline. TX keeps its full-height mark. Carrier/TX
eligibility is unchanged, so a bar does not imply a qualified scan hit or intelligible audio. Peak levels use
48additional bytes of RAM, are cleared at restart and do not change flash records or Console settings.

Build7a4aa2a passed2513workspace tests (24ignored),7shortcut/cold-boot journeys,host/ARMclippy and packing.
The receive-only install checks preserved the fresh settings, channels, zones, presets and exact saved
app-state CRC, including Zone only,reference and LP map. Real weak/short-call reception remains a traffic check.

SD2 remains the independent Scan tool. Hold BACK backgrounds it; short BACK from Home returns to its view,
and short BACK in that dedicated Scan view stops it. SIDE2 stop resumes the selected zone mode. An explicit BACK stop also
disables the zone mode so it cannot immediately restart scanning.

COM7 build `9b6b5a6` passed the receive-only native UI/storage checks: both zone indicators, unchanged reference
while probing, SD2 independence and factory LP4 Off/on preserving Zone only. During a 6.08s live-list sample,
202 within-turn frequency changes took 6060ms of step time (30ms each, 33.2 changes/s including command overhead);
B/C received no turns. This measures scan movement, not capture of weak/short calls. Settings, channels,
zones, presets, reference slots and LP map matched their backups. The saved payload was 631 bytes.
2,501 workspace tests passed (24 ignored), including five shortcut/cold-boot journeys; host and ARM clippy,
fast-flash placement and firmware packing passed. Linked code grew 448 bytes over d3ab461, with unchanged RAM.

## Build and verification

Use the toolchain in rust-toolchain.toml and the setup in DEVELOPING.md.
Run **FERRITE_PRODUCT_NAME=DIPOLE sh tools/build-custom.sh tx** for the unofficial radio image.
It identifies itself as DIPOLE, keeps the unofficial marker and attribution, and omits the Ferrite logo.
The build script takes the name from FERRITE_PRODUCT_NAME so another name needs no source changes.

The implementation includes host tests for every picker page, routing and restrictions, old app-state
records and malformed paths; simulator journeys save through the flash store and cold-boot the result.
Run `cargo test -p ferrite-app --lib` and `cargo test -p ferrite-sim --test shortcuts`.
Set `LP_SCREENSHOT_DIR` when running the latter to save screenshots of the assignment journey.

### Adaptive software squelch

Select **MENU 0 9 5 1 → Adaptive**. The same Method list offers Chip and Calibrated. Calibrated retains the existing factory-threshold software detector for comparison. SQL 0 remains monitor; levels 1–9 increase the adaptive RSSI margin, independently of S units.

- **MENU 0 9 5:** profile, base margin at SQL1, margin per level, RSSI hysteresis, noise opening/closing gates and immediate noise ceiling. Lower noise readings are cleaner. Noise must be below the opening gate and RSSI above the reference plus margin to begin confirmation.
- **MENU 0 9 5 8:** settling after a retune, continuous opening confirmation, closing confirmation and optional minimum-open time. The noise ceiling overrides the minimum hold. A failed RSSI **or** noise condition can close the detector.
- **MENU 0 9 5 9:** noise required for learning, accumulated quiet-observation time, reset learned floors, and the live reference page. LP3 also shows the base, required margin and learning progress. Any option can be assigned to a long press using Shortcuts.

Thirty-two RAM references are kept separately by MHz, AM/FM bandwidth and receiver chip. Quiet neighbours within the same MHz can train a busy frequency; audio admission is always qualified separately after each retune. Stable closed observations train the base: it follows decreases quickly and increases slowly. Candidates, admitted audio, monitor and SQL0 freeze learning. Gaps between observations do not count towards learning or opening confirmation.

Before learning, the reference uses a provisional factory-derived seed. The percentage reports accumulated valid quiet time, not confidence that audio contains speech. Continuous interference can still resemble a carrier; compare against real weak transmissions before choosing tighter settings. APRS and the HF receiver keep their own detectors.

Preferences survive reboot and travel with Console backups. Learned references are forgotten on power off or Reset noise floors. Calibration is never rewritten.

Adaptive parameters are greyed while Chip or Calibrated is selected, on the radio and in matching Console. Timing and Learning are reached from Squelch; their previous internal setting IDs remain aliases so existing LP assignments and terminal backups still work.

Live value editors keep the current setting on BACK or OK. Use * Undo to restore the value from when the editor opened. Closing LP3 over a Zone Watch hit keeps that exact receiver until the squelch closes and the ordinary two-second reply window expires. A saved channel reference is restored only afterwards. Returning to the Single + Scope layout likewise defers starting a new sweep over an already admitted reception.

### Scope display and Console

Scope panning preserves matching frequency bins and measures exposed bins first; one sweep still
means every point has been refreshed. The waterfall scrolls in ST7789 memory using the mounted
panel's reversed row order. Logical writes are split at the scroll wrap, and leaving Scope resets
the scroll mapping before another screen draws. Overlapping popups block the scroll. Console
receives bounded `scopewf` sample chunks and retains at most 26 rows locally. These display changes
add no persistent settings, app-state tail or flash allocation.

Centre-only changes during a muted BK survey use the normal per-point retune without repeating the
full receiver setup. The input hold remains active. Empty BK RSSI reads preserve a prior measurement
instead of entering the averaging window or lowering the graph's reference. Scope readback reports
its current `floor` and `peak` (dBm + 160) for diagnosis. Retuning retains waterfall rows in time order;
the changing centre appears as a sideways offset in subsequent rows, on the radio and in Console.

### Zone after RX storage and Console

Development after 1.0.3 adds `0 1 6 9` and optional Dipole API index 7 (`DPZ1`, one boolean).
The saved choice uses an optional nine-byte `DPLZ` app-state tail. Common Settings remains 427 bytes;
layout 3, app-state version 2 and all existing offsets remain unchanged. Missing tails default to Return.
Malformed/unknown tails retain the existing read-only protection. Older firmware cannot edit the new tail;
use the matching firmware/Console or restore the earlier backup for a downgrade. Console custom-backup
version 8 includes this option; older backups remain supported and leave an absent option unchanged.
