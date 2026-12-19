# Notes for Dipole coding assistants

Dipole builds on Ferrite, incorporating its fixes and improvements with an additional layer of customisation.
Public descriptions emphasise that continuity; maintainer and support details belong in attribution.
Preserve Dipole's name, configuration compatibility and the owner's accepted behaviour when integrating upstream changes.
Contributions to Ferrite are optional and follow its own process; do not publish issues or comments without
the owner's instructions. See CONTRIBUTING.md, VERSIONING.md and DEVELOPMENT-PLAN.md.

- Keep the PolyForm Noncommercial 1.0.0 licence, required notices and upstream attribution.
- Put a prominent [online Dipole Console](https://marianomd.github.io/dipole-console/) link in the README and every release. State that the website follows development while release downloads bundle their exact firmware.
- Firmware releases include matching Console Windows x64 plus its checksum as the primary download, and HTML plus its checksum as an alternative.
- Firmware and Console share one release number. Set both with `python tools/release-version.py --set VERSION`;
  check manifests, lockfiles and the exact Console firmware pin before publishing. Keep old releases immutable.
- Firmware and Console release notes start with Dipole's own new features and fixes, in user-facing language.
  Put the verified output of `tools/upstream-notes.py` below them: the included Ferrite release, any additional
  reviewed changes, and explicit omissions or replacements with their reasons. Follow `.github/RELEASE_TEMPLATE.md`.
  Keep `UPSTREAM.json` current; never claim a newer complete baseline. Commit metadata such as CLA declarations
  and test-only changes do not belong in public release highlights.
- Release highlights contain only features, fixes or behaviour changes introduced since the previous Dipole
  release. Preserving existing improvements is a development requirement, not a release highlight. Do not add
  "keeps/preserves" catalogues of unchanged features; the complete feature overview belongs in the README/guide.
  Upstream exceptions identify only actual omissions or replacements in this integration, with a short reason.
- Shared images use the Dipole name and signing key; never claim to be an official Ferrite build.
- Never add stock firmware, SSB patch data, recordings, flash dumps or incompatible third-party code.
- Never write radio calibration or MCU option bytes.
- Use synthetic public examples. Real channel/zone names, programmed frequencies, identifiers, locations and
  raw diagnostic captures stay outside the public repository and release notes.
- Screen changes follow UI-RULES.md, including Dipole's configurable shortcuts and watch display.
- Inspect storage changes for overlap and supported migration paths before merging. Preserve unrelated data.
- Run the relevant checks in DEVELOPING.md, including radio-target validation for firmware changes.
- README's "Changes from Ferrite" lists current differences only. When upstream gains an equivalent feature,
  remove that item instead of keeping it as development history. Record source provenance in VERSIONING.md.
- Keep the README user-facing: current benefits, screenshots, downloads and guide links. Put retired-release
  references, implementation history, schema details and validation checklists in the dedicated technical docs.
