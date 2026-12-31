#!/usr/bin/env python3
"""Build a portable release archive. Python is a maintainer tool, not a runtime dependency."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import struct
import subprocess
import tarfile
import tempfile
import tomllib
import upstream_renderer

ROOT = Path(__file__).resolve().parents[1]


def run(command, **kwargs):
    return subprocess.run([str(s) for s in command], check=True, text=True, encoding="utf-8", **kwargs)


def host_platform():
    system = {'Linux': 'linux', 'Darwin': 'macos', 'Windows': 'windows'}.get(platform.system())
    arch = {'AMD64': 'x86_64', 'x86_64': 'x86_64', 'aarch64': 'arm64', 'arm64': 'arm64'}.get(platform.machine())
    if system is None or arch is None:
        raise ValueError(f'Unsupported platform: {platform.system()} {platform.machine()}')
    return f'{system}-{arch}'


def copy_executable(source, destination):
    shutil.copyfile(source, destination)
    destination.chmod(0o755)


def smoke_test(folder):
    suffix = '.exe' if os.name == 'nt' else ''
    with tempfile.TemporaryDirectory(prefix='moonback-release-check-') as name:
        work = Path(name)
        home = work / 'home'
        home.mkdir()
        env = dict(os.environ, HOME=str(home), USERPROFILE=str(home),
                   LOCALAPPDATA=str(home / 'AppData/Local'),
                   XDG_CONFIG_HOME=str(home / '.config'), XDG_CACHE_HOME=str(home / '.cache'))
        for key in ['MOON_PHASE_BACKGROUND_RENDERER', 'MOON_PHASE_BACKGROUND_CACHE_DIR',
                    'MOON_PHASE_RENDER_ASSETS_DIR', 'VIRTUAL_ENV', 'PYTHONPATH']:
            env.pop(key, None)
        # The renderer must be found in the application folder, not on PATH.
        env['PATH'] = str(work / 'empty-path')
        app = folder / ('moonback' + suffix)
        run([app, '--check'], cwd=work, env=env, stdout=subprocess.DEVNULL)
        output = work / 'offline preview.png'
        run([app, '--config', folder / 'examples/offline.toml', '--size', '320', '180',
             '--offline', '--quiet', '--output', output], cwd=work, env=env)
        header = output.read_bytes()[:24]
        if header[:8] != b'\x89PNG\r\n\x1a\n' or struct.unpack('>II', header[16:24]) != (320, 180):
            raise ValueError('Portable package produced an invalid preview')
        if output.with_suffix('.json').exists() or list(work.glob('.moonback-*')):
            raise ValueError('Portable export left sidecars or staging files')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--moonback', type=Path, required=True)
    source = parser.add_mutually_exclusive_group()
    source.add_argument('--renderer', type=Path)
    source.add_argument('--renderer-archive', type=Path, help='Local copy of pinned upstream release')
    parser.add_argument('--renderer-license', type=Path)
    parser.add_argument('--renderer-notices', type=Path)
    parser.add_argument('--renderer-revision', default='local-build')
    parser.add_argument('--output-dir', type=Path, default=ROOT / 'dist')
    args = parser.parse_args()
    version = tomllib.loads((ROOT / 'Cargo.toml').read_text())['package']['version']
    target = host_platform()
    suffix = '.exe' if os.name == 'nt' else ''
    with tempfile.TemporaryDirectory(prefix='moonback-upstream-') as name:
        if not args.renderer:
            args.renderer = upstream_renderer.fetch(target, Path(name), args.renderer_archive)
            args.renderer_license = args.renderer.parent / 'LICENSE'
            args.renderer_notices = args.renderer.parent / 'README.md'
            args.renderer_revision = 'v' + upstream_renderer.VERSION
        elif not args.renderer_license:
            parser.error('--renderer requires --renderer-license')
        package(args, target, suffix, version)


def package(args, target, suffix, version):
    renderer = args.renderer.resolve(strict=True)
    app = args.moonback.resolve(strict=True)
    help_text = run([renderer, 'scene', '--help'], capture_output=True).stdout
    if not all(flag in help_text for flag in ['--config', '--date', '--size', '--map-size']):
        raise ValueError('Renderer must support the scene command')
    renderer_version = run([renderer, '--version'], capture_output=True).stdout.strip()
    args.output_dir.mkdir(parents=True, exist_ok=True)
    name = f'moon-phase-background-{version}-{target}'
    with tempfile.TemporaryDirectory(prefix='moonback-package-') as temporary:
        stage = Path(temporary)
        folder = stage / 'moon-phase-background'
        folder.mkdir()
        copy_executable(app, folder / ('moonback' + suffix))
        copy_executable(renderer, folder / ('moon-phase-render-rs' + suffix))
        for filename in ['README.md', 'OPTIONS.md', 'AUTOMATIC_UPDATES.md', 'MANUAL_SCHEDULING.md', 'DEVELOPMENT.md', 'LICENSE']:
            shutil.copyfile(ROOT / filename, folder / filename)
        if os.name != 'nt':
            copy_executable(ROOT / 'moonback.sh', folder / 'moonback.sh')
        shutil.copytree(ROOT / 'examples', folder / 'examples')
        shutil.copyfile(ROOT / 'examples/moon.toml', folder / 'moon.toml')
        (folder / 'data').mkdir()
        shutil.copyfile(ROOT / 'data/preview.jpg', folder / 'data/preview.jpg')
        notices = [args.renderer_license.read_text(encoding='utf-8'),
                   run([renderer, 'scene', '--licenses'], capture_output=True).stdout]
        if args.renderer_notices:
            notices.append(args.renderer_notices.read_text(encoding='utf-8'))
        for notice in sorted(renderer.parent.glob('*.LICENSE')):
            notices.append(notice.name + '\n' + notice.read_text(encoding='utf-8'))
        (folder / 'THIRD_PARTY.txt').write_text('\n\n'.join(notices), encoding='utf-8')
        manifest = dict(version=version, platform=target, renderer=renderer_version,
                        renderer_revision=args.renderer_revision,
                        files={p.name: hashlib.sha256(p.read_bytes()).hexdigest()
                               for p in [folder / ('moonback' + suffix), folder / ('moon-phase-render-rs' + suffix)]})
        (folder / 'bundle.json').write_text(json.dumps(manifest, indent=2) + '\n', encoding='utf-8')
        smoke_test(folder)
        # One format everywhere; Windows 10/11 include tar.exe.
        output = args.output_dir / (name + '.tar.gz')
        with tarfile.open(output, 'w:gz') as archive:
            archive.add(folder, arcname=folder.name)
        digest = hashlib.sha256(output.read_bytes()).hexdigest()
        output.with_name(output.name + '.sha256').write_text(f'{digest}  {output.name}\n', encoding='ascii')
        # Check the archive itself, not just the uncompressed staging folder.
        with tempfile.TemporaryDirectory(prefix='moonback-extracted-') as extracted:
            with tarfile.open(output) as archive:
                archive.extractall(extracted, filter='data')
            smoke_test(Path(extracted) / folder.name)
    print(f'Portable release verified: {output.resolve()} ({output.stat().st_size:,} bytes)')


if __name__ == '__main__':
    main()
