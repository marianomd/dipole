Use matching Dipole Console and keep two kinds of backup:

| Backup | Includes | Use |
| --- | --- | --- |
| Full radio/SPI backup | The same radio's complete SPI contents, including channels, settings, calibration and installed resources | Recovery and return to an earlier firmware's storage state |
| Dipole custom codeplug/settings export | Editable channels/settings plus supported Dipole shortcuts, Watch, tuning, SQL policy and optional ACARS list | Transfer/edit supported configuration with Dipole Console |

Neither a codeplug nor a full SPI backup contains the MCU firmware image. Keep the complete `.ffw` for the version you may return to, and the stock `.BTF` for stock recovery.

Read custom settings before exporting a complete Dipole configuration. Plain Ferrite Console/codeplugs cannot represent every Dipole setting. Older custom formats remain readable, but cannot include fields they never supported; absent fields are not a request to reset newer preferences.

The 1.0.1 update retains layout 3 and the existing settings extensions. Unknown future extensions are guarded against overwrite by supporting firmware; older versions may discard them when saving. Back up before downgrading, not after.
