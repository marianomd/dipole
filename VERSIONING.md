# Dipole versioning and release plan

Proposal prepared 2026-11-28 for the first independent release. This document describes the intended policy
and work still required; the version, product protocol, Console and signing changes are not implemented yet.

## Independent product

Dipole has its own priorities and release schedule. Ferrite is its source lineage, not a release dependency
or design approval process. Keep the GitHub fork and history for selective integration, without requiring
every upstream release to be merged. Keep the original licence, required notices and third-party attribution.

Record the reviewed upstream base separately, currently Ferrite 0.9.7 at `940dd42`. It is provenance, not a
component of Dipole's public version number.

## Release numbers

The recommended first independent release is **Dipole 1.0.0-beta1**. Use additional `betaN` releases while
reception and upgrade validation remain open, then `1.0.0-rcN` and finally `1.0.0` when the release criteria
pass. A beta is a published prerelease, not a claim of stable reception or configuration contracts.

Use [Semantic Versioning](https://semver.org/spec/v2.0.0.html):

- **Patch**, such as 1.0.1: compatible bug fixes.
- **Minor**, such as 1.1.0: compatible features and improvements.
- **Major**, such as 2.0.0: an incompatible change to a supported public contract, with a transition plan.

Public contracts include supported configuration import/export and upgrade paths, the published remote-control
interface and advertised Console compatibility. A schema revision with a supported migration is not automatically
a major release. Document intentional control/behavior changes even when storage and protocols are unchanged.

Use `betaN` and `rcN` for prereleases, without a dot before the suffix number. Optional metadata such as
`+gCOMMIT` identifies a build but does not affect SemVer ordering. Keep the immutable git build ID available on the radio,
in manifests and in build reports.

The firmware version must agree in Cargo.toml/Cargo.lock, About, remote version replies, the update manifest,
download name and release notes. `FERRITE_PRODUCT_NAME=DIPOLE` supplies the display identity; renaming a file
does not change its embedded version. Legacy internal variable and crate names can remain until changing
them has a practical purpose.

### Tags and history

- Use **`dipole-v1.0.0-beta1`** for the proposed firmware prerelease tag, and `dipole-vVERSION` thereafter.
  Adapt tooling that currently strips only a leading `v`.
- Name the main artifact **`dipole-1.0.0-beta1.ffw`**.
- Retain inherited Ferrite tags and the historical `v0.9.7-exp.1`. Never move a published tag or silently
  replace its files; correct mistakes in a new release.
- Build and report the exact clean tagged source. The earlier experimental release is part of Dipole's history,
  not the numbering rule for future development.

Console has its own SemVer sequence, initially proposed as **Dipole Console 1.0.0-beta1**. Matching first
numbers are convenient, not a requirement to release the projects together. Each release records an explicit
compatibility table for product, protocol/capabilities, schemas and supported migrations.

## Separate compatibility identifiers

Public versions describe releases. They must not be used to guess a file's structure or flash addresses.

| Identifier | Current development source | Responsibility |
| --- | --- | --- |
| Firmware product/version | DIPOLE display; inherited v0.9.7 | Product identity and release ordering |
| Build ID | Git commit; dirty marker for local changes | Exact installed source |
| Console version | Upstream checkout 0.9.4; no own release | Independent PC/web application release |
| Link protocol | 1 | Remote command contract; negotiate extensions explicitly |
| SPI layout | 3 | Physical flash map |
| Common app-state schema | 2 | Shared saved application state |
| Dipole extensions | DPLE v1; optional DPLW v1 | LP assignments and extra Watch selection |
| Update container | `ferrite-update-1` | Package format; explicit product identity is still missing |
| Console codeplug | `ferrite-codeplug` v2 | Upstream export format; omits custom Dipole state |

A firmware release need not change storage versions. Change a schema when its encoding changes; change the
SPI layout when physical regions move or their allocation changes.

When formats diverge, identify them by **family + format/version**, not an unqualified integer: a future
Dipole layout4 must not be mistaken for a Ferrite layout4. Current shared layout3 remains a deliberately
supported legacy format. Introduce and validate that namespace before creating a divergent layout.

## Configuration and migrations

Current additions use the existing settings/state area: common state v2 with DPLE v1 and optional DPLW v1.
They allocate no new flash region. The payload is 622 bytes, or 631 for Zone only, within the existing
1024-byte limit. **Changing the product version alone requires no migration or reset.**

The reader already accepts baseline records without a Dipole tail, the original legacy LP tail and identified
Dipole extensions. See [current storage behavior and limitations](CUSTOMIZATION.md#storage-compatibility-and-upstream-rebases).
This covers reviewed formats, not arbitrary future upstream writers.

### Firmware responsibilities

- Migrate small logical settings/state records by source and destination schema.
- Define defaults, preserve unrelated fields and calibration, and use the store's durable save mechanism.
- If menu items move, migrate saved numeric LP paths or introduce stable action IDs with a conversion.
  A path still being syntactically valid does not mean it still selects the user's intended action.
- Before introducing future schemas, implement an unknown/newer-schema write guard. Do not silently default
  and overwrite data an older reader cannot understand. The current extension reader can fall back to defaults;
  this guard is future work, not a claim about existing downgrade safety.
- Test older/default/malformed records, repeated startup after migration and interrupted writes with fixtures.

### Console responsibilities

- Make and verify full backups before installation or destructive conversion. Record radio identity and source
  product/build/layout/schema metadata; keep user backups and radio-specific data out of source control.
- Import/export all supported Dipole settings, including LPs and Watch modes. Current upstream codeplug exports
  omit those extensions even though a full flash backup contains them.
- Coordinate firmware + SPI parts updates and bulk migrations when the physical layout changes, with a durable
  recovery marker and verification before completing the transition.
- Publish supported source/destination combinations and refuse unsupported writes before modifying the radio.
  Do not choose a migration merely because one SemVer is greater than another.

Upstream Console already implements physical layout **2 -> 3** migration and copies the settings/slot region.
It is not a migration implementation for arbitrary future Dipole records. Reuse reviewed mechanisms where
appropriate; future Dipole layouts do not have to follow Ferrite's choices.

### Rollback

An upgrade does not imply safe downgrade. State whether an older version can read and write the new state,
whether a tested reverse conversion exists, or whether rollback requires the saved full backup. Restoring
a reviewed backup is the default when formats diverge. Preserve calibration and radio identity and document
the matching reader/restorer procedure. Matching version numbers do not establish format compatibility.

## Dipole Console and release identity

An own Console is not required just to change the displayed version or install a local unsigned image on the
current layout. It is needed for a complete Dipole update and configuration workflow.

The upstream Console currently:

- Fetches firmware updates from `https://ferritefw.dev/releases/latest.json` and app updates from upstream Console.
- Compares only three numeric version components, ignoring prerelease ordering and product identity.
- Trusts Ferrite's firmware signing key. A missing signature and a signature from an untrusted key are different cases.
- Receives no explicit product ID in firmware HELLO/INFO or `.ffw` manifests; the display wordmark is insufficient.
- Cannot represent the extra Watch modes or export custom LP assignments through normal settings/codeplug UI.

The first Dipole Console should:

1. Have its own product identity, repository, releases and application updater configuration.
2. Discover an explicit **`dipole` product ID**, build, protocol and capabilities. Make discovery extensible
   without silently changing existing packet lengths. Treat old unidentified builds as legacy and use a
   reviewed/manual transition, never identification by `v0.9.7` alone.
3. Validate product/model/kind and supported compatibility identifiers in the signed update manifest. Decide
   and test a negotiated format extension or a new identified format; an ignored field in an old parser
   cannot enforce product matching.
4. Use a **Dipole release signing key** and product-specific trust policy. Keep private material outside source
   control and publish only the public key. Retain the Ferrite key under its upstream identity. Installing
   upstream firmware is a deliberate product switch, not an ordinary Dipole update.
5. Compare full SemVer correctly and separate stable/prerelease update channels. Until a Dipole feed exists,
   disable automatic firmware/app update offers instead of querying the upstream feed.
6. Include custom state in versioned, validated export/import. LP editing can follow separately; backup
   fidelity must not depend on the editor being finished.
7. Build against a pinned firmware/core revision, not whichever sibling checkout is present. Test and publish
   the supported compatibility matrix.

Existing bootloader image requirements still apply. Console's release signature authenticates the package;
it does not add hardware secure boot. An explicitly unsigned first beta remains possible with a full backup,
local-file installation and a clear unsigned label. It must not be presented as a signed Dipole distribution.

## First independent release

Recommended scope: the implemented shortcuts, Zone Watch, receive/HF fixes and display changes listed in
[README.md](README.md#changes-from-ferrite-097), disclosing remaining reception measurements. Do not add the
pending filter, BFO or font investigation just to fill the release.

- [ ] Confirm the proposed version, tag convention and beta scope; update the embedded version and lockfile
  together, keeping upstream provenance separate.
- [ ] Publish the release source on the default branch without rewriting existing tags. The current receive-fix
  branch is local; the old experimental release does not contain this work.
- [ ] Implement and verify product discovery/package matching, own Console update behavior and the selected
  signed or explicitly unsigned distribution path. A complete Console editor overhaul is not required.
- [ ] Review supported upgrade/import/rollback paths. Keep layout3 and current schemas unless a specific
  release change needs more; renumbering the firmware is not a reason to migrate data.
- [ ] Adapt packaging to `dipole-v` tags and own product/version/signature. The inherited workflow is under
  `.forgejo/workflows`; it is not a functioning GitHub Actions release pipeline for this fork. A controlled
  local release build is also possible with artifacts and validation from the exact tagged source.
- [ ] Build standard branded **tx** firmware and matching reader/restorer/SPI assets as required. Do not ship
  **tx-bench** as the normal user release. Do not set `FERRITE_OFFICIAL=1` to imply an upstream release;
  add Dipole release identity separately if needed.
- [ ] Run appropriate host/driver/simulator, ARM lint, placement and package checks. Disclose RF limitations
  in beta notes; reserve final 1.0.0 for reception, update and recovery validation, including known-station
  SEEK and weak/short AM transmissions.
- [ ] Stage the `.ffw`, required reader/restorer, checksums, signature/public-key instructions as applicable,
  licences and build report. Verify the distributed files and their internal version/build identity.
- [ ] Document installation, verified full backup and return to Ferrite/older Dipole, including omissions in
  ordinary codeplug exports. Name the tested Console version and transition procedure.
- [ ] Publish as a GitHub prerelease; update README's download link after all assets are present.

Until these tasks are complete, this proposal and README describe development state; no new release or
storage compatibility promise has been made.
