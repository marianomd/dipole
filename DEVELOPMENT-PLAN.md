# Dipole development plan

Dipole incorporates Ferrite fixes and improvements with a layer of customisation. Contributions upstream
are optional and do not delay local development.

## HF broadcast guide and low-band access

- [x] Optional SPI catalogue of EiBi station names, languages, country codes and UTC schedules; HF LP5 and
  options 9, explicit Tune, all/scheduled filter, UTC/season status and offline operation.
- [x] Console CSV import and independent catalogue-only writes with CRC readback; source and season metadata.
- [x] Home VFO direct entry and presets from 1.8 MHz on Beken; Low band appends to channel views.
- [x] Local programme times from the existing time zone, calendar-aware countdowns, exact scheduled names
  above the HF frequency and bidirectional LCD list scrolling without copying a framebuffer.
- [x] App/core unit tests, UTC/index refresh, simulator catalogue/tuning journeys, receiver-entry UI checks,
  Console packing and independent write-plan tests, browser import/connection guard, manual generation,
  and normal ARM image packing with fast-flash/per-task stack checks. These are software checks.
- [ ] Hardware verification of list input latency, catalogue-only update/restart and Beken reception below 18 MHz.

## HF controls and optional Fast AM

- [x] Manual BFO: SIDE1 + knob, 25 Hz, ±3 kHz; LP2 reset; existing per-band storage, no RF-frequency change.
- [x] AC filter: HF LP8 and options row7, SI4732 AM 100 Hz audio high-pass, saved optional preference.
- [x] Optional AM scan Normal/Fast at MENU0168: permissive RSSI-only early rejection with fresh samples,
  full candidate confirmation and receiver-return guards. Normal remains default; FM timing stays unchanged.
- [x] Console optional DPR1 read/write/readback and custom-backup v5; older backups preserve absent preferences.
- [x] Validation: 2,786 workspace cases, host and radio-target TX/rf-trace Clippy, 17 visual groups including
  four new HF/scan captures, custom-record/truncated-tail checks and explicit Settings reset. Console core,
  Node codec/codeplug cases and browser selector/unsupported-capability checks pass. Normal branded image
  packing, fast-flash placement and per-task stack budgets pass. No radio flash or new release was performed.
- [ ] Hardware comparison: BFO direction/pitch, audible filter benefit, weak/brief AM calls versus Normal at
  identical dwell and SQL. Simulator timing does not establish RF acquisition or maximum reliable scan speed.

## Latest scan decision

- [x] Implement and validate MENU 0 1 6 6, Channel SQL: Ignore by default, using the slot's level on all memories
  during fixed receive, SD2 and Zone Watch. Preserve saved overrides and allow explicit Use. Live and quick
  controls, defaults, BACK/undo and channel-to-VFO copy must follow the effective level. Persist the policy
  in the existing settings flag byte without moving records or allocating another flash region. 1,246 app tests,
  16 visual tests, 50 simulator journeys and host/ARM TX Clippy passed. Console source follows the matching pin;
  Installed normal tx beta2 (78a3ec2) on COM8 on 2026-11-28 after a fresh full 4 MB backup, independently
  CRC-verified. Native About shows 6/6 self-tests and valid calibration; settings/APRS, channels, zones,
  presets and the full persisted slot/LP/Watch payload compare identically. SSB patch preserved, Channel SQL
  Ignore and Zone only retained. DRY is volatile and off on this normal build after reboot. No RF transmissions
  were performed. Listening/weak-call validation and a public beta2 release remain pending.
- [ ] Evaluate adaptive AM receive gain on BK4829 with measured strong-signal overload and weak-signal behavior.
  Current AM reception uses the factory AGC configuration; SI4732 HF gain controls are separate. Any adaptive
  controller must preserve RSSI/squelch interpretation and reset correctly across retunes and AM/FM changes.
  This is distinct from qualifying short noise openings and does not yet establish their cause.
- [x] Remove automatic reference priority from Zone Watch for beta1. Zone only visits every eligible member
  once per pass; the visible memory counts once if it belongs to the zone. Combined watch includes the
  reference once per pass, omits its duplicate zone visit and keeps B/C watch. Earlier priority validation
  below describes historical development builds, not the beta1 policy. Dedicated SD2 priorities are unchanged.
