---
name: "RustBook Editorial Dark"
description: "A calm, high-contrast dark design system for offline Rust documentation and speed-reading focus."
---

## Overview

RustBook Editorial Dark is built for long-form technical reading, rapid chapter navigation, and audio-assisted focus sessions. The interface pairs a deep plum-void canvas with a warm Rust-ember focal glow on the library home, dropping abruptly to flat, distraction-free dark surfaces in the chapter tree and reading pane. Every surface prioritizes typographic clarity, crisp inline code legibility, and low-glare contrast.

## Colors

A deep near-black void (`#141219` / `#0F0D14`) anchors the reading environment so light text never halates. Warm Rust ember (`#F36149` / `#FFB4A6`) marks active reading states, primary actions, and the moving-word focus highlight, while warm amber (`#FFB95F`) and cool cyan-teal (`#6CD5EC`) differentiate book categories and syntax accents without visual noise.

```yaml
colors:
  primary: "#FFB4A6"
  on-primary: "#660700"
  primary-container: "#F36149"
  on-primary-container: "#3D0200"
  secondary: "#FFB95F"
  on-secondary: "#472A00"
  secondary-container: "#EE9800"
  on-secondary-container: "#5B3800"
  tertiary: "#6CD5EC"
  on-tertiary: "#00363F"
  tertiary-container: "#289EB4"
  on-tertiary-container: "#001E24"
  error: "#FFB4AB"
  on-error: "#690005"
  error-container: "#93000A"
  on-error-container: "#FFDAD6"
  background: "#141219"
  on-background: "#E6E0EB"
  surface: "#141219"
  surface-dim: "#141219"
  surface-bright: "#3B3840"
  surface-container-lowest: "#0F0D14"
  surface-container-low: "#1D1A22"
  surface-container: "#211E26"
  surface-container-high: "#2B2930"
  surface-container-highest: "#36333B"
  on-surface: "#E6E0EB"
  surface-variant: "#59413D"
  on-surface-variant: "#E1BFB9"
  outline: "#A88A84"
  outline-variant: "#59413D"
  inverse-surface: "#E6E0EB"
  inverse-on-surface: "#322F37"
  inverse-primary: "#AF301D"
```

## Typography

**Albert Sans** gives book titles, chapter headings, and hero statements geometric clarity. **Inter Tight** handles UI controls, sidebar trees, and long-form prose with compact, legible proportions. **Spline Sans Mono** renders inline Rust code, `Cargo.toml` snippets, WPM counters, and keyboard shortcuts (`Ctrl+K`) with crisp `tabular-nums` alignment.

```yaml
typography:
  display-lg:
    fontFamily: "Albert Sans"
    fontSize: 40px
    fontWeight: 600
    lineHeight: 46px
    letterSpacing: -0.75px
  display-lg-mobile:
    fontFamily: "Albert Sans"
    fontSize: 28px
    fontWeight: 600
    lineHeight: 34px
    letterSpacing: -0.5px
  headline-lg:
    fontFamily: "Albert Sans"
    fontSize: 32px
    fontWeight: 600
    lineHeight: 38px
    letterSpacing: -0.5px
  headline-md:
    fontFamily: "Albert Sans"
    fontSize: 22px
    fontWeight: 600
    lineHeight: 28px
    letterSpacing: -0.25px
  title-md:
    fontFamily: "Albert Sans"
    fontSize: 16px
    fontWeight: 600
    lineHeight: 22px
    letterSpacing: -0.1px
  body-lg:
    fontFamily: "Inter Tight"
    fontSize: 18px
    fontWeight: 400
    lineHeight: 30px
    letterSpacing: 0px
  body-md:
    fontFamily: "Inter Tight"
    fontSize: 14px
    fontWeight: 400
    lineHeight: 20px
    letterSpacing: 0px
  body-sm:
    fontFamily: "Inter Tight"
    fontSize: 12px
    fontWeight: 400
    lineHeight: 16px
    letterSpacing: 0.1px
  label-lg:
    fontFamily: "Inter Tight"
    fontSize: 14px
    fontWeight: 500
    lineHeight: 20px
    letterSpacing: 0.1px
  label-md:
    fontFamily: "Inter Tight"
    fontSize: 12px
    fontWeight: 500
    lineHeight: 16px
    letterSpacing: 0.25px
  label-sm:
    fontFamily: "Inter Tight"
    fontSize: 11px
    fontWeight: 500
    lineHeight: 14px
    letterSpacing: 0.4px
  code-md:
    fontFamily: "Spline Sans Mono"
    fontSize: 14px
    fontWeight: 500
    lineHeight: 20px
    letterSpacing: 0px
  code-sm:
    fontFamily: "Spline Sans Mono"
    fontSize: 12px
    fontWeight: 500
    lineHeight: 16px
    letterSpacing: 0px
```

