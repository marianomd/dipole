### Console cable session

The radio's physical PTT is disabled while Dipole Console has an active link session over
the programming cable. Disconnect Console and allow about ten seconds after its last message to restore
physical PTT. A plugged-in cable without a session does not block it. Bluetooth, remote PTT and Dry TX keep
their documented behavior. This interlock does not add a new transmit mode.

### FM voice filters

**MENU 0 8 8 6–9** controls TX high-pass, TX pre-emphasis, RX high-pass and RX de-emphasis. All default On.
The high-pass removes low audio frequencies around/below 300 Hz. The chip retains the relevant high-pass
when a subtone needs it. These controls apply to ordinary Beken FM voice; HF's AC filter is separate.
RX changes apply live; TX changes take effect on the next transmission.

### Talk permit

**MENU 0 7 5 7** opens a short, configurable sequence of local tones before the microphone opens on a
physical PTT press. It is Off by default. Edit each step's pitch and duration, with at most 500 ms total;
zero pitch is silence and zero duration ends the sequence. Preview plays locally. Releasing PTT during
the sequence cancels it. It does not add tones to your transmitted audio or to automatic data transmissions.
