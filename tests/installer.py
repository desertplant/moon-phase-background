"""Run the published installer against local artifacts, never the live desktop."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'tools'))
from build_installers import VERSION, build
from package_release import host_platform


def check(folder, home):
    platform = host_platform()
    build(folder, [platform])
    env = dict(os.environ, HOME=str(home), USERPROFILE=str(home),
               LOCALAPPDATA=str(home / 'Local'), XDG_CONFIG_HOME=str(home / 'config'),
               XDG_CACHE_HOME=str(home / 'cache'), RELEASE_DIR=str(folder))
    for key in ['MOON_PHASE_BACKGROUND_RENDERER', 'MOON_PHASE_BACKGROUND_CACHE_DIR']:
        env.pop(key, None)
    if os.name == 'nt':
        app = home / 'Local/Moonback/moonback.exe'
        installer = (folder / 'moonback-installer.ps1').read_text()
        # Replace the network transport only. Exercise the real hashes and tar.exe.
        command = ['powershell.exe', '-NoProfile', '-NonInteractive', '-Command', r"""
            $ErrorActionPreference = 'Stop'
            function Invoke-WebRequest([switch]$UseBasicParsing, $Uri, $OutFile) {
                $asset = Join-Path $env:RELEASE_DIR ([IO.Path]::GetFileName($Uri))
                Copy-Item -LiteralPath $asset -Destination $OutFile
            }
            Invoke-Expression ([Console]::In.ReadToEnd())
        """]
    else:
        app = home / '.local/bin/moonback'
        installer = (folder / 'moonback-installer.sh').read_text()
        command = ['sh']
        transport = home / 'curl'
        transport.write_text('''#!/bin/sh
while [ "$1" != -o ]; do shift; done
cp "$RELEASE_DIR/${3##*/}" "$2"
''')
        transport.chmod(0o755)
        env['PATH'] = str(home) + os.pathsep + env['PATH']

    def run(*args, **kwargs):
        return subprocess.run(args, cwd=home, env=env, text=True, **kwargs)

    # A corrupt download must fail before installing anything.
    asset = folder / f'moon-phase-background-{VERSION}-{platform}.tar.gz'
    digest = asset.with_name(asset.name + '.sha256').read_text().split()[0]
    bad = installer.replace(digest, '0' * 64)
    assert bad != installer
    result = run(*command, input=bad, capture_output=True)
    assert result.returncode and 'checksum mismatch' in result.stderr.lower(), result
    assert not app.exists()
    run(*command, input=installer, check=True)
    personal = app.resolve().parent / 'personal.toml'
    personal.write_text('my design')
    run(*command, input=installer, check=True)
    run(app, '--check', check=True)
    run(app, '--offline', '--map-size', '2k', '--size', '320', '180', '--quiet',
        '--output', 'my preview.png', check=True)
    assert (home / 'my preview.png').read_bytes()[:8] == b'\x89PNG\r\n\x1a\n'
    run(app, 'schedule', '6h', '--dry-run', '--', '--map-size', '2k', check=True)
    # A real Windows task belongs to the SID, not the temporary home.
    if os.name != 'nt' or os.environ.get('GITHUB_ACTIONS') == 'true':
        run(app, 'uninstall', check=True, capture_output=True)
        assert not app.exists() and not app.is_symlink()
        assert personal.read_text() == 'my design'
        assert (home / 'my preview.png').is_file()
        result = run(*command, input=installer, capture_output=True)
        assert result.returncode and 'Refusing to overwrite' in result.stderr, result


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='moonback test ') as temp:
        check(Path(sys.argv[1]).resolve(), Path(temp))