- [x] Implement an optional fast AM RSSI precheck with full confirmation for candidates. Measure settled RSSI,
  missed weak/short calls and complete zone-cycle time before enabling it. Existing FM early rejection and
  the temporary AM dwell control remain separate; the f/s counter includes every completed RF check.
- [ ] Diagnose brief noise openings during AM Zone Watch before changing thresholds or timings. A read-only
  three-minute observation on installed build fc1c584 recorded nine openings on two AM memories, including
  noisy readings and a stronger low-noise event. Register reads interrupt sampling, so these captures do not
  establish accurate audio durations. Scan mode accepts the first open chip sample and holds through brief
  closures; test retune settling and consecutive fresh-sample qualification against short real calls.
  Some memories have SQL1 overrides while the reference has SQL4; make effective squelch and its source clearer.
  Consider a global-first control policy while retaining explicit per-channel overrides as an advanced option.
  No radio settings, calibration or firmware were changed during that observation.

## Independent versioning and first own release

- [x] Inventory implemented changes against Ferrite 0.9.7 (`940dd42`) in [README.md](README.md), separating
  current development source from the older published `v0.9.7-exp.1` download and from pending features.
  Present user-facing additions and baseline fixes, including scan speed and temporary AM speed control;
  keep implementation history, internal Zone Watch corrections and validation records in this plan.
- [x] Document independent release policy and migration responsibilities in [VERSIONING.md](VERSIONING.md).
  Firmware 1.0.0-beta1 is published at `dipole-v1.0.0-beta1`, source 7949346. Console has its own version.
  Keep the GitHub forks and original tags/history for selected upstream integration.
- [x] Implement the beta release checklist in VERSIONING.md: firmware/lockfile/manifest version, explicit product
  discovery and package matching, Dipole Console trust/update channels and full custom state export, standard
  tx build/validation, recovery instructions and complete assets. Renumbering alone needs no layout migration.
  Standard tx/reader/restorer built from clean source; package and helper signatures verified with Dipole's key.
  2,532 workspace tests passed (24 ignored), 18 Zone Watch tests passed, host/ARM TX Clippy and 14 package tests
  passed. The installed tx-bench image is not the normal release artifact. Hardware update/recovery and weak-call
  testing remain pending and are disclosed in beta notes.
- [ ] Retain selected upstream integration without requiring lockstep rebases. Publish contributions only
  when separately chosen; acceptance must not delay a Dipole feature or release.

## Receive fixes: implemented, radio validation pending

- [x] **Scan receive profiles:** use each memory's modulation, bandwidth, effective squelch, RX tone and receive
  tail during channel/zone scans. Restore the reference profile when appropriate. Cover mixed AM/FM/NFM lists,
  inherited settings, cache refresh, split-input scanning and stopping/restarting scans. Keep TX checks intact.
- [x] **Squelch indication:** replace the artificial blue threshold with the applied RSSI threshold and effective
  receive profile. The marker shows the factory RSSI threshold; SQL sensitivity and S units are independent. Tests cover
  defaults, programmed calibration, level0 and bands; scan hits and physical audio remain radio checks below.
