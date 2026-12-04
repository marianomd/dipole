### Listening in Dipole

**SIDE1 Listen** holds the marker frequency; **SIDE2** listens at the strongest point. Choose
**MENU 0 3 1 7 → Listen audio**:

- **Open** (default): manual Listen bypasses squelch, so weak signals and noise can be heard. The box says **Monitor**.
- **Squelch**: manual and automatic Listen use the configured receiver method and level, retaining Ferrite's squelched listening behaviour. The box says **Signal** or **Quiet**.

The choice is saved, available in Dipole Console and assignable to a numeric long press. It applies to the
dedicated band scope; HF scope and the Single + scope strip keep their existing receiver behaviour.
Press the same side key or **BACK** to resume the muted sweep. **\*** cycles FM, NFM and AM.

Hold **1–9** to position the dotted red trigger line; hold **0** to clear it. The line is a scope signal
threshold relative to the sweep's floor, independent of the slot's squelch. With **Trigger → Monitor**,
three sweeps above it select the strongest frequency. With **Listen audio → Open**, the line then decides audio opening and closing
from fresh readings at that frequency, with a 2 dB closing margin and a 100 ms closing hold. Once it
closes, the sweep resumes. Moving the line while held updates the threshold; clearing it resumes sweeping.
With **Listen audio → Squelch**, the line selects the frequency and the configured squelch decides the audio.
The held point's signal meter updates live. The Single + scope strip continues to use the selected
squelch method for ordinary channel reception.

![Manual scope listening at a quiet marker](../../images/scope-monitor.png)
![Saved Listen audio choice](../../images/scope-listen-audio.png)

### Scope display

With Waterfall On, the spectrum
graph is shorter and the waterfall has 26 rows. New settings default it On; saved Off stays Off. This also
applies to the SI4732 HF scope's display, retaining its separate point spacing and settling controls.
On Single + scope, an active channel or frequency scan pauses the strip and shows **Scope off: scanning**;
it resumes when the receive path is available. Zone Watch keeps its own receiver ownership.
