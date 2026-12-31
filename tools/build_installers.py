"""Pin exact release hashes in the two small bootstrap scripts."""
from argparse import ArgumentParser
from hashlib import sha256
from pathlib import Path
import tomllib

from upstream_renderer import TARGETS

HERE = Path(__file__).resolve().parent
VERSION = tomllib.loads((HERE.parent / 'Cargo.toml').read_text())['package']['version']


def build(folder, targets):
    checksums = {}
    for target in targets:
        asset = folder / f'moon-phase-background-{VERSION}-{target}.tar.gz'
        digest = sha256(asset.read_bytes()).hexdigest()
        if asset.with_name(asset.name + '.sha256').read_text().split()[0] != digest:
            raise ValueError(f'Checksum mismatch: {asset.name}')
        checksums[target] = digest
    for ext in ['sh', 'ps1']:
        template = HERE / f'moonback-installer.{ext}'
        script = template.read_text().replace('@version@', VERSION)
        for target in TARGETS:
            script = script.replace(f'@{target}@', checksums.get(target, ''))
        (folder / template.name).write_text(script, encoding='ascii', newline='\n')


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('--target', choices=TARGETS, help='Single-platform local smoke test only')
    args = parser.parse_args()
    build(args.folder, [args.target] if args.target else TARGETS)
