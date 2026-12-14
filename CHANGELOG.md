# Changelog

All notable changes to RustBook are documented here.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versioning follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.0.15] — 2026-12-14

Automated releases + packaging fix. No app behavior changes.

### Fixed
- 📦 `PKGBUILD` pkgver now matches the versioned tag (1.0.15), so the
  AUR-style package builds the right release

### Changed
- 🤖 Releases are now published by `.github/workflows/release.yml`:
  push a `v*` tag and CI builds, packages, and creates the GitHub
  release. (Verified end-to-end with this release.)

## [1.0.14] — 2026-12-14

Stitch "Editorial Dark" redesign of the whole shell (source mocks in `design/`).

### Added
- ⚙ **Settings screen** (`Ctrl+,` or the top-bar gear, from the Stitch
  Settings mock): theme cards (Editorial Dark / Obsidian Contrast /
  Warm Paper), moving-word highlight styles (Ember pill / Underline /
  Soft tint, with live preview), reader font size + column measure
  (Narrow 65ch / Wide 80ch), default speed, narrator voice picker,
  pause-on-code beat, ambience toggles, rustup docs path + re-index,
  and a two-step Clear-progress reset. All choices persist in `state.json`
- 🎨 **Category-coded library cards**: rustdoc APIs in cyan, Nomicon /
  Edition Guide / Embedded / Cargo in amber, core books in ember — with
  per-book progress bars ("111 pages · 25% read · In progress")
- 📖 **Reader chapter footer**: ← previous / next → chapter links under
  the text, plus a mono progress + "Save chapter" row at the top
- 🔀 **"Show local rustup duplicates"** toggle on Library (duplicates
  hidden by default, as in the mock)

### Changed
- 🎨 Editorial Dark palette everywhere (plum-void `#141219`, ember
  `#F36149`, peach `#FFB4A6`), bundled Albert Sans / Inter Tight /
  Spline Sans Mono type, 280px sidebar, flat top chrome with Library/Read
  pills and a version chip, Stitch-order player transport
  (chapter · paragraph · word · play · word · paragraph · chapter)
- 📐 **Responsive-first layout**: fluid library grid (252px minimum
  cards, tiered gaps/padding), measured card text that truncates safely,
  adaptive sidebar/topbar/player chrome, 600×480 minimum window
- ✨ **2027-trends pass**: machine-readable `DESIGN.md`, glass kept to
  floating controls only, hover motion as feedback, designed empty
  states, Reduce Motion setting, undoable progress resets, and an
  About & contact row in Settings. Website restyled to Editorial Dark
  with fresh screenshots

## [1.0.13] — 2026-12-13

Instant voice seeks and a shortcut help panel.

### Added
- ⌨ **Shortcut help** (`?` key or the ? top-bar button): every key listed
  in one centered panel; Esc layered so it closes help first, then pauses,
  exits zen, and returns to the library

### Changed
- 🎧 **Persistent voice process**: the AI model now loads once and stays
  warm — sentence hops, paragraph jumps and chapter changes synthesize
  immediately instead of reloading the 116 MB model every sentence
  (verified: one Piper process per session instead of one per sentence).
  Long-running play was already gapless via prefetch and stays that way

## [1.0.12] — 2026-12-13

Speed pass: verified with benchmarks, the reader is now much cheaper per frame.

### Changed
- ⚡ **Reader virtualization**: only paragraphs near the screen build their
  text layout; off-screen blocks reuse exact cached heights. Benchmark
  (whole-Rust-Book page, 4,726 blocks / 196,615 words): ~9.1 ms → ~0.7 ms
  of layout work per frame; opening that page went 913 ms → 650 ms
- 🔎 **Search**: the lowercased corpus is built once (was re-lowercasing
  3.7 MB and cloning the whole text map on every search)
- 💾 State saving skips identical writes; the liquid background stops
  repainting while the window is unfocused (less battery)
