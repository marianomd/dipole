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
