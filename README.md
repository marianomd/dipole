# Dipole

**Versatile by design. Yours to configure.**

**Experimental release:** [Download Dipole 0.9.7-exp.1](https://github.com/marianomd/dipole/releases/tag/v0.9.7-exp.1).
Read the backup, installation and return-to-Ferrite procedure on the release page before installing.

Dipole is customizable firmware for the **Radtel RT-950 Pro**, based on
[Ferrite](https://github.com/FerriteFW/ferrite). This repository remains a GitHub fork so upstream
improvements can be brought into Dipole while keeping its own features and identity.

Dipole is an unofficial derivative, maintained separately and not supported by FerriteFW.

## Current status

Experimental, based on Ferrite **0.9.7** at `940dd42`. The first addition is configurable numeric
long presses: choose a destination from the full menu or quick settings for each of **LP0-9**.

The current storage extension is tested against that base. Its compatibility with future upstream
state-format changes still needs an explicit migration before rebasing onto those changes.
See [storage compatibility](CUSTOMIZATION.md#storage-compatibility-and-upstream-rebases).

## Configure long presses

Open **MENU 0 9 1 3 (System > Keys and lock > Shortcuts)** on the radio.

- Select a digit with **0-9**, up/down, or the knob.
- Press **Right** to browse destinations, then choose the menu item.
- **Star** can assign an entire group or submenu.
- **OK** on the shortcut list runs the selected assignment; **#** restores that digit's factory action.

For **LP8 -> HF mode (MENU 0 3 3)**, open the list and press **8, Right, 3, 3**.
Assignments survive a restart. Full instructions and behavior rules are in [CUSTOMIZATION.md](CUSTOMIZATION.md).

The standard settings record keeps Ferrite's format. A matching Ferrite Console can edit normal settings;
its settings/codeplug exports do not include Dipole's custom LP assignments. A whole-radio flash backup does.
A PC editor for LP assignments has not been implemented.

## Build Dipole

Follow [DEVELOPING.md](DEVELOPING.md) for the pinned Rust toolchain, Python dependencies and ARM tools, then run:

```sh
FERRITE_PRODUCT_NAME=DIPOLE sh tools/build-custom.sh tx
```

The result is `target/ferrite-tx.ffw`; it can be renamed to `dipole-VERSION.ffw` for distribution.
This build displays **DIPOLE**, includes the unofficial-build notice and original attribution, and omits
the Ferrite logo. The Rust crate and protocol names stay compatible with upstream.

Local builds are unsigned. To install one with Ferrite Console, save a current whole-radio backup and choose
**Allow unsigned files** when loading the `.ffw`. Use the complete `.ffw`, which includes the SPI data parts.
Dipole does not yet publish a signed release or maintain its own Console.

## Follow upstream

The local development remotes are:

- `origin`: [marianomd/dipole](https://github.com/marianomd/dipole)
- `upstream`: [FerriteFW/ferrite](https://github.com/FerriteFW/ferrite)

Fetch upstream changes with `git fetch upstream`. Before merging or rebasing, review storage formats,
the flash map and required migrations, then run the checks in [DEVELOPING.md](DEVELOPING.md).

Ferrite supplies the radio platform: three VFO slots, channels and zones, scanning, APRS, FM broadcast,
HF reception and other tools. Its [documentation repository](https://github.com/FerriteFW/docs) describes
the base firmware; this repository documents Dipole's additions.

## Bugs and contributions

Report Dipole problems and ideas in [this repository's issues](https://github.com/marianomd/dipole/issues).
Include the firmware version/build, the steps you followed and what you expected.
See [CONTRIBUTING.md](CONTRIBUTING.md) for contribution and validation guidance.

## Attribution and licence

Dipole is derived from Ferrite. The original [PolyForm Noncommercial 1.0.0 licence](LICENSE.md),
required notices and [third-party licences](THIRD-PARTY-LICENSES.md) remain in place.
See [TRADEMARKS.md](TRADEMARKS.md) for Ferrite's names and logo policy.

Required Notice: Copyright 2026 Alex Harvey (https://ferritefw.dev)
