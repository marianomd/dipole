#!/usr/bin/env python3
"""Attach the matching, already-published Console HTML distribution to a Dipole release."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tomllib
import zipfile


def gh(*args):
    return subprocess.check_output(['gh', *args], text=True, encoding='utf-8')


def release(repo, tag):
    return json.loads(gh('api', f'repos/{repo}/releases/tags/{tag}'))


def main():
    root = Path(__file__).resolve().parent.parent
    default = tomllib.loads((root / 'Cargo.toml').read_text(encoding='utf-8'))['workspace']['package']['version']
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--version', default=default)
    args = parser.parse_args()
    version = args.version
    if not re.fullmatch(r'\d+\.\d+\.\d+(?:-(?:beta|rc)\d+)?', version):
        parser.error('Expected a Dipole version such as 1.0.0-beta3')
    console_repo, firmware_repo = 'marianomd/dipole-console', 'marianomd/dipole'
    console_tag, firmware_tag = f'dipole-console-v{version}', f'dipole-v{version}'
    source, target = release(console_repo, console_tag), release(firmware_repo, firmware_tag)
    if source['draft'] or target['draft']:
        raise SystemExit('Publish both matching releases before attaching Console HTML')
    archive = f'dipole-console-{version}-html.zip'
    names = [archive, 'SHA256SUMS-html.txt']
    assets = {asset['name']: asset for asset in source['assets']}
    out = root / 'target' / 'console-html' / version
    out.mkdir(parents=True, exist_ok=True)
    for name in names:
        asset = assets[name]
        path = out / name
        if not path.exists():
            gh('release', 'download', console_tag, '--repo', console_repo, '--pattern', name, '--dir', str(out))
        digest = 'sha256:' + hashlib.sha256(path.read_bytes()).hexdigest()
        if asset.get('digest') != digest:
            raise SystemExit(f'Console asset digest mismatch: {name}')
    checks = {}
    for line in (out / names[1]).read_text(encoding='utf-8-sig').splitlines():
        digest, name = line.split(maxsplit=1)
        checks[name.strip()] = digest
    if checks.get(archive) != hashlib.sha256((out / archive).read_bytes()).hexdigest():
        raise SystemExit('Console HTML checksum mismatch')
    with zipfile.ZipFile(out / archive) as package:
        if package.testzip() is not None:
            raise SystemExit('Damaged Console HTML archive')
        required = {'dipole-console.html', 'LICENSE.md', 'THIRD-PARTY-LICENSES.md'}
        if not required.issubset(package.namelist()):
            raise SystemExit('Console HTML distribution is missing the application or notices')
    existing = {asset['name']: asset for asset in target['assets']}
    pending = []
    for name in names:
        if name in existing:
            if existing[name].get('digest') != assets[name]['digest']:
                raise SystemExit(f'Firmware release already has a different {name}; no asset was replaced')
        else:
            pending.append(str(out / name))
    if pending:
        gh('release', 'upload', firmware_tag, *pending, '--repo', firmware_repo)
    verified = {asset['name']: asset for asset in release(firmware_repo, firmware_tag)['assets']}
    for name in names:
        if verified[name].get('digest') != assets[name]['digest']:
            raise SystemExit(f'Uploaded digest mismatch: {name}')
    print(f'Verified matching Console HTML and checksum: {target["html_url"]}')


if __name__ == '__main__':
    main()