- [x] **HF retuning audio (#224):** avoid repeatedly switching the amplifier off/on when retuning the same
  SI4732 mode. Preserve muting for receiver/mode transitions, TX recovery and failures. The owner confirmed
  the strong HF retuning clicks are gone on the radio.
- [x] **HF held arrows:** use a 200ms cadence directly in the tuning repeat generator, with no catch-up burst
  or second timer. Other keys/options keep their normal cadence. UI jitter, clock wrap and delayed ticks are
  covered by tests; on-radio command start intervals measured201-213ms. The owner accepted this behavior.
  Installed build remainsb13d040; receiver/AGC settling is distinct from the input cadence.
- [x] **Restore factory squelch:** remove the experimental SQL=S-meter mapping at the owner's request.
  Use original per-band RSSI/noise thresholds, hysteresis and receiver/software qualification. SQL0 stays
  open; SQL1-9 are sensitivity levels. No calibration writes or copied UV-K5 thresholds.
- [x] **Airband timing:** AM/NAM memories and AM ranges use the original70ms full-squelch window, bypassing
  early rejection. FM retains28ms/early probing. Missed-call/weak-signal validation still needs real traffic.
- [x] **Watch controls/hits:** priority reference in both zone modes; stop stale feeds and mute the old candidate
  before manual tuning, sync the complete reference and wait500ms before resuming. Stable ZO/ZW, watching
  status, background qualified-hit logging and last-hit footer. BACK opens manual Scan or Watch hits;
  another BACK stops. Squelch editor pauses zone and redraws header/meter independently. Radio checks pending.
- [x] Host regression tests, simulator checks and ARM clippy validation; retain separate commits so each fix
  can be reviewed or contributed independently. Validation: 2,466 workspace tests passed (24 ignored), all
  driver-feature tests passed, and 181 simulator UI tests passed with no failures. Host, ARM RX/TX-bench and
  reader clippy passed. Hardware reception and acoustic validation remain pending below.
- [ ] Remaining radio validation: confirm memory AM/FM/NFM profiles and SQL opening/closing on stable signals,
  scan detection and missed short transmissions. COM7 installs, backup/record checks, HF command timings,
  SEEK progress/cancel/band-end and the owner's click/listening checks are complete. Keep the verified backup
  and exact build identity with each further measurement; successful SEEK detection still needs a known station.
  Airband stop qualification is deferred at the owner's request until actual air traffic is available: a
  scan hit recorded S7 at reported SQL1, then stayed closed when parked; monitor later revealed a possible
  whistle/interference. Distinguish a real interfering carrier from a transient opening before changing timing.

## Next

- [x] **Watch scope clarity:** explain in Watch and Battery Save help that active zone scanning keeps RX awake.
  Show total zone members in parentheses on Home channel headers; retain the count when a long name is fitted.
  The owner selected VFO frequency-only behavior: retain the zone and Watch selection but pause its scanner
  until the active slot returns to channel mode. SD2 remains independent. Buildfc1c584 installed on COM8:
  2,529tests passed (24ignored), including10shortcut/transition journeys; host/ARM clippy and pack/placement pass.
  The sole obsolete packed-help expectation from the full run was corrected and its one-test target rerun.
  Reviewed23visual baselines: only member-count pixels and Watch help changed. The simulator covers A/B/C VFOs,
  no hidden candidates, unchanged ordinary watch masks and automatic channel-mode resume. Fresh settings,
  channels,zones,presets,LPs,reference and the whole settings-sector CRC matched; calibration valid,6/6self-tests,
  SSB installed,DryTX. Native Home shows the zone member count; Watch4 and the selected reference were retained.
  Linked image+300bytes,static RAM unchanged. Physical VFO/channel switching remains for owner observation;
  no remote key/knob experiments or RF transmissions were performed. Saved B/C zones remain unchanged.
- [x] **AM scan timing test control:** volatile MENU 0 1 6 5, 10-200ms in 5ms steps, default/reset
  70ms. Apply it to AM/NAM channel, zone and range checks, including priority checks; retain FM timing and full
  squelch qualification. Backend memory-scan pacing and cold-boot reset pass in the simulator. Build72e2a7b
  installed on COM8:2,526 workspace tests passed (24ignored),9shortcut/cold-boot journeys,host/ARMclippy and
  pack/placement checks passed. Linked image+388bytes and no additional static RAM relative to db919e3.
  Fresh settings,records,LPs,reference and the entire settings-sector CRC matched after install. Calibration
  valid,6/6self-tests,SSB installed,DryTX. Zone only resumed on the selected AM memory at about15f/s with default70ms.
- [ ] **AM acquisition and burst validation:** compare steady carriers and burst detection against a generator or simultaneous SDR
  reference, including weak signals, strong-to-weak changes, list size and mixed bands. Fastest reliable timing
  remains a measurement task; f/s alone is not a reception test.
- [x] **HF SEEK edge restart:** after a seek halts at a band limit, a new press starts from the opposite edge
  in that band's raster. Preserve explicit completion/cancellation and keep the 18MHz receiver-path boundary;
  do not silently change to MW when a full-range seek stops at 1.8MHz. Command ordering,9/10kHzMW and SW edge
  cases pass host tests; included in72e2a7b. Reception and repeated seeks at a physical band edge remain to be
  confirmed by the owner. No remote tuning, knob experiments or RF transmissions were performed for this install.
- [x] **Shortcut toast and scan rate:** keep the centered LP title intact while live fields update around its
  rounded box; dismiss it on adjustment so the changed value is visible immediately. Show completed frequency
  checks per second (`f/s`) after the watch indicator on Home and Scan, retain the clock and use an overflow
  dot for status items that do not fit. Count actual backend checks, including reference revisits, with a
  one-second rate window. No RF timing, calibration or persistent-format changes. Build db919e3 installed on
  COM8: 2,521 workspace tests passed (24 ignored), eight shortcut/cold-boot journeys, host/ARM clippy and
  pack/placement checks passed. Calibration valid, six self-tests passed, SSB installed and Dry TX retained.
  Fresh settings/channels/zones/presets and the entire settings-sector CRC matched, including LPs, reference
  and Watch Off as selected before installation. Linked image +1,864 bytes; static RAM +56 bytes. The owner
  confirmed on the radio that the LP3 toast no longer flickers. The f/s indicator is also visible in use;
  validating reception at different scan rates remains separate. No remote key/knob experiments were performed.
- [ ] **Further Watch interruptions:** distinguish an explicit Off command, a paused zone and enabled
  Watch with a stopped RF scanner if another interruption is reported. MENU 0 1 1 retains the normal
  editor's BACK undo and OK keep behavior. AM dwell edits retain RF progress in both simulated zone modes.
- [x] **Watch hit-list navigation:** BACK returns Home without changing Watch or stopping RF, with the
  dedicated Scan tool's stop controls preserved. Both zone modes pass confirmed-hit, resumed-check and
  repeated hit-list navigation tests. Native checks on build `1be073d` confirmed repeated Hits/Home and AM
  dwell edits retain Zone only and RF progress, with configuration preserved and 6/6 self-tests.
- [x] **Beta2 release preparation:** AM/NAM scan dwell defaults and resets to 50ms, with its existing
  temporary 10-200ms control retained. Remove the temporary Watch trace and its UI selector from release
  builds; retain the functional navigation fix. Existing private diagnostic captures remain outside Git.
- [ ] **HF SEEK:** publish current search frequency and explicit completion/no-station/timeout/cancel states;
  these are implemented with per-band search limits, explicit MW9/10kHz spacing and SW AM antenna settings.
  Validate reception against a known audible station; progress/cancel/end-state tests do not establish sensitivity.
- [x] HF follow-up software validation:2,475 workspace tests passed (24 ignored),21 SI4732 all-feature tests
  passed and28 modes/keys simulator UI tests passed. Host and ARM RX/TX-bench clippy passed. No persistent
  record layout or calibration changes.
- [x] **HF power-line filter:** SI4732 AM_CHANNEL_FILTER bit8, On/Off via LP8 and HF options; saved in DPLF.
  Audible effectiveness remains a hardware check.
- [x] **Manual BFO:** independent signed offset with SIDE1 + knob, reset and menu control. Reuses existing HF
  per-band storage; AM/FM behaviour is preserved. Pitch/sign on a real SSB/CW station remains to be checked.
- [ ] **RSSI/noise floor:** investigate high S6/S7 readings with SQL0 at a fixed frequency; record raw RSSI,
  noise and receiver mode, and compare local interference/USB connection before changing calibration. The
  current closed-squelch Home meter is clamped at S1, so opening it reveals previously hidden RSSI readings.
  The owner reports S7/S8 with the cable and S4 unplugged under monitor, with similar audible background;
  calibration work is deprioritized for now.
- [x] **Activity signal history:** replace fixed-height bars with peak S1-S9/S9+10 height in the existing32
  intervals of1.875seconds. Keep carrier/TX criteria, chronological movement, SD2 and watch-hit semantics.
  48bytes of packed volatile RAM; no flash/config format change. Validate rendered heights and peak aging.
  Build7a4aa2a installed on COM8:2513workspace tests pass (24ignored),7cold-boot/LP journeys,host/ARMclippy,
  placement/packing pass. Six visual baselines changed only inside existing histogram bars. Linkedcode+332B,
  RAM+48B. Calibration valid,6/6self-tests,SSB installed,DryTX. Fresh Settings/channels/zones/presets and the
  entire saved app-state sector CRC matched after install, including Watch4/LP/reference and latest SQL values.
- [ ] **Local interference:** owner reports a major improvement after unplugging the programming USB and
  suspects a nearby transformer; do not recalibrate squelch against that interference. At SQL9 the
  chip itself opened with RSSI above its applied calibrated gate. Later samples during Zone Watch were closed;
  they are not a controlled same-frequency A/B test. Real airband voice/weak-call capture remains pending.
- [ ] **Scan performance (#269):** measure retune IO, real dwell, channel-cache pending time and missed short
  signals with APRS/Tracker/KISS off first. Compare identical lists/configuration and LCD awake/asleep.
  Initial COM7 comparison (`b13d040` -> `365930d`), same active-zone scan with A+B watch and no active data:
  about 8.87 -> 9.10 within-turn frequency changes/s awake, 8.86 -> 9.09 asleep, a small 2-3% gain. LCD state made
  little difference in this view. Step time within a watch turn is now 70ms instead of about 44ms: time away
  no longer consumes the receive window. Counts omit partial turns; this is not a sensitivity measurement.
- [x] Feed pending scan channels before expensive UI rendering. Keep the existing cache/prefetch sizes and the
  disabled deadline wake. Periodic scan polling includes IO in its period, yields after overruns and never
  catches up in a burst. Restart step/priority listening time when a channel scanner regains its receiver.
- [ ] Evaluate conservative/fast/adaptive scan timing by band and mode; preserve reliable squelch/tone detection.
  Early memory rejection implemented for SD2 and both zone modes: two fresh quiet samples, applied per-memory
  RSSI/noise limits with loose guards, full squelch/tone confirmation for candidates, full wait on wake/watch
  return/demod changes. No shared-floor gate, new storage or LCD100ms limiter. Measure weak/short calls and
  cross-band capture; early sample guard10ms normally advances clearly quiet channels at20ms on current polling.
  Buildb0c69a8 installed on COM7: same-zone samples improved Zone only33.29->40.11 and SD2 33.35->39.67changes/s;
  full-check guards remain active.2,506 tests passed,24 ignored; native UI/LP4/SD2 and byte-identical settings,
  records/reference/LP readback passed. Payload631 unchanged, scanner60 bytes unchanged; bench trace adds16RAM.
  Current policy after missed-airband reports: AM/NAM70ms without early rejection, FM28ms with guarded probe.
  Earlier rates above describe historical builds, not capture sensitivity. Retune IO is about1.3ms. Measure
  weak/short calls, cross-band/mode settling and every watched slot's listening window. Zone Watch revisits
  the reference between candidates, so measure zone sweep time separately from SD2 and UI update speed.
- [x] Add Zone only as a fifth Watch choice. The owner's latest preference supersedes equal zone visits:
  prioritize the visible reference between candidates, without polling B/C. Preserve saved/off state and LP4.
  Home says watching, with ZO/ZW/ZP indicators. DPLWv1 storage preserves the older DPLE LP prefix;
  an older reader falls back to Watch Off (active only). Hardware validation recorded separately after install.
  Build9b6b5a6 installed on COM7: native Zone/ZO, combined ZW, LP4 and independent SD2 checks passed. Zone only
  measured202 changes/6.08s (33.2/s, 30ms per actual step), with no B/C turns. Exact Settings/channels/zones/
  presets/reference/LP readback passed;631-byte saved payload, calibration valid.2,501 workspace tests passed,
  24 ignored, host/ARM clippy and pack/placement passed. Weak/short-call and mixed-band capture remain pending.
- [ ] Measure whether keeping the two band-specific Beken receivers ready can overlap tuning/settling without
  compromising the selected RF path, audio or packet capture. Treat same-band lists separately; do not assume
  the second chip is an interchangeable receiver for every frequency.
- [ ] **Pixel-perfect fonts:** evaluate bitmap fonts without antialias and their rendering/transfer cost after the
  first three fixes. Measure scanning and redraw separately; keep existing appearance selectable if appropriate.
  Also consider repainting only changed digits and reducing scan-display refresh independently of RF speed.
  Evaluate a100ms display refresh limit specifically for SD2 before adopting it; the owner left it for later.
- [x] **Zone Watch (#156):** original watch plus the manually active slot's zone; stable reference channel,
  complete temporary RX profile, regular reference/A/B/C visits, hold on reception, correct held-channel TX
  identity/offset/tone and receive-only checks. No zone means original behavior. Respect skip/off/APRS/relay.
  Implemented as the fourth Watch choice, A+B+C+Zone, with alternating reference/zone visits. The extra zone
  suspends while APRS/KISS/Tracker/Pager owns C; ZW/ZP and Status indicate running/suspended. Build365930d is
  installed on COM7. Verified native ZW, RF-tool ZP/resume and byte-identical reference
  slots/LP bindings after restoring the original A+B scan. 2,492 workspace tests passed (24 ignored), actual
  flash-store cold boot passed, host/ARM RX/TX-bench clippy and fast-flash/pack checks passed.
- [ ] **Zone Watch traffic validation:** weak/short calls, held-channel audio, and enabling/disabling data
  around real packets. Host tests check exact hit identity, tones/offsets and RX-only; no RF TX was performed.
- [x] **Zone Watch interaction correction:** background probes retain the reference on every Home layout;
  only confirmed hits are displayed, with ZW as the indicator. Keep the independent Scan tool/SD2 behavior and
  preserve the A+B+C+Zone selection through its use and LP4 toggles. Do not change the Scan engine or timings.
  Build `d3ab461` installed on COM7: twelve native background samples retained the reference, SD2's separate
  Scan start/stop preserved the mode, LP4 Off/on restored A+B+C+Zone, and MENU 0 1 1 reflected it. Native LPs,
  reference state, Settings and all records matched; 2,496 workspace tests, pixel equality on all Home layouts
  and four cold-boot/shortcut journeys passed. Left Home with Zone Watch active and manual Scan stopped.
- [x] **Retain dedicated SD2 scanning:** the owner confirmed it remains necessary, especially for scanning VFO
  frequency ranges. Keep it independent of Zone Watch; removing it is no longer a pending decision.

## Compatibility and maintenance

- [x] Replace the unversioned LP app-state tail with a DPLE version-1 extension (eight-byte header, 21-byte body)
  and migrate old Dipole/upstream records. Combined payload 622/1024 bytes; no new flash region or calibration
  writes. Review upstream state formats/maps before rebasing; legacy untagged tails remain inherently ambiguous.
  Native migration verified from a 613-byte legacy payload to 622: exact LP8 -> MENU 0 3 3 and common 167-byte state
  preserved. Settings, channels, zones and presets compare identically; calibration valid, 6/6 self-tests.
  See [CUSTOMIZATION.md](CUSTOMIZATION.md#storage-compatibility-and-upstream-rebases).
- [x] Dipole Console source: own identity/key, pinned firmware, offline bundled tools and LP0-9/Watch editor over
  the versioned Dipole API. `.dipole` codeplugs include loaded custom state and import legacy v1/v2 codeplugs.
  Online updates are disabled for beta1. 184 core tests (1 ignored), 94 Node tests (1 skipped), the LP/Watch
  backup/write/readback/export journey, three channel-write verification scenarios and production offline boot
  passed. Existing layout 2->3 migration is distinct from future Dipole schema migrations; stock exports omit LPs.
  Windows application packaging and final Console publication are tracked with its release workflow.
- [ ] Optional upstream reports/patches after validation, only when chosen. Link existing issues #224/#269/#156 as applicable;
  keep diagnosis, reproduction, own implementation and actual test results together. Acceptance does not block
  Dipole development. Review contributor terms before any contribution requiring an agreement.
  v0.9.8's contribution guidance requests an issue with a sample diff and reproduction/validation, rather than
  a PR. Keep that reporting work independent of the owner's explicitly requested Dipole fork.
- [x] Integrate reviewed upstream changes without rewriting published Dipole releases. Current development
  integrates Ferrite through `18e79592`, preserving Dipole's receiver qualification, complete scan profiles,
  Zone Watch, shortcuts and saved timing. See VERSIONING.md for provenance and package compatibility.
- [ ] Reduce and validate the combined UI/interrupt stack budget. The DSP reductions, per-task build budgets
  and runtime floor guard are integrated; the optional nested analysis still requires a separate review.
  Measure the Dipole image itself and retain this limitation in release validation.
- [x] Include complete installation/backup/rollback instructions, exact build identity and known limitations in beta1.
- [x] Publish the receive/HF/Watch source on main and the first signed independent Dipole beta. Firmware release
  source is 7949346; later documentation commits do not change its image or tag. The radio was on fc1c584 at
  beta1 publication; the later beta2 installation is recorded above.

## Completed baseline

- [x] Dipole fork, product name, boot wordmark and experimental release `v0.9.7-exp.1`.
- [x] Configurable numeric long presses (#157), in-radio assignment UI and persistence on the current base.
- [x] Documented the LP storage migration limitation and stock Console export limitations.

Exploratory receiver/decoder ideas remain research questions, not scheduled implementation work.

## HF survey

- [x] Implement a sequential SI4732 HF scope with independent saved acquisition settings, muted sweeps,
  selected-point listening and restoration of the resident HF receiver without a patch reload.
- [x] Extend optional configuration transport, persistence and matching Console custom backups without moving
  the common Settings prefix, memories, calibration or layout 3 regions.
- [ ] Measure HF tune/settle time, weak-signal visibility, listening and restoration on hardware.

## Upstream integration: 2026-11-29

- Integrate Ferrite through ce27e59, retaining Dipole RX profiles, software SQL and the accepted scan timings.
- Incorporate Pager/decoder ownership fixes, satellite monitor behaviour, S-meter peak hold, APRS fixes and ACARS frequency records/scan.
- Keep product versions separate from storage schemas; beta5 retains layout 3 and the existing Dipole extensions.
- Validate legacy settings/custom tails, ACARS sector isolation, power-cut recovery, host/radio builds and Console optional-record handling.
- Hardware RF reception and satellite/data-service validation remain separate from simulator checks.
- ACARS detail wrapping avoids repeated long-prefix measurements during Live View readback. Repeat the BLE
  session on hardware; the reported watchdog restart's cause is not yet confirmed.

## Battery indication

- [x] Use the existing estimated state of charge for proportional icon fill, rather than stock's four steps.
- [ ] Characterise the pack's discharge curve under measured loads before revising the voltage-to-charge model.
  Accurate remaining mAh require current/capacity measurements that the present firmware does not provide;
  nominal pack capacity alone does not establish remaining charge or account for battery ageing.

## Receiver diagnostic follow-up

- Capture the outdoor AM Zone Watch condition that remains audible at high SQL in both detector modes.
  Current volatile samples are insufficient to attribute the reported opening. Keep the applied thresholds,
  admission decision, final audio route, REG_47 readbacks and amplifier inputs together; preserve transitions
  through quiet polling and use the existing event-log region for the owner-authorised diagnostic trial.
- Fix the scope's missing paused indication when Zone Watch leaves it without a sweep. Review receiver/path
  ownership before considering the second BK4829 for simultaneous scope updates; do this after the SQL case.
- Validate scope/strip SQL consistency: follow the selected detector and ordinary AM qualification, and use
  the active slot's SQL for dedicated scope listening. Keep separate diagnostic records for this path.
- Separate receiver policy from views: scope, ordinary receive and background watch should consume the same
  selected detector/admission policy. A layout change must not silently select another squelch implementation.
- Validate AM software SQL at the same observation cadence in a scan hit and its squelch editor. Preserve
  Battery Save independently. Reject old squelch/tone evidence after a scan retunes the chip within a tick.
  Persistent captures include commanded openings with passing measurements at maximum SQL; the remaining
  RF/noise discrimination still needs a controlled receive comparison, without changing factory calibration.

## Upstream integration: 2026-12-02

- Integrate Ferrite through `4ccb6df2`: shared-chip Watch turns, relay-compatible CB scan lists, implicit zones,
  SSB band continuity, relay refusal feedback, KISS frame batching, POCSAG names/polarity, APRS units, panel
  wake/write timing, PIN/SSTV fixes, Beep Max and the Colour theme.
- Preserve Dipole's detector policy, qualification, timings, Zone Watch scheduler, HF scope and modifier keys.
- Preserve existing theme IDs and menu paths. Keep Channel SQL's flag and append the two new setting bytes.
- Validate old settings, new pager records, simulator screens/keys, ARM builds and matching Console before push.
- Keep RF validation separate; no hardware transmission, flashing or release is part of this integration.

## Upstream integration: 2026-12-03

- Integrate the full Ferrite 0.9.10 release and six later improvements through 2b07690d.
- Retain Dipole reception qualification, software SQL default, HF patch loader/scope, Zone Watch and shortcuts.
- Append Airband at native Settings byte426 and menu0735; explicitly translate official426 records.
- Preserve saved waterfall Off and channel settings; review distance placement and the taller waterfall visually.
- Include verified Ferrite baseline/unreleased provenance in every release through tools/upstream-notes.py.
- Validate host, store migration/power-cut, simulator pixel/repaint/flicker and ARM TX/trace builds, plus Console.
- Hardware reception and the combined nested-interrupt stack analysis remain separate validation tasks.
