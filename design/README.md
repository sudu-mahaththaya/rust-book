# RustBook UI design source (Stitch export)

`stitch-modern-rust-book-ui/` is the Stitch export this branch implements:
`library.html`, `reader.html`, `settings.html`, and the `design_system.md`
("RustBook Editorial Dark") token sheet.

How the web mock maps onto the native egui app (`src/main.rs`):

| Stitch screen | egui screen |
|---|---|
| Library (hero + filter chips + book grid) | `Screen::Home` (`App::home`) |
| Reader (chapter tree + prose + player bar) | `Screen::Reader` (`App::reader`, `App::player_bar`) |
| Settings & Theme Preferences | `Screen::Settings` (`App::settings`, ⚙ button / `Ctrl+,`) |

Palette, type scale, spacing, radii and motion tokens live at the top of
`src/main.rs` and in `apply_visuals`. The three Stitch families
(Albert Sans, Inter Tight, Spline Sans Mono) are bundled in `assets/fonts/`
(OFL, see the `LICENSE-*.txt` files there) and registered at startup.
Material Symbols glyphs from the mock have no egui equivalent, so icons
become text glyphs (▶ ← → ★ …) or category-tinted initial tiles on cards.