## Layout & Spacing

Desktop screens use a persistent collapsible left sidebar (`280px`) paired with a fluid main workspace. In the **Library** view, content sits inside a max-width `1120px` grid with `24px` gutters and `16px` card gaps. In the **Reader** view, body prose is constrained to a `65ch` book-measure column centered in generous negative space, with a floating or docked bottom player bar (`64px` height). Spacing follows a strict `4px` / `8px` grid.

```yaml
spacing:
  gutter-xs: 4px
  gutter-sm: 8px
  gutter-md: 16px
  gutter-lg: 24px
  gutter-xl: 32px
  section: 48px
  page-margin: 24px
```

## Elevation & Depth

Hierarchy relies on tonal surface stepping (`surface-container-lowest` `#0F0D14` for the sidebar and top chrome, `surface` `#141219` for the reading canvas, `surface-container-low` `#1D1A22` for cards, `surface-container-high` `#2B2930` for hover and active controls) paired with crisp `1px` low-contrast hairline borders (`outline-variant` at low opacity). No heavy drop shadows are used; the Library hero carries a single subtle, defocused warm-ember ambient glow behind the title.

## Shapes

Cards, sidebars, and code blocks use clean `8px` to `12px` corners. Interactive buttons, filter chips, keyboard shortcut badges, and the bottom audio player controls use full-pill (`9999px`) rounding to separate actions from rectangular content containers.

```yaml
rounded:
  sm: 4px
  DEFAULT: 8px
  md: 12px
  lg: 16px
  xl: 24px
  full: 9999px
```

## Motion & Micro-interaction

State transitions are crisp and immediate (`100ms` ease-out) so keyboard navigation, `Ctrl+K` search focus, and moving-word highlights feel responsive without distracting the reader. Sidebar collapse and focus-mode transitions use `200ms` cubic-bezier deceleration.

```yaml
motion:
  state-change:
    duration: 100ms
    delay: 0ms
    timingFunction: ease-out
  surface-enter:
    duration: 200ms
    delay: 0ms
    timingFunction: cubic-bezier(0.2, 0, 0, 1)
  surface-exit:
    duration: 150ms
    delay: 0ms
    timingFunction: cubic-bezier(0.3, 0, 1, 1)
```

## Voice & Content Strategy

- **Tone**: Direct, technical, and calm—never promotional or chatty.
- **Capitalisation**: Sentence case for UI labels, filter pills, and status indicators; title case for official Rust book titles.
- **Terminology**: Use "Books", "rustdoc", "Saved", "Focus mode", and "wpm" consistently.
- **Numbers**: Use `tabular-nums` for page counts (`111 pages`), reading progress (`4% · ~16 min left`), and speed (`95 wpm`).

## Components

Component implementations live as individual HTML sticker sheet files in
`components/`. Each file contains the canonical, styled HTML components with
`<!-- COMPONENT: name -->` comment markers. Read each file before use.

- **Button** → `@components/button.html` — `button-primary`, `button-icon`, `button-with-icon`
- **Card** → `@components/card.html` — `card-elevated`, `card-action`, `card-interactive`, `card-interactive-2`
- **Chip** → `@components/chip.html` — `chip-action`, `chip-input`, `chip-with-icon`
- **Searchbar** → `@components/searchbar.html` — `searchbar-standard`, `searchbar-with-suggestions`
- **Typography** → `@components/typography.html` — `typography-display`, `typography-body`, `typography-label`
