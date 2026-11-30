### Return to Ferrite

Keep these **before installing Dipole**: a verified full backup from that same radio while running Ferrite, and the complete matching Ferrite `.ffw`. The SPI backup alone cannot reinstall the MCU image.

1. Export any new Dipole memories you want to retain separately. Keep the Dipole backup too.
2. Use the compatible installer/recovery workflow and install the complete desired **Ferrite firmware package**, not only its bare MCU image.
3. Restore the matching **pre-Dipole Ferrite backup** using the supported full-backup restore procedure. Do not restore another radio's calibration or a newer Dipole settings snapshot over an older layout.
4. Restart and verify channels, settings, calibration and self-tests. Dipole-only shortcuts, Watch modes and squelch options are unavailable in Ferrite.

### Return to stock

Use your original stock `.BTF` **and the verified full pre-install stock backup from the same radio**. In compatible Console, follow **Firmware → Back to stock**. Keep the cable connected through restore and verification. A firmware file alone does not restore the stock channel/configuration storage.
