# Releases

Run **Moonback releases** in GitHub Actions for a test build, or tag a version
matching [Cargo.toml](Cargo.toml) (for example `v0.3.0`) for a draft release.
Review and publish the draft to activate the README's `latest/download` links.
A local build or manual workflow run does not publish anything.

The [workflow](.github/workflows/release.yml) builds the Rust application on
Linux x86-64 and ARM64, Intel and Apple Silicon macOS, and Windows x86-64.
The renderer is the published Rust binary, not a moving branch. To change it,
update the version and platform hashes in [upstream_renderer.py](tools/upstream_renderer.py)
using the upstream release's checksums, and rerun the matrix.

Each job verifies the upstream archive **before** extraction, bundles its
licenses, runs an offline render with an empty PATH, and exercises the installer
against the local bundle. The final job checks all five bundles and generates
two short install scripts pinned to the release version and SHA-256 digests.
Publish these scripts and the matching archives together. Do not publish the
templates from `tools/` directly.

The installer fetches one matching compressed bundle, verifies and unpacks it
in a temporary directory, then runs `moonback install`. Rust checks the
renderer before installing. Users never need to download or open a ZIP.
On Unix the app lives in `~/.local/share/moonback` with a link in `~/.local/bin`;
Windows uses `%LOCALAPPDATA%\Moonback`. The PowerShell bootstrap adds that folder
to the current shell only. Neither installer enables a schedule or changes a
wallpaper. `moonback uninstall` removes the managed job and known app files,
not personal designs, cached maps, wallpapers or manual startup entries.

See [development](DEVELOPMENT.md) for local tests. A plain `cargo install`
builds only the manager and requires an existing scene renderer on PATH.
