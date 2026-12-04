# Dipole user guide

The complete **Dipole 1.0.4** guide covers all 13 chapters of ordinary radio operation, with 36 adapted topics.
Use the **Changes from Ferrite** view or its opening topic index to find Dipole's own behaviour immediately.
The same sections carry a visible **Dipole** badge inside the complete guide. Search works in either view.

- [Read online](https://marianomd.github.io/dipole/manual/).
- [Download the updated self-contained offline HTML](https://github.com/marianomd/dipole/releases/download/dipole-v1.0.4/dipole-user-guide-1.0.4-updated.html).
- [Firmware and matching Console](https://github.com/marianomd/dipole/releases/latest).

The offline file includes every image and needs no remote fonts or styles. **Print / save PDF** restores the
complete guide before printing. The scope photograph shows the radio's actual LCD; other UI examples use synthetic simulator data.

## Maintaining the guide

- `upstream/guide.html` is an unchanged reference from the revision recorded in `upstream/provenance.json`.
- `dipole/*.md` holds our topic text. `patches.json` describes replacement/append placement, the entry-point
  summary and the expected upstream topic fingerprint. Our content is not stored as edits inside a large
  inherited file.
- `guide.css` and `guide.js` provide the extra navigation, search and Dipole markers.
- `index.html` is generated and committed for GitHub Pages and release downloads. Do not edit it directly.

Build and verify from the firmware repository root:

```sh
python -m pip install Markdown beautifulsoup4
python tools/build_user_guide.py
python tools/build_user_guide.py --check
```

For a new upstream guide, keep the old reference and compare it with the new revision. Review each adapted
topic against both versions, revise our text if needed, and only then update the accepted fingerprint.
The builder refuses an unexpected reference hash, moved/changed adapted topic, duplicate anchor, unresolved
image or broken internal link. It never silently replaces our text with an upstream update.

When upstream adds equivalent functionality, review whether the corresponding Dipole badge and entry-point
item are still a useful distinction. This is a user guide, not a development log. Keep implementation and
storage details in `VERSIONING.md` / `CUSTOMIZATION.md`; verify menu paths against source and the simulator.

## Attribution

Adapted from the Ferrite 0.9.8 user guide in
[FerriteFW/ferrite-website](https://github.com/FerriteFW/ferrite-website), under its **PolyForm Noncommercial
1.0.0** licence; the original notice and full terms are retained in [upstream/LICENSE.md](upstream/LICENSE.md).
Dipole adaptations use the same terms. This source is distinct from FerriteFW/docs, the separate technical
specification. Dipole is independently maintained and is not supported by FerriteFW.

Required Notice: Copyright 2026 Alex Harvey (https://ferritefw.dev)
