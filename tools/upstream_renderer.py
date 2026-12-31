"""Download the pinned Rust renderer for release builds, never at wallpaper time."""
from hashlib import sha256
from pathlib import Path
import tarfile
from urllib.request import urlopen
import zipfile

VERSION = '0.6.0'
TARGETS = {
    'linux-x86_64': ('x86_64-unknown-linux-gnu', '0fe6b88f83b9e6d8ccb312906254d24be658bcc34c5e31c7325eae187809049d'),
    'linux-arm64': ('aarch64-unknown-linux-gnu', '46b282275ed2ce8f05dfc50bb821b13b55fad9a32114ee747597812b26568972'),
    'macos-x86_64': ('x86_64-apple-darwin', '120295ee8e1a0114479abdaad93c247b87e46c3c06272a705f3430d86bc161b0'),
    'macos-arm64': ('aarch64-apple-darwin', 'f1fdfb63471b90307af9298880ea2f7de63d754cd0e5d2111e4a50c510460199'),
    'windows-x86_64': ('x86_64-pc-windows-msvc', 'bfc35dc64b5d868063d8e39f39772478be047d57eb268209c0ad01c81ab9f5ff'),
}


def fetch(target: str, dest: Path, archive: Path | None = None) -> Path:
    triple, expected = TARGETS[target]
    windows = target.startswith('windows-')
    name = 'moon-phase-render-' + triple + ('.zip' if windows else '.tar.gz')
    if archive is None:
        archive = dest / name
        url = f'https://github.com/desertplant/moon-phase-render/releases/download/v{VERSION}/{name}'
        with urlopen(url, timeout=90) as response:
            archive.write_bytes(response.read())
    if sha256(archive.read_bytes()).hexdigest() != expected:
        raise ValueError(f'Checksum mismatch for {name}')
    if windows:
        with zipfile.ZipFile(archive) as source:
            source.extractall(dest)
    else:
        with tarfile.open(archive, 'r:gz') as source:
            source.extractall(dest, filter='data')
    binary = 'moon-phase-render.exe' if windows else 'moon-phase-render'
    [exe] = dest.rglob(binary)
    return exe
