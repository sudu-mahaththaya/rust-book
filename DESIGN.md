# RustBook design system (machine-readable)

Plain-text source of truth for humans *and* coding agents. Tokens below are
implemented in `src/main.rs` (search the names). Stitch source mocks:
`design/stitch-modern-rust-book-ui/`.

## Principles

1. **Solid surfaces for reading, glass only for floating UI.** Text columns,
   sidebar, top chrome and the player bar are flat solid. Translucency
   (`glass_fill`) is reserved for the floating toast. Legibility test: if a
   label disappears over the liquid background, the effect is wrong.
2. **Motion is feedback, not decoration.** Highlights pulse only while
   playing; cards lift on hover; everything else is instant (100ms feel).
   *Reduce Motion* (Settings) disables liquid drift and the focus pulse.
3. **Responsive by formula, not breakpoints.** Columns, padding and chrome
   widths are computed from the actual viewport width (see Rules). Minimum
   window is 600×480 so layouts never collapse below usable.
4. **Every control is nameable.** Icon-only buttons carry a tooltip label;
   text is sentence case; destructive actions are two-step or undoable.

## Color tokens

```yaml
themes:
  editorial-dark:        # default
    bg: "#141219"
    surface-lowest: "#0F0D14"   # top chrome, sidebar
    surface-low: "#1D1A22"      # cards
    surface: "#211E26"
    surface-high: "#2B2930"     # hover, active pills
    surface-highest: "#36333B"  # progress tracks
    outline-variant: "#59413D"  # hairlines, at 30–60% alpha
    text: "#E6E0EB"
    text-dim: "#BCA8A0"         # warm muted secondary
    text-faint: "#A88A84"
    accent: "#F36149"           # ember (primary-container)
    accent-soft: "#FFB4A6"      # peach (links, lit word)
    on-accent: "#3D0200"
    amber: "#FFB95F"            # Nomicon / Edition / Embedded / Cargo
    cyan: "#6CD5EC"             # rustdoc APIs + inline code
  obsidian-contrast:
    bg: "#050508"
    accent: "#FFB95F"           # amber focus
    text: "#FFFFFF"
  warm-paper:             # light
    bg: "#F4EFE7"
    surface: "#EBE3D6"
    text: "#322F37"
    accent: "#AF301D"
  error-container: "#93000A"
```

## Typography (bundled in `assets/fonts/`, OFL)

```yaml
display:   { family: "Albert Sans",       size: 40px, weight: 600 }  # 30px when column < 560px
headline:  { family: "Albert Sans",       size: 32px }
body:      { family: "Inter Tight",       size: 18px, line-height: 30px }  # reader prose, user-adjustable 14–30px
label:     { family: "Inter Tight",       size: 12–14px }
code/mono: { family: "Spline Sans Mono",  size: 12–14px }  # meta lines, counters, paths — always tabular
```

## Spacing & shape

```yaml
radius:
  card: 12px
  control: 8px
  pill: 9999px
spacing:
  page-padding-per-side: "12px <560w · 24px <900w · 32px wider"   # page_padding()
  grid-gap: "12px <560w · 16px <900w · 20px wider"
  card-padding: "16px (12px when card < 300px wide)"
  section-rhythm: "hero 32/20 top · 24 after · 16 to chips · 20 to grid · 32 bottom"
content:
  library-max: 1120px
  settings-max: 880px
  reader-measure: "700px narrow (65ch) · 880px wide (80ch) · 680px zen, minus side padding"
```

## Responsive rules (all computed from viewport width)

| Element | Rule |
|---|---|
| Library grid | `cols = clamp(floor((page_w + gap) / (252 + gap)), 1, 3)` — cards never below 252px |
| Card text | title/blurb truncated to 2 lines (`fit_lines`); blurb flows below measured title height |
| Hero actions | side-by-side when `page_w > 880`, stacked right-aligned below |
| Filters | duplicates toggle on same row ≥640px page width, own row below |
| Sidebar | 280px ≥800w · 240px ≥620w · 200px below |
| Topbar | search width = `clamp(window − reserve, 150, 380)` (reserve 650, 790 in Reader); ambience icons hidden ≤880w |
| Player bar | padding 16px, 8px under 700px; transport buttons shrink under 760px available |
| Reader | padding 16px/side, 12px under 560px; meta line shortens under 400px column |
| Settings | column = viewport − tiered padding, max 880px; theme cards 3-up ≥720px, 2-up ≥460px, stacked below |
| Window | minimum 600×480 (`with_min_inner_size`) |

## Components

- **Card (book)**: surface-low fill, 1px outline-variant at 45%, category
  tint tile (accent at 15% fill / 35% border), footer divider anchored to
  card bottom, progress hairline only when started. Hover: surface fill +
  accent border at 60% + soft lifted shadow.
- **Pills**: active = accent fill + on-accent text; inactive = surface-high
  (dark) with outline-variant stroke. Radius full.
- **Moving-word highlight**: `pill` (ember fill, white word) · `underline`
  (2px accent underline + 14% tint) · `tint` (22% accent wash). Pulse only
  while playing and only when Reduce Motion is off.
- **Glass**: floating toast only. Never behind body text.
- **Destructive actions**: two-step confirm (Clear progress → Confirm
  clear?) with an **Undo** banner afterwards. Never one-click.

## Accessibility & agent-readiness checklist

- Every icon-only button has an `on_hover_text` label (name + shortcut).
- Keyboard: full shortcut map in the `?` help panel; Settings on `Ctrl+,`.
- Contrast: text tokens above pass on their surfaces; Obsidian theme is the
  maximum-contrast option; font size scales 14–30px.
- Reduce Motion setting stops liquid drift and focus pulse.
- Empty states are designed panels with a next action, not bare text.
- Settings changes toast plain-language confirmations ("Theme: …",
  "Reading progress cleared — Undo available").
