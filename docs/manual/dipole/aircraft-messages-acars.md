### Current message support

Messages can join up to eight consecutive blocks (up to 1760 characters). Open a message to read the assembled text; scroll with the knob or arrow keys. The included airline table supplies known airline names. A programmed ACARS list can also be scanned from this screen; receiving ACARS temporarily owns its receiver path.

### Reading and interpretation

Opening a message holds a reading copy. New receptions continue in the background and cannot replace
what you are reading, even if the live history fills. Left/right selects the newer/older message;
the knob and up/down scroll. BACK returns to the current list. Messages are kept in RAM and disappear
after power-off.

Supported messages open with decoded fields: flight progress and arrival estimates, position, departure/
arrival events, weather summaries, data-link status and ADS-C position/speed/weather reports.
Press **OK** to switch between **Decode** and **Original**. Unsupported, incomplete or damaged messages
open as original text, with their integrity warning. The original is always available; a decoded
summary may leave operator-specific fields uninterpreted. Fuel codes with unknown units stay as codes.
Times follow the radio's time zone; ADS-C seconds past the hour remain relative.
Weather requests identify the route and requested stations. Empty acknowledgements explicitly say that
no application text was sent. Intact H1 reports with transport wrappers also support position and
request-response fields; unknown operator-specific codes remain in Original.

The list and reader do not close after inactivity. When a menu opened over ACARS times out, it returns
to the same receiving screen instead of Home.

### Ground-station squitters

Ground-station squitter messages show their service provider, airport, station location and advertised
alternative frequency when those fields are present. Their text is not mistaken for an airline identifier.
