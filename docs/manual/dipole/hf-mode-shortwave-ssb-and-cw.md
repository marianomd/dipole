### Dipole HF controls



- Hold **MENU** in HF, then select **5 — Arrow repeat** to set held ▲/▼ tuning from **30–1000 ms** (10 ms steps). Default **150 ms**, saved across restarts. This does not set the dial's speed.
- Hold **3 / 1** to SEEK up/down in supported AM bands. The display follows the search and reports its result; **BACK cancels**. After reaching a band edge, the next search starts from the opposite edge. MW 9/10 kHz spacing is respected.
- USB, LSB and CW use a faster SSB-support upload, retaining a safe retry. A completed startup/loading frame is shown before the upload; unchanged progress and shortcut popup text are not repainted repeatedly.
- AM/USB/LSB/CW badges have symmetric rounded corners and text aligned with the adjacent filter/AGC tags.
- **BFO:** hold **SIDE1 and turn the knob** in USB/LSB/CW. It changes the received pitch in **25 Hz** steps, up to **±3000 Hz**, without moving the displayed frequency. Hold **2** to reset to zero. The offset is remembered per band; **hold MENU → 6** offers the same adjustment and **#** resets it. Ordinary knob tuning still changes RF frequency, while SIDE2 + knob retains 1 MHz tuning. Use BFO for intelligible SSB voice or a comfortable CW tone.
- **AC filter:** hold **8** in SI4732 AM, or use **hold MENU → 7**, to toggle a saved **100 Hz audio high-pass**. Its state appears on the HF screen when enabled. It reduces very low-frequency audio; it is not a general interference canceller or a 50/60 Hz notch. The setting is inactive in SSB/CW and on the Beken receiver. See [Skyworks AN332, AM_CHANNEL_FILTER](https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/application-notes/AN332.pdf).

USB, LSB and CW offer **10, 50, 100 and 500 Hz**, then **1, 5, 10 and 100 kHz** tuning steps.
Use **◀/▶** from Radio HF or **hold MENU → 1 — Step**. The 5 kHz step is a coarse tuning option;
5 kHz is also the starting step when entering USB, LSB or CW. Finer steps remain selectable. Per-band memories retain the chosen step.

Home's customizable LP assignments do not replace HF's own keys. The reference grid shows **hold 7 — Recent**
for the last ten used frequencies. **Hold 5** opens the HF station catalogue;
the same list is **hold MENU → 9 — Stations**. **V/M cycles Radio → Stations → Memories → Radio** without
interrupting reception. The separate HF scope stays at option 8.

The catalogue lists station names, frequency, language, country code and **local programme times**, using
the radio's existing **Time zone** (MENU 0 6 5). There is no separate UTC/local switch. Full-day windows show
**24 h** in the list and details; **Now** still follows the programme's calendar. **+1d** means the end
falls on the next local day. **Turn the knob or press ▲/▼ to immediately tune the next or previous station**
in the current Now/All list. Holding ▲/▼ uses the saved **HF Arrow repeat** interval, just like the Radio view.
Taps and knob turns tune immediately. **SIDE2 cycles AM → USB → LSB → CW**, using the same receiver
settings and SSB support as Radio. The station list and its count include only the receiver's current
modulation, combined with the **Now/All** filter. The frequency stays tuned when changing mode; choosing
another listed station then tunes that entry. Empty results explain whether the list is still being filtered,
no station is scheduled now, or the catalogue has no entries in that mode. **◀/▶ page without retuning**. After paging away from the playing entry,
▼ tunes the first visible station and ▲ tunes the last. There is no separate browse selection:
the highlight and **RX** identify the station being heard, and disappear from the list when it is off the visible page.
**V/M advances to the next view**; the resident lists share the playing frequency, name and RF signal history.
Overlapping rows scroll in the LCD's own memory, with only new rows and highlights repainted.
A listed USB/LSB service uses that mode when SSB support is installed. The tuned entry's name stays visible
in both views even when other stations share its frequency; choosing another entry on the same frequency
and mode updates its name without retuning RF. Paging does not change the playing name; manual retuning
or SEEK restores automatic schedule identification. **BACK** returns to the radio view without tuning.
Returning with **V/M** restores the scroll position and filter for the current session. **OK or hold MENU**
opens the same HF options; **BACK** returns to the resident list. The list initially shows **Now**; **\*** switches
between programmes scheduled now and all entries. An explicit filter choice is kept for the current session.
**Now** means the programme's calendar matches the current time; it does not confirm an RF
reception. Upcoming programmes show a countdown such as **in 6 h 6 min**, respecting weekdays and validity
dates. The source remains UTC internally. Set a correct radio date/time; without it the full list remains
available and countdowns show **--**. Unknown/irregular rules do not invent a next transmission time.
With **Now** selected and no valid clock, the list displays **Date/time not set**, explaining that Now needs
the radio clock and showing **Hold MENU, then 0 6 6**. GPS or Dipole Console can also set the time. The notice
disappears as soon as time is available. An expired catalogue, a filter still being built and a completed
filter with no scheduled entries each have their own explanation.
Each row's second line shows **frequency, country code and modulation** (AM, USB or LSB), followed by Now or
a compact countdown such as **in 6h6m**. The playing programme's details keep the expanded countdown.
The mode is the same one used when tuning that entry. The season is shown; an expired season is labelled
rather than treated as current.

