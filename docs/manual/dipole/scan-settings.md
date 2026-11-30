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

**AM dwell** is saved, ranges from **10–200 ms**, and defaults to **50 ms**. It applies to dedicated Scan and Zone Watch. Shorter listening windows can miss weak or brief transmissions; a higher f/s number is not necessarily better reception. Quiet candidates can be rejected early.

Home and Scan show actual frequency checks per second (**f/s**). They count frequency checks, whether scanning memories or a VFO range. Hardware retunes, confirmations and active data work affect the result.

A Resume Stop hit retains its full RX profile (mode/bandwidth, tones, squelch and tail settings) until you tune away. The software AM detector is qualified separately after retuning.

![AM listening time](../../images/am-scan-speed.png)
![Frequency checks per second](../../images/scan-speed.png)
