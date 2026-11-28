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

`WRITE` accepts only index0 and only a complete, recognized record. All paths and Watch are validated before
any field changes. The receiver performs no RF transmission. The existing app-state persistence saves the
result; this API allocates no new flash region and does not expose calibration writes. Clients must save a
backup and read the record back after writing. Updating LP bindings does not bypass invocation restrictions.

This transport record is distinct from the DPLE/DPLW flash encoding and from Console's
`dipole-custom-settings` JSON format1. Current flash schemas/layout remain unchanged. Future schema changes
need explicit migration and unknown-version handling; a public release number is not a format selector.

## Watch diagnostics: UI selector 5

Beta2 source adds a read-only `UI` selector **5**, also available through `STREAM(UI, 5)` on normal builds.
Older firmware returns `BadArg`. With the Python link tool:

```sh
python tools/ferrite_link.py PORT ui watch
```

The `watch-debug v=1` header reports the selected/remembered Watch modes, active slot, zone phase,
pause reason, AM dwell, pending commands and completed RF check counters. The bounded RAM trace holds the
last 64 input, dispatch, screen, Watch, scanner-command and RF-state events, plus five-second progress and
queue samples. The latest explicit Watch-Off event is retained separately when older history is overwritten.

Each event has a sequence number, boot-relative milliseconds, Watch mode, slot and screen context.
Watch changes carry an explicit cause, such as a shortcut, editor BACK undo, Console write or scan stop.
Key codes use `ferrite_core::keys::MAP`; press values are 0 short, 1 long, 2 repeat and 3 long release.
The remote flag distinguishes link-generated input from physical buttons. Zone phase values are 0 Off,
1 Running, 2 Settling, 3 Reply and 4 ManualScan; masks use bits 0-2 for A/B/C.

A dump fixes its event sequence range at request time and reports any entries overwritten during transfer.
Reading does not clear or stop diagnostics. The trace is lost at reboot, writes no flash and contains no
channel names, RF frequencies, callsigns, locations or hardware identifiers. Keep raw captures private,
since button sequences can still reveal user actions.
