# Dipole development plan

Updated: 2026-11-28. Product branch: Dipole; upstream contributions proceed independently of Dipole releases.

## Receive fixes: implemented, radio validation pending

- [x] **Scan receive profiles:** use each memory's modulation, bandwidth, effective squelch, RX tone and receive
  tail during channel/zone scans. Restore the reference profile when appropriate. Cover mixed AM/FM/NFM lists,
  inherited settings, cache refresh, split-input scanning and stopping/restarting scans. Keep TX checks intact.
- [x] **Squelch indication:** replace the artificial blue threshold with the applied RSSI threshold and effective
  receive profile. The marker and SQL1-9 now use the same S-unit scale; noise/tone checks still apply. Tests cover
  defaults, programmed calibration, level0 and bands; scan hits and physical audio remain radio checks below.
- [x] **HF retuning audio (#224):** avoid repeatedly switching the amplifier off/on when retuning the same
  SI4732 mode. Preserve muting for receiver/mode transitions, TX recovery and failures. The owner confirmed
  the strong HF retuning clicks are gone on the radio.
- [x] **HF held arrows:** use a 200ms cadence directly in the tuning repeat generator, with no catch-up burst
  or second timer. Other keys/options keep their normal cadence. UI jitter, clock wrap and delayed ticks are
  covered by tests; on-radio command start intervals measured201-213ms. The owner accepted this behavior.
  Installed build remainsb13d040; receiver/AGC settling is distinct from the input cadence.
- [x] **Squelch scale:** requested default mapping SQL1-9 = S1-S9, SQL0 always open, matching the live S-meter.
  Preserve calibrated noise/hysteresis without writing calibration. Validate S4 rejection at SQL6, S4 opening
  at SQL4, hysteresis, tones and scan behavior. Document the changed meaning of saved SQL numbers.
- [x] Host regression tests, simulator checks and ARM clippy validation; retain separate commits so each fix
  can be reviewed or contributed independently. Validation: 2,466 workspace tests passed (24 ignored), all
  driver-feature tests passed, and 181 simulator UI tests passed with no failures. Host, ARM RX/TX-bench and
  reader clippy passed. Hardware reception and acoustic validation remain pending below.
- [ ] Remaining radio validation: confirm memory AM/FM/NFM profiles and SQL opening/closing on stable signals,
  scan detection and missed short transmissions. COM7 installs, backup/record checks, HF command timings,
  SEEK progress/cancel/band-end and the owner's click/listening checks are complete. Keep the verified backup
  and exact build identity with each further measurement; successful SEEK detection still needs a known station.
  Airband stop qualification is deferred at the owner's request until actual air traffic is available: a
  Baires-Ctl hit recorded S7 at reported SQL1, then stayed closed when parked; monitor later revealed a possible
  whistle/interference. Distinguish a real interfering carrier from a transient opening before changing timing.

## Next

- [ ] **HF SEEK:** publish current search frequency and explicit completion/no-station/timeout/cancel states;
  these are implemented with per-band search limits, explicit MW9/10kHz spacing and SW AM antenna settings.
  Validate reception against a known audible station; progress/cancel/end-state tests do not establish sensitivity.
- [x] HF follow-up software validation:2,475 workspace tests passed (24 ignored),21 SI4732 all-feature tests
  passed and28 modes/keys simulator UI tests passed. Host and ARM RX/TX-bench clippy passed. No persistent
  record layout or calibration changes.
- [ ] **HF power-line filter:** expose the SI4732 AM power-line rejection option (100Hz audio high-pass,
  AM_CHANNEL_FILTER bit8), with On/Off and listening checks. It is currently disabled and has no menu control.
- [ ] **Manual BFO:** review the existing SSB/CW fine tuning and expose a discoverable independent BFO offset,
  signed Hz display and reset. Explain when it applies, its offset range and interaction with RF tuning;
  preserve AM/FM behavior and define storage migration before adding persistent fields.
- [ ] **RSSI/noise floor:** investigate high S6/S7 readings with SQL0 at a fixed frequency; record raw RSSI,
  noise and receiver mode, and compare local interference/USB connection before changing calibration. The
  current closed-squelch Home meter is clamped at S1, so opening it reveals previously hidden RSSI readings.
  The owner reports S7/S8 with the cable and S4 unplugged under monitor, with similar audible background;
  calibration work is deprioritized for now.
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
  Owner selected an experimental fixed28ms step on Nov28, including the existing14ms earliest-hit rule.
  Earlier70ms measurements below describe the previous build. Weak/short calls and mixed bands remain unproven.
  Rechecked after the owner's speed question: channel SD2 scans and Zone Watch still share a fixed70ms step;
  this is a conservative software policy, not a measured hardware maximum. Retune IO is about1.3ms. A future
  adaptive mode should reject clearly quiet channels after a measured30-40ms probe, while preserving the full
  squelch/tone confirmation and conservative band/mode/wake settling. Do not simply reduce STEP_MS: it also
  controls the earliest accepted hit. Measure weak/short-call capture and all watched slots' listen windows.
  Zone Watch also revisits the reference after each candidate; its zone sweep rate must be measured separately
  from manual Scan and from UI updates. Current code/settings/image remain unchanged by this review.
- [x] Add Zone only as a fifth Watch choice: every eligible active-zone memory once per sweep, no inserted
  reference and no other voice slots polled. Preserve saved slot/off state, LP4, SD2 independence and hit identity.
  Home state says Zone, with ZO/ZW/ZP indicators. Optional DPLW v1 extension preserves the older DPLE LP prefix;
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
- [ ] Revisit whether the independent Scan tool is useful later; the owner explicitly asked to leave it alone now.

## Compatibility and maintenance

- [x] Replace the unversioned LP app-state tail with a DPLE version-1 extension (eight-byte header, 21-byte body)
  and migrate old Dipole/upstream records. Combined payload 622/1024 bytes; no new flash region or calibration
  writes. Review upstream state formats/maps before rebasing; legacy untagged tails remain inherently ambiguous.
  Native migration verified from a 613-byte legacy payload to 622: exact LP8 -> MENU 0 3 3 and common 167-byte state
  preserved. Settings, 222 channels, 5 zones and 4 presets compare identically; calibration valid, 6/6 self-tests.
  See [CUSTOMIZATION.md](CUSTOMIZATION.md#storage-compatibility-and-upstream-rebases).
- [ ] Console support for LP assignments: decide the dedicated interface and editor/export format if PC editing
  is wanted. Current stock Console settings remain compatible with this firmware base but do not export LPs.
- [ ] Prepare focused upstream reports/patches after validation. Link existing issues #224/#269/#156 as applicable;
  keep diagnosis, reproduction, own implementation and actual test results together. Acceptance does not block
  Dipole development. Review contributor terms before any contribution requiring an agreement.
  v0.9.8's contribution guidance requests an issue with a sample diff and reproduction/validation, rather than
  a PR. Keep that reporting work independent of the owner's explicitly requested Dipole fork.
- [ ] Integrate upstream changes deliberately without rewriting published Dipole releases; reconcile fixes
  accepted upstream and rerun appropriate compatibility checks.
  Checked v0.9.8 (54a1c62): six commits beyond our 940dd42 base, mainly release metadata, tests, contribution
  guidance and stock-icon reporting. Its RF/runtime/storage changes were already in our base. Later main
  changes, including S-meter peak hold, remain separate from this scan/Zone Watch work. Review/fetch only;
  v0.9.8 has not been merged into the current feature branch.
- [ ] Keep installation/backup/rollback instructions and build identity current on experimental releases.
- [ ] Publish the validated receive-fix branch and prepare the next experimental release when requested;
  the current receive/HF changes remain local and are installed on the owner's radio.

## Completed baseline

- [x] Dipole fork, product name, boot wordmark and experimental release `v0.9.7-exp.1`.
- [x] Configurable numeric long presses (#157), in-radio assignment UI and persistence on the current base.
- [x] Documented the LP storage migration limitation and stock Console export limitations.

Exploratory receiver/decoder ideas remain research questions, not scheduled implementation work.
