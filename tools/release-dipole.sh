#!/bin/sh
# Build a signed Dipole release without storing private signing material in the checkout.
set -eu
cd "$(dirname "$0")/.."
: "${DIPOLE_SIGN_KEY:?Set the external minisign secret-key path}"
test -z "$(git status --porcelain)" || { echo 'Release source must be clean' >&2; exit 1; }
python3 tools/release-version.py --console "${DIPOLE_CONSOLE_DIR:-../ferrite-console}" --check-pin
export FERRITE_PRODUCT_NAME=DIPOLE
unset FERRITE_OFFICIAL
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["workspace"]["package"]["version"])')
out="target/dipole-$version"
mkdir -p "$out"
# Every release records its reviewed Ferrite baseline and any post-release improvements.
python3 tools/upstream-notes.py --output "$out/UPSTREAM.md"
# Keep the normal TX image's optional persistent receiver diagnostics, without bench commands.
sh tools/build-custom.sh tx rf-trace
python3 tools/stackcheck.py --nested-acars
for kind in reader restorer; do sh tools/build-custom.sh "$kind"; done
cp target/ferrite-tx-rftrace.ffw "$out/dipole-$version.ffw"
cp target/ferrite-reader.btf "$out/dipole-reader.btf"
cp target/ferrite-restorer.btf "$out/dipole-restorer.btf"
cp docs/manual/index.html "$out/dipole-user-guide-$version.html"
python3 tools/ffw.py manifest "$out/dipole-$version.ffw" > "$out/manifest.json"
comment="Dipole $version $(git rev-parse --short=7 HEAD)"
minisign -S -s "$DIPOLE_SIGN_KEY" -m "$out/manifest.json" -t "$comment"
python3 tools/ffw.py add-sig "$out/dipole-$version.ffw" "$out/manifest.json.minisig"
python3 tools/ffw.py check "$out/dipole-$version.ffw"
for file in dipole-reader.btf dipole-restorer.btf; do
    minisign -S -s "$DIPOLE_SIGN_KEY" -m "$out/$file" -t "$comment"
    minisign -V -p dipole-minisign.pub -m "$out/$file"
done
cp LICENSE.md THIRD-PARTY-LICENSES.md dipole-minisign.pub "$out/"
(cd "$out" && sha256sum *.ffw *.btf *.html *.md *.pub > SHA256SUMS)
minisign -S -s "$DIPOLE_SIGN_KEY" -m "$out/SHA256SUMS" -t "$comment"
minisign -V -p dipole-minisign.pub -m "$out/SHA256SUMS"
echo "Signed Dipole $version assets: $out"
