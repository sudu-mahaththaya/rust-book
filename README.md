<img src="assets/icon.svg" width="64" height="64" alt="">

# 🦀 RustBook — complete offline Rust library, in Rust

<p>
  <a href="https://github.com/sudu-mahaththaya/rust-book/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/sudu-mahaththaya/rust-book?color=%23ff3048"></a>
  <a href="https://github.com/sudu-mahaththaya/rust-book/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/sudu-mahaththaya/rust-book/total?color=%23ff7a3d"></a>
  <a href="LICENSE-MIT"><img alt="License: MIT OR Apache-2.0" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue"></a>
  <img alt="Rust" src="https://img.shields.io/badge/rust-egui%200.37-orange">
  <img alt="Platform: Linux" src="https://img.shields.io/badge/platform-Linux-lightgrey">
</p>


A **native Linux app written entirely in Rust** (egui/eframe) with the
**"Editorial Dark"** UI from the Stitch mocks in [`design/`](design/README.md):
deep plum-void surfaces `#141219`, warm ember accent `#F36149`, amber/cyan
category accents, Albert Sans / Inter Tight / Spline Sans Mono type, a slim
280px chapter sidebar, pill buttons, and a **player-style bottom bar** — here
the "player" plays your reading like karaoke).

The complete Rust documentation lives on this machine — **no network needed**:

- **Converted books** (`library/src-books` clones → `library/html` mdBook builds):
  The Rust Programming Language (111 pp), Rust by Example (197), Reference (120),
  Nomicon (62), Edition Guide (54), Embedded Rust Book (44)
- **Full rustup docs, linked live** from your toolchain (always matches your
  `rustc`): std, core, alloc, proc_macro, Cargo Book, rustc Book, Error Code
  Index, Unstable Book, Style Guide, Clippy, rustdoc Book


