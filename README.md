<img src="assets/icon.svg" width="64" height="64" alt="">

# 🦀 RustBook — complete offline Rust library, in Rust

A **native Linux app written entirely in Rust** (egui/eframe, same framework and
design language as [ytm-rs](https://github.com/grapedjuice/ytm-rs): near-black
plum surfaces `rgb(12,10,14)`, red accent `rgb(255,48,72)`, glassy rounded
widgets, slim sidebar, pill buttons, and a **player-style bottom bar** — here
the "player" plays your reading like karaoke).

The complete Rust documentation lives on this machine — **no network needed**:

- **Converted books** (`library/src-books` clones → `library/html` mdBook builds):
  The Rust Programming Language (111 pp), Rust by Example (197), Reference (120),
  Nomicon (62), Edition Guide (54), Embedded Rust Book (44)
- **Full rustup docs, linked live** from your toolchain (always matches your
  `rustc`): std, core, alloc, proc_macro, Cargo Book, rustc Book, Error Code
  Index, Unstable Book, Style Guide, Clippy, rustdoc Book

![Reading with focus word + voice](assets/screenshots/reading.png)
![Library home](assets/screenshots/library.png)

## Install (easy, native)

**One-line curl install** (latest release + complete offline library):

```sh
curl -fsSL https://raw.githubusercontent.com/sudu-mahaththaya/rust-book/main/install-curl.sh | bash
```

🌐 **Website:** https://sudu-mahaththaya.github.io/rust-book/

Or install from source:

```sh
git clone https://github.com/sudu-mahaththaya/rust-book.git
cd rust-book
./install.sh --with-data   # builds the app, downloads voices, builds the complete offline library
rust-book                  # run it (also in your app menu as “RustBook”)
```

`--with-data` is a one-time ~300 MB download (Piper voices + book sources),
then everything runs **fully offline**. Without `--with-data` the installer
still installs the app for any data already present. Options: `PREFIX=/usr/local
./install.sh`, `./install.sh --no-build`, remove with `./uninstall.sh [--purge-data]`.
Arch users can also use the bundled `PKGBUILD` (`makepkg -si`).

Requirements: Rust toolchain (`rustup default stable`, plus the `rust-docs`
component for std/core docs: `rustup component add rust-docs`), `git`, `curl`,
`python3`, and on Linux a Wayland/X11 session with OpenGL + PipeWire/PulseAudio
for voice playback.

## Launch

```sh
rust-book                # installed command (app-menu entry too)
./rust-book              # from a checkout: project launcher → target/release/rust-book
cargo build --release    # rebuild the 9 MB binary from source
```

## Focus reading — one simple method

Exactly **one word is lit** (red pill). Everything else fades by distance,
karaoke-style. Your eyes stay on that word — it never leaves the focus line:

| Input | What happens |
|---|---|
| `Space` / ▶ | Lit word advances word-by-word at your WPM (slider in bottom bar; longer pauses at punctuation) |
| � 🔊 Voice / `V` | **Human offline narration** (Piper neural voice, bundled in `tts/`, ~180 MB, no network): a narrator reads aloud sentence by sentence while the lit word tracks the voice — listen + watch together. Next sentence is pre-generated so playback never stalls. Code blocks are skipped, not read aloud |
| `←` / `→` | Move the lit word (hold to repeat, `Shift` = ×10) |
| `↑` / `↓` | Jump a paragraph |
| **Scroll** (wheel / trackpad / scrollbar) | The lit word **follows you** — it re-lights on the first word at the focus line (38% of screen). Scrolling moves the word, never the other way |
| Click any word | It becomes the lit word (links open) |
| `F` / ◎ | Toggle the distance dimming |
| `A+` / `A−` | Text size |
| `Ctrl+K` | Search (chapters + full text of all converted books) |
| `Ctrl+D` / ☆ | Bookmark page |
| `Esc` | Stop + undim |

Bottom bar: ⏮ ◀ **▶** ▶ ⏭ transport, clickable progress hairline, WPM slider
(also sets voice speed), 🎙 voice picker (Ryan ⭐ / Lessac), 🔊 voice toggle, ◎ focus, A−/A+. Position per page, WPM, font, theme and bookmarks persist in
`~/.config/rust-book/state.json`; reopening resumes your last page and word.

Home screen is a ytm-style card grid of all 23 books; the sidebar is the full
chapter tree. Dark by default, ☀/☾ toggle in the top bar.

## Update the library

```sh
git -C library/src-books/book pull     # any book, then:
python3 build_library.py               # rebuild HTML + index (build tooling only)
rustup update                           # rustup docs follow automatically (live link)
```

Requires: `rustc` + `rust-docs` component, `mdbook` (`cargo install mdbook`)
for rebuilding books, and on Linux: Wayland/X11 + OpenGL (eframe glow backend).

## Layout

```
src/main.rs          the whole app (Rust): UI, HTML parser, focus engine, Piper voice worker
tts/                 bundled offline Piper binary + voices (gitignored):
                       en_US-ryan-high ⭐ default — warmest, most human Piper voice (~120 MB, still 6× faster than real-time)
                       en_US-lessac-medium — lighter/faster fallback (auto-used if a voice ever fails on a word)
Cargo.toml           eframe/egui 0.37 + serde — same stack family as ytm-rs
build_library.py     mdbook build + index.json/texts.json generation
app/focus.js|css     optional: same focus reader injected into HTML for browser use
library/src-books/   cloned book sources (gitignored)
library/html/        built books (gitignored)
rust-book            launcher script
```
