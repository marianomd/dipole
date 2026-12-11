# ACARS content interpretation

The receiver still demodulates and checks the original ACARS blocks, joining up to eight consecutive
blocks. Content interpretation is a separate, bounded, allocation-free stage. It does not change
the demodulator, receiver gain, scan timing or squelch.

## Supported content

| Family | Fields interpreted when present |
|---|---|
| ARINC 702 PRG, FPN, INI, INR, PER, WXR, FTX and RESREQ responses, including H1 `#M2B/.` transport wrappers | Flight, destination, runway, ETA, report/departure time, route, ground address and explicitly identified fields |
| ARINC 702 POS and common POS/RCL position strings | Position; documented long variants also supply altitude, waypoint and next-fix ETA |
| Airline reports with explicit POS, FL/ALT, SPD/GS, TAS, HDG, SAT/TEMP, UTC, ETA and origin/destination tags | The named fields, with known units; explicit FID flight and position columns |
| 5U WXRQ weather requests | Origin, destination, request type code and requested weather stations |
| Empty acknowledgements and other messages without text | Message type and an explicit indication that no application text was transmitted |
| QP, QQ, QR, QS | Origin, destination and off-block/takeoff/landing/on-block time |
| QF destination report | Three-letter origin/destination and takeoff time |
| Q2 arrival estimate | ETA and explicit destination |
| SA media advisory | Current link, established/lost status, time and available VHF/VDL2/HF/satellite links |
| SQ ground squitter | Airport, provider, station position and alternative frequency |
| METAR, SPECI and TAF text | Explicit airport/weather fields, report day/time, wind, visibility, first cloud group, temperature, dew point and QNH |
| ARINC 622 ADS-C downlink | Basic/emergency/event position and altitude; earth/air reference speed, track/heading, vertical speed; meteorological wind and temperature groups |

Unknown fields stay in **Original**. Fuel values without a confirmed unit/scale remain **Fuel code**.
ADS-C times are seconds past the UTC hour because the packet alone does not establish an absolute hour.
Other decoded clock times use the radio's existing time zone and explicitly say `local`.

This is partial, format-specific interpretation, not a claim to decode 80% of traffic. Coverage depends on
the aircraft, operator and messages received. A recognised family is not equivalent to decoded content.
Full CPDLC ASN.1, compressed MIAM/OHMA, proprietary ACMS/maintenance reports and unsupported ADS-C groups
remain original text. Weather forecasts retain their original validity periods and detailed changes in
Original; the interpreted view is a summary, not a replacement for the bulletin.

## Integrity and reading

CRC failures and incomplete/cut messages are displayed with their original integrity warnings and are
not interpreted as facts. ARINC 702 and ARINC 622 content checksums are checked independently of the
outer ACARS checksum. Unknown ADS-C groups stop further group interpretation instead of guessing a length.

Opening a message copies its metadata and up to 1760 characters into a separate RAM reading buffer.
New frames continue into the existing 16-entry/2400-byte receiving ring. Its rollover cannot replace
the open message. Stable volatile identifiers keep previous/next navigation attached to that message.
When the original entry has expired, navigation can explicitly return to the current live list.
No storage format or flash region changes. A restart still clears ACARS receptions.
The list and reader stay open while idle. A menu opened over ACARS returns to the receiver when its
configured menu timeout expires, without ending reception or discarding the open reading copy.
The hardware store borrows separately initialised static live data, avoiding a second complete copy
of its receive buffers on the startup stack.

## Protocol references

- [Airframes message documentation](https://github.com/airframesio/acars-message-documentation)
- [Airframes ARINC 702 reference](https://github.com/airframesio/acars-decoder/blob/main/runtimes/typescript/utils/arinc_702_helper.ts)
- [libacars ADS-C layouts](https://github.com/szpajder/libacars/blob/master/libacars/adsc.c)
- [libacars ARINC 622 and checksums](https://github.com/szpajder/libacars/blob/master/libacars/arinc.c)
- [libacars media advisory](https://github.com/szpajder/libacars/blob/master/libacars/media-adv.c)

Public tests use synthetic messages, including independently constructed bit fields, checksums,
invalid/truncated inputs and reading-buffer rollover. Owner captures remain private.
