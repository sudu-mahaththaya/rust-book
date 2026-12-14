# Contributing to RustBook

Thanks for your interest! RustBook is a single-binary Rust app (`src/main.rs`)
plus small shell/Python build helpers.

## Dev setup

```sh
git clone https://github.com/sudu-mahaththaya/rust-book.git
cd rust-book
scripts/fetch-data.sh .        # voices + books (one time, ~300 MB)
cargo build --release
./target/release/rust-book     # or ./rust-book (launcher)
```

Requirements: stable Rust (`rustup default stable`), `git`, `curl`, `python3`,
and `mdbook` for library rebuilds (`cargo install mdbook`). Linux with
Wayland/X11 + OpenGL is needed to run the GUI.

## Before opening a PR

```sh
cargo test --release           # unit tests (path resolution etc.)
cargo build --release          # must be warning-free
```

- Keep changes focused; the app is intentionally one file (`src/main.rs`) —
  prefer small, well-named helpers over new modules unless clearly needed.
- Runtime data (`library/`, `tts/`) is gitignored and regenerable — never commit it.
- Update `CHANGELOG.md` under an *Unreleased* heading for user-visible changes.

## Releases

Automated: bump `version` in `Cargo.toml` + `pkgver` in `PKGBUILD`, update
`CHANGELOG.md`, commit to `main`, then push a tag — `.github/workflows/release.yml`
builds, packages `rust-book-vX.Y.Z-linux-x86_64.tar.gz`, and publishes the
GitHub release:

```sh
git tag vX.Y.Z && git push origin vX.Y.Z
```

The workflow can also be smoke-tested without cutting a release via
`gh workflow run release.yml` (manual dispatch builds/packages only; the
publish step is tag-gated).

Manual fallback (what pre-1.1 releases used): build the tarball with the
same layout as the workflow's Package step, then
`gh release create vX.Y.Z <tarball>`.