The playing programme's details show distance to its **transmitting site**, at the right of the language
line. It uses the available GPS, phone or configured fixed position and the existing **Units** preference
(MENU 0 6 4): metric, imperial or nautical. Distance follows the shortest surface path around the globe.
**--** means the observer position or one unambiguous transmitting-site coordinate is unavailable. The
station's home country is not substituted for an unknown relay location. The distance follows the playing
programme, including while viewing another page.

Data comes from [EiBi by Eike Bierwirth](https://www.eibispace.de/). The bundled B26 catalogue contains
7,053 programme entries for 415 station names, including 320 distinct transmitting locations covering
4,947 programme entries. Inactive and off-season entries are excluded. The **.ffw firmware package includes
the catalogue**: Dipole Console installs it automatically during a complete firmware update. The radio
stores it separately in SPI flash and uses it offline. A bare **.btf** image does not include these resources.
Frequencies and schedules change: in Dipole Console's
**Radio Settings → HF station catalogue**, import a new **sked-*.csv** from EiBi, check its season and
choose **Update HF catalogue** over the programming cable. Only the catalogue is replaced, then the radio
restarts. It does not reflash firmware or replace channel memories, settings or calibration. The radio keeps
the database for offline use. A full update is needed first if the catalogue is missing or damaged.
CSV imports resolve transmitter codes using Console's bundled EiBi site reference. Unknown or ambiguous
sites remain unlocated; if a future season leaves less room, optional coordinates yield space to programme
entries. Existing catalogues without location data remain readable.
Use the matching Dipole Console to install firmware packages containing the catalogue; older Console
versions do not recognise the new resource. Recalling an existing saved HF channel retains its normal
SI4732 routing; the low-frequency Beken entry described below applies to Home VFO tuning.

The small **RF** graph to the right of the frequency shows received signal strength over the last **11.2 seconds**,
with a sample every **200 ms** and the newest on the right. It follows the station being heard, independently of
the browse cursor, and starts fresh after a frequency or mode change. It uses normal receiver telemetry; it
does not scan surrounding frequencies. The history and browse position are held in RAM, not saved across power-off.
Radio HF shows the same RF history beside its frequency, including the current S reading. Its 56 columns
cover approximately 11 seconds at one sample every 200 ms. It shares the receiver's samples with Stations
and Memories, resets when frequency or mode changes, and does not retune or scan. Use it to compare antenna
adjustments while staying on one signal. Frequency digits remain underlined at the selected tuning step.

Overlapping or consecutive schedules for the same station, frequency, language, modulation, calendar and
transmitting site appear as one continuous programme window. Separate frequencies, languages, dates and
disjoint transmission windows remain distinct. This applies to the bundled catalogue and Console CSV imports.

The catalogue includes every EiBi service category in its 1.6 to below 30 MHz range: broadcast, numbers,
military markers, Morse, time signals, radiofax, HFDL, RTTY/SITOR and entries without a language.
UVB-76 appears as **UVB-76 / The Buzzer**, at **4.625 MHz USB**. Digital and radiofax listings identify signals
to receive; they do not add decoders. Schedules are observations, and do not guarantee an actual transmission.
Now and All retain their usual meaning. The bundled season and its source date appear in the catalogue's source notice.

Matching Dipole Console also draws this same RF history in Live View over cable or Bluetooth.

### Saved HF memories

Open HF with **MENU 0 3 3**, then press **V/M twice** to select **Memories**. It lists saved HF channels
from the ordinary channel store, including LW/MW, shortwave and supported low-band memories below 64 MHz.
**\* — Zone** opens a picker containing **All zones**, zones with visible HF channels and **No zone** when
needed. Choose with the knob or ▲/▼ and confirm with OK; BACK cancels without tuning. Non-HF channels in
a mixed zone are omitted. Hidden channels follow the existing **Show hidden** setting. A channel marked
Skip can still be selected and heard manually; the red skip label identifies it.

The knob selects and immediately tunes a memory, wrapping at the ends. ▲/▼ browse without retuning;
◀/▶ browse one page at a time, including in the zone picker.
OK tunes the highlighted memory. The name above the frequency and the row's **RX** marker identify the
memory being heard independently of the browse cursor. Changing tabs or opening the zone picker does not
retune. The selected zone, each tab's position and the Now/All filter are remembered for the current session.
V/M advances around Radio, Stations and Memories; BACK returns directly to Radio. The full receiver's knob
still tunes frequency. Starting the cycle again retains the station filter, memory zone and browse positions.

**Hold ABC in any HF view** to open the **standard channel editor** on the
**tuned memory**. Browsing another row with the arrows does not change what the editor or its nested menus
edit. First tune that row with OK or the knob if it is the memory you want to change. With no saved memory
tuned, the shortcut asks you to tune one first.

The usual editor starts on **Zone**: turn the knob to move the tuned memory to another existing zone, or None. Changes
are saved immediately; **BACK** or a short ABC returns to the list. If the memory moves out of the list's
selected zone, it disappears from that filtered list. Select its new zone or All zones to find it again.
▲/▼ select Name and Frequency, then the grid; ◀/▶ move across the grid. **OK** on Name or Frequency opens
typed entry. The full twelve-cell grid is the same as on Home; fields not used in HF are greyed out.
Mode opens the normal larger value editor with the available HF modes. Scan (including Skip), RX only,
Number and Home retain the ordinary channel editor's controls. **#** restores a default where applicable;
**\*** undoes the current edit. Renumbering uses a free channel number.
Below the grid, **Delete channel → OK** opens a confirmation identifying the tuned memory.
**BACK** cancels; **OK** deletes only that memory and returns to the previous HF view, keeping its frequency tuned.
Zone and name changes keep the current audio; frequency or mode changes apply to the tuned memory immediately.
The Home slots retain their selections. **MENU 0 2 1 → zone/channel → Edit** first tunes an HF memory and
opens this same editor.
If the editor or a nested menu times out while idle, it returns to the HF radio or list view and keeps
receiving the tuned memory. Editors follow **MENU 0 7 9 — Menu timeout**, with a fresh interval on opening:
30 seconds by default; **Off** keeps the editor open. **Hold BACK** explicitly leaves HF for Home.

**Hold 9** in either tab or the full HF view saves the **playing** frequency and modulation, with its known
name filled in. Choose a free channel number, zone and name, then save; the previous screen is restored.
Use your own HF zone or mix memories with other channels. The tabs do not create a separate memory format
or reserve a new flash partition. Bandwidth, AGC and BFO remain HF receiver/band settings, not per-channel
snapshots. USB/LSB/CW requires the installed SSB support; without it, those memories are received in AM.

Home's three slots skip SI4732 memories below 18 MHz when stepping channels or choosing zones. To recall
one from Home, select channel mode with V/M, type its displayed channel number and press OK, or open
**MENU 0 2 1 → zone/channel → Listen in HF**. Both open the dedicated HF receiver and pause ordinary Watch.
Use the resident Memories tab to move between HF channels without repeatedly returning to Home.

The HF receiver shows the scheduled station's name in its own line above the frequency. It follows tuning
and programme changes without hiding recent frequencies or BFO. Only an exact frequency with a current
schedule produces a name; it is a database match, not automatic station identification from the audio.

![Scheduled station name in HF](../../images/hf-station-name.png)

Home VFO direct entry also accepts **1.8–18 MHz on the Beken**, so **6 \* 000** tunes 6.000 MHz without
opening HF mode. This path is below the Beken's specified range; the separate SI4732 HF screen remains
available for normal shortwave reception. This does not change transmission permissions. The channel
browser adds **Low band**, covering saved 1.8–30 MHz channels; range presets accept a 1.8 MHz lower edge.

SIDE1 changes bands **when released**: a short press selects the next band, a long press the previous band.
Turning the knob while holding it cancels that band action, even after a long hold.
The **AC** tag beside bandwidth and AGC means the 100 Hz audio high-pass is active; recent frequencies remain
visible below the meter. Between bands, the band tag is omitted.
In USB/LSB/CW, an applied BFO correction replaces the recent line with its value. At zero, recent frequencies
are shown again; the SIDE1 + knob hint stays in the reference grid.

### HF scope

Open **hold MENU → 8 — HF scope** from HF, or **MENU 0 3 9 4** from Home. The latter can also be assigned to a
Home long press. The SI4732 measures one frequency at a time: this is a sequential survey, not an SDR waterfall
or simultaneous reception. Audio is muted while sweeping. The graph shows progress and the last sweep duration;
old bars remain visible while the next sweep refreshes them.

- **◀▶:** select a bar. **SIDE1:** listen at the selected bar, or resume the sweep.
- **SIDE2:** listen at the strongest bar. **BACK** while listening resumes the sweep; **BACK** while sweeping
  returns to the original HF receiver and frequency. **Hold BACK** goes Home.
- **Knob:** move the centre by one point per step. Numeric entry sets a new centre within the supported SI4732 range.
- **OK:** leave the scope and tune HF to the selected point. **#** recentres the sweep on its strongest point.
- **Hold MENU:** acquisition settings at **MENU 0 3 9**. Bars: **30 / 60 / 120**; spacing: **1–500 kHz**;
  extra settle: **10–500 ms**, added after the chip reports tune complete. Defaults are **30 points, 5 kHz, 20 ms**.

The complete span must fit the selected SI4732 receiver range: **150 kHz to below 18 MHz in AM**, or below
**30 MHz in USB/LSB/CW** with SSB support loaded. The Beken AM/FM path, Low Power Mode and an active SEEK cannot
start an HF scope. Invalid spans are refused. Larger spans, more points and longer settling take longer to
refresh. Retuning retains the loaded patch; returning restores the original frequency and BFO. It cannot
listen to ordinary slots or Zone Watch concurrently.

![HF options with scope entry](../../images/hf-scope-options.png)

![HF repeat interval](../../images/hf-tuning-speed.png)
![HF SEEK](../../images/hf-seek.png)
![Manual BFO](../../images/hf-bfo-manual.png)
![HF receive options](../../images/hf-bfo-options.png)
![AM AC filter](../../images/hf-ac-filter.png)

### Band changes and relay feedback

When changing bands from USB, LSB or CW, HF stays on the SI4732 in SSB/CW: CW remains CW; voice chooses LSB
below 10 MHz and USB above it. Remembered SSB steps and filters are retained, and an unused SSB band starts
with a 100 Hz step and a 3 kHz filter (0.5 kHz for CW). SIDE1 still changes bands on release, preserving its
BFO knob chord. If the relay guard refuses a rapid switch, the screen reports it rather than repeatedly
retrying on its own.

### SSB steps and low-band repeater memories

USB, LSB and CW offer 10, 50, 100, 500 and 1000 Hz steps. Previously saved step choices are retained.
FM/NFM memories from 18 to below 64 MHz can store a repeater offset or split, with both sides in that
range. Below 18 MHz memories remain simplex. A recalled low-band FM memory uses its TX frequency,
tone, power and RX-only flag; the usual region, calibration and relay checks still apply.


### Open RTTY/FSK text

From **Stations, press #**, or open **MENU 0 4 6 — Decoders → RTTY/FSK**.
The terminal uses the current HF frequency and USB/LSB reception. If neither sideband is selected,
opening it selects USB when SSB support is available. Entry selects the 3 kHz SSB filter so a narrow CW filter cannot remove the FSK tones. **SIDE2** switches USB/LSB. Install SSB support
first if it is missing. A USB/LSB/CW notice above 18 MHz describes experimental SI4732 reception,
not an experimental station or a requirement to send a report.

The terminal starts in **Auto**. It looks for two audio tones and compares the supported baud rates,
polarity and alphabets. No exact tone-frequency setting is needed when both tones fit inside the SSB filter.
Allow several seconds of active data. **Searching for RTTY** means it has not identified a supported format;
**Two tones - testing formats** means it has a candidate tone pair; **Possible RTTY** is tentative.
**RTTY framing locked** means repeated start/data/stop frames fit one combination. Only subsequent
characters are printed; tentative text is discarded. A lock is released when framing fails or no framed
characters arrive for three seconds. A lock does not establish the sender's identity or prove the text is correct.

**Hold MENU** selects **6 Setup**. The knob chooses **Auto**, **RTTY 45 / 170**, **RTTY 50 / 450**,
**ASCII 110 / 850**, or **Manual**. The presets fix baud/shift/alphabet, using a 2125 Hz high tone and normal
polarity; tune the signal to the displayed tones. They describe formats, not identified stations.
Choosing Manual starts from the detected combination when one is available, or from the current preset.

The five fine adjustments keep their numbers: **1 Baud, 2 Shift, 3 High tone, 4 Polarity, 5 Alphabet**.
They are greyed until **6 Setup → Manual** is selected. Use up/down to choose a setting and the knob or
left/right to change it; BACK or OK keeps it and returns. The manual fallback is
**45.45 baud, 170 Hz shift, 2125 Hz high tone, High = mark, ITA2/Baudot**.
Speeds are 45.45, 50, 75, 100, 110 and 300 baud; shifts are 170, 200, 425, 450 and 850 Hz.
Use a wide enough shift for a fast signal. **High tone** is adjustable in 25 Hz steps, with the lower
tone shown on the receiver page. **Polarity** swaps mark/space without retuning. ITA2 handles letters,
figures, CR and LF; **ASCII 7N1 / 8N1** provide asynchronous clear-text alternatives. Unsupported
parity, synchronous or error-corrected formats need another decoder. No decryption is performed.

**Knob** tunes RF in **100 Hz** steps; **SIDE1 + knob** uses **10 Hz**. In Auto, bring both tones into
the receiver's audio passband. In Manual or a preset, align them with the displayed tone pair.
Auto searches only the asynchronous formats listed above: a different digital protocol may sound like FSK
but needs another decoder. Noise, fading, ambiguity and incorrect manual settings can still produce no text
or incorrect characters; neither a frequency-list entry nor a framing lock confirms the transmitting station.

**OK** pauses/resumes decoding. **Up/down** pause and scroll one text line; **left/right** page.
Resume returns to the latest text. **\*** asks before clearing the received text; BACK cancels.
**BACK** returns to the previous receiver/list. PTT is receive-only here. The terminal keeps up to
**32 lines of 32 ASCII characters in RAM**; old lines roll off. Text and options reset when the terminal
is closed/reopened or the radio restarts. Nothing is written to channel storage or calibration.