- Chapter opening is ~40 ms even for the entire book in one page
  (visible with `RUSTBOOK_DEBUG=1`)

## [1.0.11] — 2026-12-13

Just two voices, the best of each — simpler and lighter.

### Changed
- 🎧 **Two narrators only**: Ryan ♂ (top male ⭐) and Lily ♀ (top female).
  Lessac and Mika models removed — downloads drop by 136 MB (voices are
  now 225 MB) and the picker is a simple two-way choice
- ▶ First run now starts with narration on (Ryan): press play and hear
  the book immediately; toggle Voice off any time (remembered)
- Voice synthesis fallbacks chain Ryan ↔ Lily so a crash in one model
  can never stall reading

### Removed
- Lessac ♀ and Mika 🌸 voice models (existing installs: delete their
  files from the data dir to reclaim 136 MB; the picker ignores them anyway)

## [1.0.10] — 2026-12-13

A cute girl voice joins the narrators.

### Added
- 🌸 **Mika · cute girl · bright & sweet** — a young, bright female AI voice
  (LibriTTS speaker 100, the highest-pitched of 904 speakers we measured)
  alongside Ryan ♂ and Lily ♀. Still a tiny on-device neural model,
  fully offline. (The even cutesier Amy/HFC models crash the bundled
  Piper binary's phonemizer, so Mika is the brightest voice that runs natively.)

## [1.0.9] — 2026-12-13

Polished player bar and human-like AI voices, male & female.

### Added
- 🎧 **Lily ♀** — a second high-quality on-device AI voice (female, clear),
  alongside Ryan ♂; pick either in the player-bar voice menu. Tiny local
  neural models (VITS), fully offline — no cloud, no robotic TTS
- Voice model is remembered between sessions like everything else

### Changed
- 🎛️ **Player bar redesigned**: uniform round transport buttons with matching
  glyphs (⏮-style paragraph jumps now use the same white triangles as word
  steps), play button proportional to its neighbours, no more duplicated
  “190 190 wpm” (single speed label), emoji-free Voice/voice-picker pills,
  active toggles share one red-tinted style, and the whole bar adapts
  cleanly to narrow windows (compact buttons, slider, and font controls
  that appear on wider screens)

## [1.0.8] — 2026-12-13

Calm sound and real rest — the cheer counters are gone.

### Added
- ♪ **Soft click sounds** — gentle synthesized ticks as the focus word advances,
  a soft thock at paragraph jumps and a quiet whoosh between chapters.
  Synthesized on your machine, no audio files shipped; toggle in the top bar
  (`RUSTBOOK_SFX=0` disables)
- 🎵 **Calm background music** — a generated 48-second ambient pad loop
  (Am9 – Fmaj9 – Cmaj9 – Gadd9) at low volume that fits reading; it pauses
  automatically under narration and resumes after. Toggle 🎵 in the top bar
- 🌿 **Breath breaks** — a real silent pause before each new paragraph while
  speed-reading, extra silence between paragraphs in narration, and a gentle
  "look away and breathe" reminder after 12 minutes of continuous reading

### Removed
- Daily word goal, day streaks, milestone cheers and the chapter-complete
  toast — no more gamified pressure; sound and rest instead

## [1.0.7] — 2026-12-13

Living liquid background — magic, but never in the way of reading.

### Added
- 🌊 **Liquid glass background**: three deep-toned blobs (crimson, violet, ember)
  drift on slow 20–40s cycles behind the glass panels, with a subtle per-ring
  shimmer — the app feels alive, like a video backdrop
- Readability is protected by design: alphas are capped low, blobs hug the
  corners/edges, and the center text column always sits on near-flat background;
  in focus (zen) mode the effect dims to 55%
- 🌊 top-bar toggle (persisted; `RUSTBOOK_LIQUID=0` disables) for a fully static UI

## [1.0.6] — 2026-12-13

Focus (zen) mode, progress saving, and reading cheer.

### Added
- 🧘 **Focus mode** (`F11`, ⛶ button, or `RUSTBOOK_ZEN=1`): true fullscreen with
  only the text — sidebar, top bar and player hidden, narrower column, surroundings
  dimmed. `Esc`/`F11` exits and restores your previous dim setting. The preference
  itself is remembered between sessions.
- 💾 **Progress always saved**: per-page word + baked-in periodic saves, and now also
  on window close.
- 📖 **Reading cheer**: daily word goal (1,000) with progress bar, 🔥 day streak,
  milestone toasts (100 → 2,000 words), and a 🎉 toast when you finish a chapter.
  Words are counted as the lit word advances (play, arrows, scrolling).

## [1.0.5] — 2026-12-13

Easy self-update + speed & polish.

### Added
- **In-app updater**: background check on startup (disable with `RUSTBOOK_NO_UPDATE_CHECK=1`);
  top-bar ⬆ button shows state (check / ✓ up to date / ⬆ vX.Y.Z available / ↻ Restart),
  Home banner offers one-click **Update now** (download → verify → replace → restart)
- Terminal updater: `rust-book --update`
- Toast notifications (update results, bookmark add/remove, voice change)
- Reader progress hairline with glowing head dot; player bar now glass with soft shadow

### Performance
- Full-text search results are cached per query (only recomputed when the query changes)
- Chapter navigation no longer clones the whole book index

### Fixed
- Unit tests added for version comparison and release-response parsing

## [1.0.4] — 2026-12-13

UI/UX improvements — easier, livelier, less boring.

### Added
- Home hero actions: **Continue** (resumes last page *and* word), **Start reading**, and 🎲 **Surprise me** (random chapter)
- Library filter chips on Home: All books / 📖 Books / 🦀 rustdoc / ★ Saved (books containing a bookmark)
- Reader progress meta line (`42% · ~6 min left · word 1,234 of 4,045`) and a % label in the player bar
- Chapter navigation: `[` / `]` keys and « » buttons in the player bar
- `/` focuses search (like Ctrl+K); `Space` on Home resumes reading
- Per-page word positions now persist across sessions (resume mid-chapter)
- Pulsing glow on the lit word while playing/narrating

### Changed
- `Esc` is now layered: pause → undim → back to Library

## [1.0.3] — 2026-12-13

Professionalization pass.

### Added
- CLI: `rust-book --version`, `--help`, and an optional positional page argument (`rust-book chapter.html`)
- App version shown in the sidebar brand block
- Unit tests for library path resolution (`cargo test`)
- GitHub issue/PR templates, Dependabot config, CONTRIBUTING/SECURITY docs

### Fixed
- Removed all compiler warnings (deprecated egui Id API, unused variables)

## [1.0.2] — 2026-12-13

### Fixed
- **Book clicks appeared to do nothing after a curl install.** `index.json`
  stored absolute paths of the temporary clone-build workspace, which is
  deleted after install. The app now rebases stale absolute book roots onto
  the installed library, and new builds write relative roots.
  No data re-download is needed for existing installs.

## [1.0.1] — 2026-12-13

### Added
- Glassmorphism UI refresh: translucent panels, soft shadows, ambient glow,
  glass home cards, sidebar brand block, redesigned gradient icon
- One-line curl installer (`install-curl.sh`); `install.sh` also works from
  the release tarball
- `fetch-data.sh` works without a checkout (clones a build workspace)
- GitHub Pages site (`docs/`)

### Fixed
- Installer stages downloads under `~/.cache/rust-book` instead of `/tmp`
  (tmpfs per-user quotas can reject writes there)

## [1.0.0] — 2026-12-13

First release.

### Added
- Complete offline Rust library (6 mdBooks + rustup docs, 23 books, 1,600+ chapters)
- Moving word-focus reading (scroll/arrows/click play drive one lit word)
- Offline Piper narration (Ryan ⭐ high / Lessac) synced word-by-word
- Native egui app in the ytm-rs design language, `install.sh`, PKGBUILD, release tarball
