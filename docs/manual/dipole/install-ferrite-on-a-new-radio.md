Use **Dipole Console** from the [matching firmware release](https://github.com/marianomd/dipole/releases/latest). The release includes its Console HTML ZIP; extract it and open `dipole-console.html` in desktop Chrome or Edge, or use the matching desktop application.

1. Charge the radio, connect its programming cable and turn it on.
2. In Console, connect and make a **full radio/SPI backup** before installation. Save the backup on your computer and keep another copy.
3. Keep your original stock `.BTF` too. A full SPI backup **does not contain the MCU firmware**.
4. Follow **Firmware → Install** for a new installation. Installing from stock initializes the firmware's channels/settings; keep the original backup for recovery.
5. Allow Console to finish all resource writes and verification. Do not disconnect until it reports completion. Then confirm the installed build, calibration and self-tests in About.

On stock firmware Console can preserve the owner's installed SSB support. Neither the manual nor release redistributes third-party SSB-patch bytes. A firmware update on an existing Dipole installation is a different path from a first install.
