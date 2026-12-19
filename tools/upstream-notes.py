#!/usr/bin/env python3
"""Render reviewed Ferrite provenance for Dipole release notes; no network access."""
import argparse
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parent.parent


def git(*args):
    return subprocess.check_output(['git', '-C', str(ROOT), *args], text=True).strip()


def render(data):
    exceptions = data.get('exceptions', [])
    if not isinstance(exceptions, list) or any(
        not isinstance(entry, dict) or any(not isinstance(entry.get(key), str) or not entry[key].strip()
                                          for key in ('change', 'reason'))
        for entry in exceptions
    ):
        raise ValueError('Upstream exceptions need a change and its reason')
    result = '## Ferrite changes included\n\nIncludes changes from **Ferrite ' + data['version'] + '**'
    if exceptions:
        result += ', except:\n\n' + '\n'.join('- **' + entry['change'] + ':** ' + entry['reason'] for entry in exceptions)
    else:
        result += '.'
    if data['unreleased']:
        result += '\n\nAlso includes reviewed changes after that release, through `' + data['revision'][:8] + '`.'
        highlights = [entry.get('release_summary', entry['summary']) for entry in data['unreleased']
                      if entry.get('included', True) and not entry['summary'].lower().startswith(('cla-signed:', 'ui tests:', 'tests:', 'chipsim:'))]
        if highlights:
            result += '\n\n' + '\n'.join('- ' + summary for summary in highlights)
    return result + '\n'


def notes():
    data = json.loads((ROOT / 'UPSTREAM.json').read_text(encoding='utf-8'))
    tag = 'v' + data['version']
    release = git('rev-parse', tag + '^{commit}')
    if release != data['release_commit']:
        raise ValueError('Ferrite release tag does not match reviewed provenance')
    revision = data['revision']
    subprocess.run(['git', '-C', str(ROOT), 'merge-base', '--is-ancestor', release, revision], check=True)
    subprocess.run(['git', '-C', str(ROOT), 'merge-base', '--is-ancestor', revision, 'HEAD'], check=True)
    commits = git('rev-list', '--reverse', '--no-merges', tag + '..' + revision).splitlines()
    if commits != [entry['commit'] for entry in data['unreleased']]:
        raise ValueError('Unreleased Ferrite changes do not match reviewed provenance')
    return render(data)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, help='save the release-note block as UTF-8 Markdown')
    args = parser.parse_args()
    text = notes()
    if args.output:
        args.output.write_text(text, encoding='utf-8')
    else:
        print(text, end='')


if __name__ == '__main__':
    main()
