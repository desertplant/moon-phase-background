# Development

These instructions are for building and releasing the application. Normal users
use the [one-command installer](README.md#install).

## Build locally

Use Rust 1.89+ for moonback. Building the renderer additionally requires a C/C++
compiler, CMake and libclang. Keep the two source projects separate.

In this repository:

```sh
cargo build --release --locked --offline
cargo fmt --all --check
cargo clippy --all-targets --locked --offline -- -D warnings
cargo test --locked --offline
```

## Build and test a release locally

With Python 3.12+ as a maintainer tool:

```sh
python3 tools/package_release.py --moonback target/release/moonback
python3 tests/installer.py dist
```

On Windows use `target/release/moonback.exe`. Packaging fetches the pinned
upstream release and verifies its SHA-256. For offline packaging, pass
`--renderer-archive PATH` to use a local copy. For a custom build, use
`--renderer PATH --renderer-license PATH` and optionally `--renderer-notices PATH`.

The packaging checks render offline in isolation before and after extraction.
The installer test uses a local download stand-in and temporary home to check
bad downloads, upgrades, rendering and schedule preview. It tests uninstall
on Unix and on GitHub-hosted Windows runners only. The generated test installer
only has hashes for the local target; publish only the combined installers
created by the [release workflow](.github/workflows/release.yml).

To run the local package without installing, unpack the generated archive into
`dist/` and run `./moonback.sh --check` on Unix. To use your own renderer directly,
run `target/release/moonback --renderer /absolute/path/to/moon-phase-render`.

## Test with the real renderer

On Linux/macOS:

```sh
MOONBACK_TEST_RENDERER=/path/to/moon-phase-render-rs \
  cargo test --locked --offline real_native_renderer -- --ignored --nocapture
```

The routine suite uses fake desktop tools and temporary directories. The optional
native integration test compares exports against direct renderer output and
checks cache updates and scheduling in isolation. No tests change the live
desktop or create a live job. Windows/macOS desktop behavior still needs native
validation.

## Linux desktop smoke test

After a release build, run `timeout 40s sh tests/linux-desktop.sh target/release/moonback`.
The [Linux CI job](.github/workflows/tests.yml) lists the required packages.
The test uses a temporary home, Xvfb, a private D-Bus and a keyfile settings
store. It checks a real `feh` root pixmap, reads back both GNOME picture keys,
and verifies file-descriptor delivery and cancellation against a test portal.
The remaining desktop command tests use stand-ins, not live compositors.

See [distribution](DISTRIBUTION.md) for the automated release workflow.
