### Listening in Dipole

**SIDE1 Listen** holds the marker frequency; **SIDE2** listens at the strongest point. Choose
**MENU 0 3 1 7 → Listen audio**:

- **Open** (default): manual Listen bypasses squelch, so weak signals and noise can be heard. The box says **Monitor**.
- **Squelch**: manual and automatic Listen use the configured receiver method and level, retaining Ferrite's squelched listening behaviour. The box says **Signal** or **Quiet**.

The choice is saved, available in Dipole Console and assignable to a numeric long press. It applies to the
dedicated band scope; HF scope and the Single + scope strip keep their existing receiver behaviour.
Press the same side key or **BACK** to resume the muted sweep. **\*** cycles FM, NFM, AM and NAM; the initial mode comes from the active slot.

Hold **1–9** to position the dotted red trigger line; hold **0** to clear it. The line is a scope signal
threshold relative to the sweep's floor, independent of the slot's squelch. With **Trigger → Monitor**,
three sweeps above it select the strongest frequency. With **Listen audio → Open**, the line then decides audio opening and closing
from fresh readings at that frequency, with a 2 dB closing margin and a 100 ms closing hold. Once it
closes, the sweep resumes. Moving the line while held updates the threshold; clearing it resumes sweeping.
With **Listen audio → Squelch**, the line selects the frequency and the configured squelch decides the audio.
The held point's signal meter updates live. The Single + scope strip continues to use the selected
squelch method for ordinary channel reception.

![Saved Listen audio choice](../../images/scope-listen-audio.png)

### Scope display

![Spectrum and waterfall photographed on an RT-950 Pro](../../images/scope-radio-lcd.jpg)

The photograph shows the radio's actual LCD, extracted from a real radio recording.

With Waterfall On, the spectrum
graph is shorter and the waterfall has 26 rows. New settings default it On; saved Off stays Off. This also
applies to the SI4732 HF scope's display, retaining its separate point spacing and settling controls.
The newest sweep appears at the top and older sweeps move down. Scrolling uses the display controller's
memory; the radio sends only the new row. The dark moving cursor has been removed.

The SDR-style gradient shows signal strength above each sweep's noise floor: navy, purple, blue, cyan,
green, yellow, orange, red and white, with intermediate shades. It uses the same relative scale as the
spectrum bars. White is 40 dB or more above the floor; this is a relative survey, not a calibrated SDR.

Turning the knob keeps measurements for frequencies still in view and shifts them along the axis,
without blanking the whole graph. Increasing the centre frequency moves existing signals left. Newly
exposed frequencies are measured first, then every point is refreshed. Newly exposed columns keep
the theme's background until their measurement arrives. Changing the span, receiver or demodulation
starts a fresh survey. Retuning preserves chronological waterfall history: earlier rows
stay where they were drawn, and new rows show the sideways movement of a signal as the centre changes.
A different receiver, point spacing or span starts new waterfall history.
Dipole Console builds the same downward history from received sweeps, including over Bluetooth;
only the rows received while connected are available.
On Single + scope, an active channel or frequency scan pauses the strip and shows **Scope off: scanning**;
it resumes when the receive path is available. Zone Watch keeps its own receiver ownership.

### Scale and quick controls

The marker shows both dBm and an S reading. The header gives the current bottom/top dBm scale.
**Up/Down** shift the display scale by 5 dB, **2/5** zoom in/out and **9** restores automatic scaling.
These change the display, not receiver gain. Earlier waterfall rows retain the scale at which they were recorded.
**1** cycles the number of bars, **3** cycles point spacing, and **0** opens frequency entry.
Changing bar count or spacing starts a new survey. The Beken scope starts its spacing choices at 5 kHz.

The same scale controls, dBm readout and quick keys work in HF scope. HF keeps its SI4732 spacing
choices, including 1 kHz, and checks that the selected span fits the receiver. Its listening modulation
remains the HF radio's AM/USB/LSB/CW mode.
