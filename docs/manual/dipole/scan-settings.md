Dedicated Scan remains a separate tool, started/stopped with **SIDE 2**. It is useful for frequency ranges as well as zones; Zone Watch does not replace it.



| Setting | Menu |
| --- | --- |
| Resume behaviour | MENU 0 1 2 |
| Priority check | MENU 0 1 3 |
| Frequency-range presets, steps and exclusions | MENU 0 1 4 |
| Skipped frequencies | MENU 0 1 5 |
| Pause, direction, repeater inputs and Return to | MENU 0 1 6 1–4 |
| AM dwell | **MENU 0 1 6 5** |
| Channel SQL override policy | **MENU 0 1 6 6** |
| Skip toggle shortcut target | **MENU 0 1 6 7** |
| AM scan Normal/Fast | **MENU 0 1 6 8** |
| Zone after RX: Return / Stay | **MENU 0 1 6 9** |

**Zone after RX** applies to both Zone Watch modes. **Return** keeps the original channel; **Stay** keeps the exact heard memory after reception and its reply window. The preference is saved and can be assigned to a numeric long press. Zone Watch continues with either choice. **Return to, MENU 0 1 6 4**, remains the independent dedicated-Scan stop setting.

**AM dwell** is saved, ranges from **10–200 ms**, and defaults to **50 ms**. It applies to dedicated Scan and Zone Watch. Shorter listening windows can miss weak or brief transmissions; a higher f/s number is not necessarily better reception.

**AM scan** is saved and defaults to **Normal**, which uses the full dwell. **Fast** can discard a clearly quiet AM/NAM frequency after a first reading at 30 ms and a second distinct reading at least 10 ms later. Chip and Calibrated keep a 12 dB margin below their RSSI threshold; Adaptive uses 6 dB below its applied threshold so its learned quiet floor can take the fast path. Low SQL margins, zero/unknown RSSI, SQL0, unsettled readings and carriers keep the full check. Candidates still need the ordinary squelch/tone confirmation; receiver wake, mode changes and watch returns also keep full acquisition time. No extra listening priority is added. Compare weak/short calls at the same dwell before relying on Fast; its reception performance has not yet been measured on hardware. FM/NFM timing is unchanged. Assign MENU 0 1 6 8 to a Home LP to toggle Normal/Fast directly.

Fast does not force a fixed rate. At 50 ms dwell, quiet steps can shorten to 40 ms: at most **25 f/s** before
overhead, compared with **20 f/s** at full dwell. A low squelch margin or a possible signal can leave the rate
unchanged. A dwell of 40 ms or less offers no shorter quiet step with these two checks.

Home and Scan show actual frequency checks per second (**f/s**). They count frequency checks, whether scanning memories or a VFO range. Hardware retunes, confirmations and active data work affect the result.

A Resume Stop hit retains its full RX profile (mode/bandwidth, tones, squelch and tail settings) until you tune away. The software AM detector is qualified separately after retuning.

![AM listening time](../../images/am-scan-speed.png)
![Frequency checks per second](../../images/scan-speed.png)
![AM scan Normal or Fast](../../images/am-scan-fast.png)

### CB and mixed zones

Dedicated Scan can scan 18–64 MHz channels when the selected channel already puts the relay in that range.
It never changes the relay while scanning. A zone mixing those channels with VHF/UHF scans only the side
selected by the relay and shows **CB channels only** or **CB channels skipped**. Below 18 MHz remains HF
mode's range. With no saved zones, the implicit **No zone** contains the available channels.

### Waiting after a reception

With Resume set to a time, the countdown starts when the admitted signal ends. A new reception during
that wait restarts the countdown after it ends. It does not cut a continuing conversation after that many
seconds. Carrier-drop mode waits two seconds; Stop stays on the hit. These rules apply to dedicated Scan
and Zone Watch while retaining their separate controls and squelch qualification.

For FM memories with a receive CTCSS tone or DCS code, a carrier alone is not a hit. A qualified
carrier can wait up to 250 ms for CTCSS or 400 ms for DCS; a matching tone accepts the hit and a
carrier drop resumes scanning. Quiet channels retain the selected fast/early-discard timing. This
applies to dedicated channel Scan and the channel checks used by Zone Watch.
