#!/usr/bin/env python3
"""Attach verified compatible Console Windows/HTML downloads to a Dipole firmware release."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import struct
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
    parser.add_argument('--console-version', help='Must equal --version; retained for existing callers')
    parser.add_argument('--replace', action='store_true', help='Replace same-named assets after verifying the Console release')
    parser.add_argument("--format", choices=["all", "windows", "html"], default="all")
    args = parser.parse_args()
    version = args.version
    console_version = args.console_version or version
    if console_version != version:
        parser.error('Firmware and Console must have the same release version')
    if any(not re.fullmatch(r'\d+\.\d+\.\d+(?:-(?:beta|rc)\d+)?', value) for value in (version, console_version)):
        parser.error('Expected a Dipole version such as 1.0.0 or 1.1.0-beta1')
    console_repo, firmware_repo = 'marianomd/dipole-console', 'marianomd/dipole'
    console_tag, firmware_tag = f'dipole-console-v{console_version}', f'dipole-v{version}'
    source, target = release(console_repo, console_tag), release(firmware_repo, firmware_tag)
    if source['draft'] or target['draft']:
        raise SystemExit('Publish both releases before attaching Console')
    archive = f'dipole-console-{console_version}-html.zip'
    windows = f'dipole-console-{console_version}-windows-x64.exe'
    pairs = []
    if args.format in ('all', 'windows'):
        pairs.append((windows, 'SHA256SUMS-windows.txt'))
    if args.format in ('all', 'html'):
        pairs.append((archive, 'SHA256SUMS-html.txt'))
    names = [name for pair in pairs for name in pair]
    assets = {asset['name']: asset for asset in source['assets']}
    out = root / 'target' / 'console-downloads' / version / console_version
    out.mkdir(parents=True, exist_ok=True)
    for name in names:
        asset = assets[name]
        path = out / name
        if not path.exists():
            gh('release', 'download', console_tag, '--repo', console_repo, '--pattern', name, '--dir', str(out))
        digest = 'sha256:' + hashlib.sha256(path.read_bytes()).hexdigest()
        if asset.get('digest') != digest:
            raise SystemExit(f'Console asset digest mismatch: {name}')
    for distribution, sums in pairs:
        checks = {}
        for line in (out / sums).read_text(encoding='utf-8-sig').splitlines():
            digest, name = line.split(maxsplit=1)
            checks[name.strip()] = digest
        if checks.get(distribution) != hashlib.sha256((out / distribution).read_bytes()).hexdigest():
            raise SystemExit(f'Console checksum mismatch: {distribution}')
        if distribution == windows:
            data = (out / distribution).read_bytes()
            if len(data) < 0x40 or data[:2] != b'MZ':
                raise SystemExit('Console is not a Windows executable')
            offset = struct.unpack_from('<I', data, 0x3c)[0]
            if offset + 6 > len(data) or data[offset:offset + 4] != b'PE\0\0' or struct.unpack_from('<H', data, offset + 4)[0] != 0x8664:
                raise SystemExit('Console is not a Windows x64 PE executable')
        else:
            with zipfile.ZipFile(out / distribution) as package:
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
                if not args.replace:
                    raise SystemExit(f'Firmware release already has a different {name}; no asset was replaced (use --replace intentionally)')
                pending.append(str(out / name))
        else:
            pending.append(str(out / name))
    if pending:
        options = ['--clobber'] if args.replace else []
        gh('release', 'upload', firmware_tag, *pending, '--repo', firmware_repo, *options)
    verified = {asset['name']: asset for asset in release(firmware_repo, firmware_tag)['assets']}
    for name in names:
        if verified[name].get('digest') != assets[name]['digest']:
            raise SystemExit(f'Uploaded digest mismatch: {name}')
    print(f'Verified Console {console_version} downloads and checksums for firmware {version}: {target["html_url"]}')


if __name__ == '__main__':
    main()
