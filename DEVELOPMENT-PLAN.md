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
- [ ] Feed pending scan channels before expensive UI rendering; adjust prefetch/cache only if measurements show
  stalls. Investigate the disabled deadline wake and its historical hangs before enabling it.
- [ ] Evaluate conservative/fast/adaptive scan timing by band and mode; preserve reliable squelch/tone detection.
- [ ] **Pixel-perfect fonts:** evaluate bitmap fonts without antialias and their rendering/transfer cost after the
  first three fixes. Measure scanning and redraw separately; keep existing appearance selectable if appropriate.
  Also consider repainting only changed digits and reducing scan-display refresh independently of RF speed.
- [ ] **Zone Watch (#156):** original watch plus the manually active slot's zone; stable reference channel,
  complete temporary RX profile, regular reference/A/B/C visits, hold on reception, correct held-channel TX
  identity/offset/tone and receive-only checks. No zone means original behavior. Respect skip/off/APRS/relay.

## Compatibility and maintenance

- [ ] Replace the current unversioned LP app-state tail with an identified, versioned Dipole record and migrate
  old Dipole/upstream records. Review flash allocation and upstream map changes before changing storage/rebasing.
  Complete this before adding further persistent Dipole settings or adopting upstream state-format changes.
  See [CUSTOMIZATION.md](CUSTOMIZATION.md#storage-compatibility-and-upstream-rebases).
- [ ] Console support for LP assignments: decide the dedicated interface and editor/export format if PC editing
  is wanted. Current stock Console settings remain compatible with this firmware base but do not export LPs.
- [ ] Prepare focused upstream reports/patches after validation. Link existing issues #224/#269/#156 as applicable;
  keep diagnosis, reproduction, own implementation and actual test results together. Acceptance does not block
  Dipole development. Review contributor terms before any contribution requiring an agreement.
- [ ] Integrate upstream changes deliberately without rewriting published Dipole releases; reconcile fixes
  accepted upstream and rerun appropriate compatibility checks.
- [ ] Keep installation/backup/rollback instructions and build identity current on experimental releases.
- [ ] Publish the validated receive-fix branch and prepare the next experimental release when requested;
  the current receive/HF changes remain local and are installed on the owner's radio.

## Completed baseline

- [x] Dipole fork, product name, boot wordmark and experimental release `v0.9.7-exp.1`.
- [x] Configurable numeric long presses (#157), in-radio assignment UI and persistence on the current base.
- [x] Documented the LP storage migration limitation and stock Console export limitations.

Exploratory receiver/decoder ideas remain research questions, not scheduled implementation work.
