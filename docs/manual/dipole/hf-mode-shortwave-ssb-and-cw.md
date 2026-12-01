### Dipole HF controls

Manual BFO and AC filter require a build newer than the released 1.0.0; its other HF controls remain as described.

- Hold **MENU** in HF, then select **5 — Arrow repeat** to set held ▲/▼ tuning from **30–1000 ms** (10 ms steps). Default **150 ms**, saved across restarts. This does not set the dial's speed.
- Hold **3 / 1** to SEEK up/down in supported AM bands. The display follows the search and reports its result; **BACK cancels**. After reaching a band edge, the next search starts from the opposite edge. MW 9/10 kHz spacing is respected.
- USB, LSB and CW use a faster SSB-support upload, retaining a safe retry. A completed startup/loading frame is shown before the upload; unchanged progress and shortcut popup text are not repainted repeatedly.
- AM/USB/LSB/CW badges have symmetric rounded corners and text aligned with the adjacent filter/AGC tags.
- **BFO:** hold **SIDE1 and turn the knob** in USB/LSB/CW. It changes the received pitch in **25 Hz** steps, up to **±3000 Hz**, without moving the displayed frequency. Hold **2** to reset to zero. The offset is remembered per band; **hold MENU → 6** offers the same adjustment and **#** resets it. Ordinary knob tuning still changes RF frequency, while SIDE2 + knob retains 1 MHz tuning. Use BFO for intelligible SSB voice or a comfortable CW tone.
- **AC filter:** hold **8** in SI4732 AM, or use **hold MENU → 7**, to toggle a saved **100 Hz audio high-pass**. Its state appears on the HF screen when enabled. It reduces very low-frequency audio; it is not a general interference canceller or a 50/60 Hz notch. The setting is inactive in SSB/CW and on the Beken receiver. See [Skyworks AN332, AM_CHANNEL_FILTER](https://www.skyworksinc.com/-/media/Skyworks/SL/documents/public/application-notes/AN332.pdf).

Home's customizable LP assignments do not replace HF's own keys. LP5 remains free in HF.

![HF repeat interval](../../images/hf-tuning-speed.png)
![HF SEEK](../../images/hf-seek.png)
![Manual BFO](../../images/hf-bfo-manual.png)
![HF receive options](../../images/hf-bfo-options.png)
![AM AC filter](../../images/hf-ac-filter.png)
