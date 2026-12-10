# Dipole configuration API v1

Dipole 1.0.0-beta1 retains link protocol1 and existing HELLO/INFO lengths. Clients discover the additional
API using normal `READ`, record kind **0x70**, index1. Older firmware refuses this record; do not infer product
identity from a version string. Normal session authorization and record-write rules apply.

## Discovery: index1, read only

`DPI1`, then three length-prefixed UTF-8 strings (one byte per length): product `dipole`, firmware version,
git build ID. Five final bytes identify link protocol, SPI layout, common app-state schema, DPLE schema and
DPLW schema. The current values are `1, 3, 2, 1, 1`. Refuse malformed or unknown API formats.

## Custom settings: index0

The complete record is 25 bytes: ASCII **DPC1**, one Watch byte (0 Off,1 A+B,2 A+B+C,3 A+B+C+Zone,4 Zone only),
then ten little-endian u16 LP paths in digit order0-9. Zero selects the factory action. Other values use the
radio's menu-path encoding: length1-3 in the high nibble, then the three path nibbles. Paths are after MENU0;
for example LP8 -> MENU033 is `0x2330`. Quick settings use paths `[0, digit]`.

`WRITE` accepts only a complete, recognized record. All paths and Watch are validated before
any field changes. The receiver performs no RF transmission. The existing app-state persistence saves the
result; this API allocates no new flash region and does not expose calibration writes. Clients must save a
backup and read the record back after writing. Updating LP bindings does not bypass invocation restrictions.

This transport record is distinct from the DPLE/DPLW flash encoding and from Console's
`dipole-custom-settings` JSON format. Future schema changes
need explicit migration and unknown-version handling; a public release number is not a format selector.

## Tuning intervals: optional index2

Read/write record **DPT1**, exactly seven bytes: four ASCII header bytes, a little-endian u16 HF arrow-repeat
interval (30–1000 ms in steps of 10), and a u8 AM/NAM scan dwell (10–200 ms in steps of 5).
Defaults are 150 ms and 50 ms respectively.
On the radio, hold MENU in HF and select Arrow repeat; AM dwell is MENU 0 1 6 5.
The complete record is validated before either value changes. AM dwell is applied to the receiver immediately;
both fields use normal app-state persistence. The common Settings record and index0 retain their lengths.

Clients probe index2 and handle an unsupported-record response from older firmware. They must not write timing
preferences to a target that lacks support. Console's custom JSON format2 includes a `tuning` object with
`hfRepeatMs` and `amDwellMs`; format1 remains readable and leaves the radio's timing preferences unchanged.

## Adaptive software squelch: optional index3

**DPS1**, exactly 22 bytes. The 18-byte body contains eight u8 values: `profile` (0 Calibrated, 1 Adaptive), base margin dB (0–20), level step dB (0–6), RSSI hysteresis dB (0–12), noise open, noise close, noise ceiling and learning noise (0–127). Open must be below close; ceiling and learning noise must be at least close. Five little-endian u16 values follow: settle (10–100 ms, step5), open confirmation (10–250, step10), close confirmation (10–500, step10), minimum open (0–1000, step10), learning (100–10000, step100).

The complete record is validated before mutation. Software must also be selected in the common Settings record; this record never silently changes that selector. Learned references are volatile and not transported. Unsupported targets refuse index3; clients must probe before writing, preserve existing records and verify readback. Newer/unknown persistent tails refuse configuration writes rather than replacing data with defaults.

Console JSON format3 adds `sql` with camelCase keys (`profile`, `marginDb`, `stepDb`, `rssiHystDb`, `noiseOpen`, `noiseClose`, `ceiling`, `learnNoise`, `settleMs`, `openMs`, `closeMs`, `minOpenMs`, `learnMs`). Formats1/2 remain readable and do not reset the target's SQL preferences.

## Unified method: optional index4

**DPM1**, exactly five bytes: header followed by 0 Chip, 1 Calibrated or 2 Adaptive. A validated write changes the existing `sq_soft` engine flag and (for software methods) the existing DPLS profile together, preserving all other preferences. There is no new persistent record or partition. Index3 DPS1 remains unchanged for older clients.

The visible radio menu is MENU 0 9 5: Method at item1, adaptive thresholds at2–7, Timing at8 and Learning at9. Existing 017x/018x/019x shortcut IDs remain valid; displays show their corresponding Squelch path, including 0958x/0959x for the linked sections. Their u16 wire encoding does not grow.

Console JSON format4 optionally includes `method` with DPM1's values. Formats1–3 remain readable. A client must probe method support before making any writes from a format4 file, validate method/profile consistency, and verify both records after writing. Omitted method fields leave the engine selector unchanged.

## Receive preferences: optional index5

**DPR1**, six bytes: magic followed by canonical booleans for the SI4732 AM 100 Hz high-pass and Fast AM scan.
Both default to zero. JSON format5 adds `receive: { hfAcFilter, amFast }`. Earlier formats remain readable;
omitted receive preferences leave those settings unchanged.

## HF scope: optional index6

**DPE1**, exactly 16 bytes, with this 12-byte body:

| Body offset | Field | Encoding / accepted values |
| --- | --- | --- |
| 0–6 | Reserved | Seven opaque bytes; preserve unchanged when editing |
| 7 | HF scope bars | u8: 30, 60 or 120; default 30 |
| 8–9 | HF scope point spacing | LE u16 in 10 Hz units, 100–50000, multiple of 100; default 500 |
| 10–11 | HF scope extra settle | LE u16 milliseconds, 10–500; default 20 |

The complete record is validated before mutation, and writes are refused during keyed transmission or when
an active HF scope would have an invalid span. A valid acquisition change restarts the sweep coherently.
The reserved prefix has no operational effect. Reading or writing this record never keys the transmitter.

Console JSON format 7 adds `hfScope` with `reserved`, `bars`, `stepKhz` and `settleMs`. Spacing in JSON is
integer kHz. Formats 1–6 remain readable; the optional index6 payload from format 6 is imported with its
reserved prefix intact. Absent scope preferences leave existing settings unchanged. Clients probe index6,
preflight restore support before any writes, and verify readback. Ordinary Settings and indices are unchanged.

## Zone after RX: optional index7

**DPZ1**, five bytes: magic followed by a canonical boolean, zero Return (default), one Stay. JSON format 8
adds `zoneStay`; absent fields leave the choice unchanged.

## Band scope Listen audio: optional index8

**DPG1**, five bytes: magic followed by a canonical boolean, zero Open (default), one Squelch. Open makes
manual listening an audio monitor and automatic listening use the captured red-line threshold. Squelch
uses the selected receiver method and level for both. The Single + scope strip and HF scope are unaffected.
Writes validate the entire record, refuse read-only state or keyed transmission, and update a current listen
without changing its frequency or the selected slot. Invalid input changes nothing.

The optional DPLG v1 app-state extension has an eight-byte header and one-byte boolean body. Common Settings
remains 427 bytes and no partition changes. Missing tails default to Open; unknown or torn data is read-only.
JSON format 9 adds `scopeSql`. Formats 1–8 remain readable; an absent field preserves the radio's choice.
Clients probe index8 before any restore writes and verify readback, including canonical false values.

## Capabilities: index9, read only

`DPF1` followed by one feature-bit byte. Bit 0 announces two SSTV pictures to send (slots 0/1), with
received pictures in slots 2/3. Absence of this record means legacy Dipole picture ownership; a Console
must not infer this capability by comparing a Dipole product version with a Ferrite product version.
This record changes no existing response length or persistent storage and accepts no writes.
