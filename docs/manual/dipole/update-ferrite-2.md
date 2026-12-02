Use the complete signed **`.ffw`** from the [Dipole release](https://github.com/marianomd/dipole/releases/latest), with matching Dipole Console. A bare MCU `.btf` does not include the text, logo, terminal and airline-table resources.

1. Read the target release's compatibility notes. Save a fresh **full SPI backup** and a **Dipole custom codeplug/settings export**; retain the complete firmware package you are currently running.
2. Open **Firmware → Update** and select the Dipole `.ffw`. The package must verify with Dipole's public key. Do not disable verification for a published signed release.
3. Keep power and cable connected through MCU flashing, SPI resource writes/readback and the final restart.
4. Check the build in About, calibration/self-tests and your channels, Watch, shortcuts and squelch settings.

**1.0.1 uses SPI layout 3**, as the preceding Dipole betas. It does not allocate a new partition or move calibration. Existing recognized settings/extensions are retained; firmware or Console that cannot represent a custom extension may omit it when exporting or rewriting settings. Keep backups before a downgrade.
