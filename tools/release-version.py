#!/usr/bin/env python3
"""Set or verify the single product version shared by Dipole firmware and Console."""
import argparse
import json
from pathlib import Path
import re
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parent.parent
VERSION = r'\d+\.\d+\.\d+(?:-(?:beta|rc)\d+)?'


def workspace(path):
    return tomllib.loads(path.read_text(encoding='utf-8'))['workspace']['package']['version']


def files(firmware, console):
    return [firmware / 'Cargo.toml', firmware / 'Cargo.lock', console / 'Cargo.toml',
            console / 'Cargo.lock', console / 'package.json', console / 'package-lock.json',
            console / 'src-tauri/tauri.conf.json']


def set_version(firmware, console, version):
    paths = files(firmware, console)
    before = {path: path.read_text(encoding='utf-8') for path in paths}
    updated = {}
    for path, text in before.items():
        if path.name == 'Cargo.toml':
            text, count = re.subn(r'(\[workspace\.package\][\s\S]*?^version\s*=\s*)"[^"]+"',
                                  lambda m: m[1] + json.dumps(version), text, count=1, flags=re.M)
            if count != 1:
                raise ValueError(f'Missing workspace version: {path}')
        elif path.name == 'Cargo.lock':
            text, count = re.subn(r'(\[\[package\]\]\nname = "ferrite(?:-[^"]+)?"\nversion = )"[^"]+"',
                                  lambda m: m[1] + json.dumps(version), text)
            if not count:
                raise ValueError(f'Missing Dipole workspace packages: {path}')
        else:
            data = json.loads(text)
            data['version'] = version
            if path.name == 'package-lock.json':
                data['packages']['']['version'] = version
            text = json.dumps(data, indent=2, ensure_ascii=False) + '\n'
        updated[path] = text
    # Terminal snapshots include the public version line, unlike fixed-build UI fixtures.
    term = firmware / 'crates/ferrite-app/src/term'
    for path in [term / 'settings.golden', *(term / 'golden').glob('cmds*.txt')]:
        text = path.read_text(encoding='utf-8')
        updated[path] = re.sub(r'(firmware |\bv)' + VERSION + r'\b',
                               lambda m: m[1] + version, text)
    for path, text in updated.items():
        path.write_text(text, encoding='utf-8', newline='\n')


def check(firmware, console, expected=None, check_pin=False):
    version = workspace(firmware / 'Cargo.toml')
    values = {'firmware': version, 'Console Rust': workspace(console / 'Cargo.toml')}
    for name in ['package.json', 'package-lock.json', 'src-tauri/tauri.conf.json']:
        data = json.loads((console / name).read_text(encoding='utf-8'))
        values[name] = data['version']
        if name == 'package-lock.json':
            values['package-lock root'] = data['packages']['']['version']
    for root, label in [(firmware, 'firmware'), (console, 'Console')]:
        packages = tomllib.loads((root / 'Cargo.lock').read_text(encoding='utf-8'))['package']
        for package in packages:
            if re.fullmatch(r'ferrite(?:-.+)?', package['name']):
                values[f"{label} lock: {package['name']}"] = package['version']
    if expected is not None:
        values['requested release'] = expected
    wrong = [f'{name}={value}' for name, value in values.items() if value != version]
    if wrong:
        raise ValueError(f'Dipole {version}: firmware and Console must share one version; ' + ', '.join(wrong))
    if check_pin:
        head = subprocess.check_output(['git', '-C', str(firmware), 'rev-parse', 'HEAD'], text=True).strip()
        if (console / 'firmware-revision').read_text(encoding='utf-8').strip() != head:
            raise ValueError('Console firmware-revision must pin this exact firmware commit')
    return version


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--console', type=Path, default=ROOT.parent / 'ferrite-console')
    parser.add_argument('--set', metavar='VERSION', help='update both workspaces and all application manifests')
    parser.add_argument('--expect', metavar='VERSION', help='require the requested release/tag version')
    parser.add_argument('--check-pin', action='store_true', help='also require the exact firmware source pin')
    args = parser.parse_args()
    for value in [args.set, args.expect]:
        if value is not None and not re.fullmatch(VERSION, value):
            parser.error('Use a version such as 1.0.3 or 1.1.0-beta1')
    try:
        if args.set:
            set_version(ROOT, args.console, args.set)
        version = check(ROOT, args.console, args.expect, args.check_pin)
    except (KeyError, ValueError, FileNotFoundError) as error:
        parser.exit(1, str(error) + '\n')
    print(f'Dipole firmware and Console versions match: {version}')


if __name__ == '__main__':
    main()
