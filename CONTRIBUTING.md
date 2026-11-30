# Contributing to Dipole

Open bugs, ideas and proposed changes in [Dipole's issues](https://github.com/marianomd/dipole/issues).
This project is maintained separately from FerriteFW; Dipole-specific reports belong here.
Dipole follows Ferrite's fixes and improvements while adding customization. Additional changes can be
developed here without waiting for upstream acceptance. See [VERSIONING.md](VERSIONING.md) for the proposed release and
configuration compatibility policy.

## Bug reports

Include:

- The version and build shown in About (MENU 0 9 8).
- The radio model and, for Console-related behavior, the Console version and operating system.
- The steps you followed, what happened and what you expected.
- Whether you can reproduce it with upstream Ferrite too, if you have checked.

## Code changes

Keep changes focused and describe the resulting behavior and relevant validation in the pull request.
Run the checks appropriate to the change in [DEVELOPING.md](DEVELOPING.md).
Screen changes follow [UI-RULES.md](UI-RULES.md).
For Dipole radio images, use the branded build command in [README.md](README.md#build-dipole).

Storage changes must identify their format and migration rules. Check both older upstream records and older
Dipole records, preserve unrelated data, and verify compatibility before merging upstream changes.
The current LP storage limitation is documented in [CUSTOMIZATION.md](CUSTOMIZATION.md#storage-compatibility-and-upstream-rebases).

Keep the original licence, required notices and third-party attribution. Do not submit stock firmware,
SSB patches or radio flash dumps to this repository.

Use synthetic data for examples, screenshots and test fixtures. Keep real channel/zone names, programmed
frequencies, identifiers, locations and raw diagnostic captures outside the public repository and release notes.

## Upstream changes

Ferrite's source is retained with its history so improvements can be brought into Dipole.
Contributions sent to FerriteFW follow [the upstream project's own contribution process](https://github.com/FerriteFW/ferrite/blob/main/CONTRIBUTING.md).

Keep changes focused, with reproduction steps and actual validation, so they are maintainable and reviewable
within Dipole. Offering a generally useful fix upstream is optional; upstream acceptance is not a design
requirement and does not block Dipole development or releases.
Track active work and follow-up checks in [DEVELOPMENT-PLAN.md](DEVELOPMENT-PLAN.md).