**Contents:** [Install](#install-easy-native) · [How reading works](#focus-reading--one-simple-method) · [Features](#features) · [Updating](#updating) · [Troubleshooting](#troubleshooting) · [Updating the library](#update-the-library) · [Project layout](#layout) · [Contributing](CONTRIBUTING.md) · [Changelog](CHANGELOG.md)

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

`--with-data` is a one-time download (two AI voices, 225 MB, + book sources),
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
| � 🔊 Voice / `V` | **Human-like AI narration** (tiny on-device neural voice models — Ryan ♂ / Lily ♀ — bundled in `tts/`, no network): a narrator reads aloud sentence by sentence while the lit word tracks the voice — listen + watch together. Next sentence is pre-generated so playback never stalls. Code blocks are skipped, not read aloud |
| `←` / `→` | Move the lit word (hold to repeat, `Shift` = ×10) |
| `↑` / `↓` | Jump a paragraph |
| **Scroll** (wheel / trackpad / scrollbar) | The lit word **follows you** — it re-lights on the first word at the focus line (38% of screen). Scrolling moves the word, never the other way |
| Click any word | It becomes the lit word (links open) |
| `F` / ◎ | Toggle the distance dimming |
| `A+` / `A−` | Text size |
| `Ctrl+K` or `/` | Search (chapters + full text of all converted books)
| `[` / `]` | Previous / next chapter |
| `Space` (Home) | Resume last page |
| `F11` / ⛶ | Focus (zen) mode — fullscreen, text only | |
| `Ctrl+D` / ☆ | Bookmark page |
| `Esc` | Stop + undim |

Bottom bar: ⏮ ◀ **▶** ▶ ⏭ transport, clickable progress hairline, WPM slider
(also sets voice speed), voice picker (Ryan ♂ / Lily ♀ / Mika 🌸 AI voices), Voice toggle, ◎ focus, A−/A+. Position per page, WPM, font, theme and bookmarks persist in
`~/.config/rust-book/state.json`; reopening resumes your last page and word.

Home screen is a ytm-style card grid of all 23 books; the sidebar is the full
chapter tree. Dark by default, ☀/☾ toggle in the top bar.

## Features

- 📚 **Complete & offline** — 23 books / 1,600+ chapters (TRPL, Rust by Example, Reference, Nomicon, Edition Guide, Embedded + rustup std/core/cargo docs linked live from your toolchain). No network after install.
- 🧘 **Focus mode** — `F11` for true fullscreen: only the text, dimmed surroundings, narrower column. Progress (page + word) is saved continuously and on close.
- ♪ **Soft click sounds** — gentle ticks as the focus word moves, a soft thock between paragraphs;
  no counters, no gamification — just calm, satisfying sound (toggle in the top bar)
- 🎵 **Calm background music** — a soft generated ambient pad loop that pauses under narration, on/off in the top bar
- 🌿 **Breath breaks** — a real pause before each new paragraph and a gentle eyes-rest reminder every 12 minutes
- 🎯 **Moving word focus** — one lit word on the focus line; scrolling, arrow keys, clicking a word, or pressing play all move the read position together. Distant text dims so your eyes stay on the now-word.
- 🎧 **Human-like AI narration** — two tiny on-device neural voices — Ryan ♂ warm male ⭐ and Lily ♀ clear female — read sentence-by-sentence, synced word-by-word to the lit word. No cloud, no robotic TTS — several × real-time on CPU.
- 🔎 **Search everywhere** — chapter titles + full text of all converted books (`Ctrl+K`); bookmarks (`Ctrl+D`); resumes last page/word.
- 🪟 **Glass UI** — translucent panels over a slow-drifting *liquid* background (crimson/violet/ember blobs on 20–40s cycles, alpha-capped so the text column stays calm; 🌊 toggles it), Editorial Dark design language; dark/light; native ~9 MB egui binary, no Electron/Python runtime.
- ⚙ **Settings screen** (`Ctrl+,`) — Editorial Dark / Obsidian Contrast / Warm Paper themes, moving-word highlight style (ember pill / underline / soft tint), font size + column measure, voice & speed defaults, rustup path + re-index, clear-progress reset; everything persists locally.

Command line:

```sh
rust-book --version        # print version
rust-book --help           # usage
rust-book chapter.html     # open a specific page at startup
rust-book --update         # download + install the latest release
```

## Update the library

```sh
git -C library/src-books/book pull     # any book, then:
python3 build_library.py               # rebuild HTML + index (build tooling only)
rustup update                           # rustup docs follow automatically (live link)
```

Requires: `rustc` + `rust-docs` component, `mdbook` (`cargo install mdbook`)
for rebuilding books, and on Linux: Wayland/X11 + OpenGL (eframe glow backend).

## Updating

RustBook can update itself — three easy ways:

1. **In the app**: click the ⬆ button in the top bar (or *Update now* in the Home
   banner when a new version is available). RustBook checks in the background on
   startup; set `RUSTBOOK_NO_UPDATE_CHECK=1` to turn that off. The app's reading
   and narration stay fully offline — only this check uses the network.
2. **Terminal**: `rust-book --update`
3. **Re-run the installer**: the curl one-liner, or `git pull && ./install.sh` from a checkout.

## Troubleshooting

**Installer fails with `curl: (23) Failure writing output`** — your `/tmp` is
likely full or quota-limited (tmpfs `usrquota`). Current installers stage
under `~/.cache/rust-book`; if you still hit it, free `/tmp` space or set
`TMPDIR=$HOME/.cache` and retry.

**Clicking a book/chapter does nothing** — fixed in v1.0.2 (stale absolute
book paths from the temp build workspace are now rebased automatically).
Update with the curl one-liner or `git pull && ./install.sh --no-build`.

**No voice / silent narration** — AI voice models live in
`~/.local/share/rust-book/tts/voice/`; re-run `bash scripts/fetch-data.sh
~/.local/share/rust-book`. Check playback with `paplay` available.

**std docs missing** — install the component: `rustup component add rust-docs`.

**Wrong data directory picked up** — set `RUSTBOOK_HOME=/path/to/data` (the dir
containing `library/` and `tts/`).

## Layout

```
src/main.rs          the whole app (Rust): UI, HTML parser, focus engine, on-device AI voice worker (Piper VITS models)
design/              Stitch UI source mocks (library/reader/settings HTML + token sheet) this UI implements
assets/fonts/        bundled Albert Sans / Inter Tight / Spline Sans Mono (OFL)
tts/                 bundled offline Piper binary + voices (gitignored):
                       en_US-ryan-high ⭐ default male — warmest, most human (~120 MB)
                       en_US-ljspeech-high — Lily, top female voice (~110 MB); the two narrators auto-fall-back to each other
Cargo.toml           eframe/egui 0.37 + serde — same stack family as ytm-rs
build_library.py     mdbook build + index.json/texts.json generation
app/focus.js|css     optional: same focus reader injected into HTML for browser use
library/src-books/   cloned book sources (gitignored)
library/html/        built books (gitignored)
rust-book            launcher script
```
