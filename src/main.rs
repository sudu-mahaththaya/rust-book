//! RustBook — complete offline Rust library in one native Rust binary.
//! UI language borrowed from ytm-rs: near-black plum surfaces, glassy rounded
//! widgets, slim sidebar, pill buttons and a player-style bottom bar — here the
//! "player" is your reading: play advances the focus word like lyrics karaoke.
//!
//! Focus method (minimal on purpose): exactly one word is lit at a time.
//!  • ←/→ move it, ↑/↓ jump paragraphs, Space plays it forward at your WPM.
//!  • Scroll (wheel/trackpad/bar): the lit word follows the focus line at 38%
//!    of the screen — scrolling moves the word, never the other way round.
//!  • Play/arrows pin the word to that line so your eyes never move.

use std::collections::HashMap;
use std::io::Write as _;
use std::process::{Child, Command, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui::epaint::text::LayoutJob;
use egui::{
    Align, Color32, CornerRadius, FontFamily, FontId, Frame, Key, Rect, RichText,
    ScrollArea, Sense, Stroke, TextFormat, Vec2,
};
use serde::{Deserialize, Serialize};

// ---- "RustBook Editorial Dark" design tokens (Stitch export; see design/) ----
// Deep plum-void surfaces stepped tonally, warm Rust-ember accent, amber for
// the secondary (unsafe/guide/tooling) category, cyan-teal for rustdoc APIs.
const BG: Color32 = Color32::from_rgb(20, 18, 25); // #141219 surface
const SURFACE_LOWEST: Color32 = Color32::from_rgb(15, 13, 20); // #0F0D14 chrome/sidebar
const SURFACE: Color32 = Color32::from_rgb(29, 26, 34); // #1D1A22 container-low (cards)
const SURFACE_CONTAINER: Color32 = Color32::from_rgb(33, 30, 38); // #211E26
const SURFACE_HIGH: Color32 = Color32::from_rgb(43, 41, 48); // #2B2930 hover/active
const SURFACE_HIGHEST: Color32 = Color32::from_rgb(54, 51, 59); // #36333B tracks
const OUTLINE_VAR: Color32 = Color32::from_rgb(89, 65, 61); // #59413D hairlines
const TEXT: Color32 = Color32::from_rgb(230, 224, 235); // #E6E0EB on-surface
const TEXT_DIM: Color32 = Color32::from_rgb(188, 168, 160); // warm muted secondary text
const TEXT_FAINT: Color32 = Color32::from_rgb(168, 138, 132); // #A88A84 outline
const EMBER: Color32 = Color32::from_rgb(243, 97, 73); // #F36149 primary-container
const RED: Color32 = EMBER; // accent name kept for the older call sites
const RED_SOFT: Color32 = Color32::from_rgb(255, 180, 166); // #FFB4A6 primary (links, lit text)
const ON_EMBER: Color32 = Color32::from_rgb(61, 2, 0); // #3D0200 on-primary-container
const AMBER: Color32 = Color32::from_rgb(255, 185, 95); // #FFB95F secondary
const CYAN: Color32 = Color32::from_rgb(108, 213, 236); // #6CD5EC tertiary
const ERROR_C: Color32 = Color32::from_rgb(147, 0, 10); // #93000A error-container
// Warm Paper (light theme): daylight sepia-paper instead of cold white.
const BG_L: Color32 = Color32::from_rgb(244, 239, 231);
const TEXT_L: Color32 = Color32::from_rgb(50, 47, 55); // #322F37 inverse-on-surface
const DIM_L: Color32 = Color32::from_rgb(99, 90, 85);
const FAINT_L: Color32 = Color32::from_rgb(144, 132, 124);
const SURFACE_L: Color32 = Color32::from_rgb(235, 227, 214);
const EMBER_L: Color32 = Color32::from_rgb(175, 48, 29); // #AF301D inverse-primary

/// Reading-surface themes from the Settings screen. Editorial Dark is the
/// default; Obsidian Contrast is a blacker/amber variant; Warm Paper is light.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Theme {
    EditorialDark,
    Obsidian,
    WarmPaper,
}
impl Theme {
    fn is_dark(self) -> bool {
        !matches!(self, Theme::WarmPaper)
    }
    fn label(self) -> &'static str {
        match self {
            Theme::EditorialDark => "Editorial Dark",
            Theme::Obsidian => "Obsidian Contrast",
            Theme::WarmPaper => "Warm Paper",
        }
    }
    fn desc(self) -> &'static str {
        match self {
            Theme::EditorialDark => "Deep plum-void & warm ember",
            Theme::Obsidian => "Crisp ink with amber focus",
            Theme::WarmPaper => "Daylight sepia-paper mode",
        }
    }
    fn key(self) -> &'static str {
        match self {
            Theme::EditorialDark => "editorial",
            Theme::Obsidian => "obsidian",
            Theme::WarmPaper => "paper",
        }
    }
    fn from_key(s: &str) -> Option<Self> {
        match s {
            "editorial" => Some(Theme::EditorialDark),
            "obsidian" => Some(Theme::Obsidian),
            "paper" => Some(Theme::WarmPaper),
            _ => None,
        }
    }
    fn bg(self) -> Color32 {
        match self {
            Theme::EditorialDark => BG,
            Theme::Obsidian => Color32::from_rgb(5, 5, 8),
            Theme::WarmPaper => BG_L,
        }
    }
    fn lowest(self) -> Color32 {
        match self {
            Theme::EditorialDark => SURFACE_LOWEST,
            Theme::Obsidian => Color32::from_rgb(0, 0, 0),
            Theme::WarmPaper => Color32::from_rgb(238, 231, 217),
        }
    }
    fn accent(self) -> Color32 {
        match self {
            Theme::EditorialDark => EMBER,
            Theme::Obsidian => AMBER,
            Theme::WarmPaper => EMBER_L,
        }
    }
}

/// Moving-word highlight styles (Settings → Moving-Word Highlight).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Highlight {
    Pill,
    Underline,
    Tint,
}
impl Highlight {
    fn key(self) -> &'static str {
        match self {
            Highlight::Pill => "pill",
            Highlight::Underline => "underline",
            Highlight::Tint => "tint",
        }
    }
    fn from_key(s: &str) -> Option<Self> {
        match s {
            "pill" => Some(Highlight::Pill),
            "underline" => Some(Highlight::Underline),
            "tint" => Some(Highlight::Tint),
            _ => None,
        }
    }
}

/// Reader column measure: Narrow ≈ 65ch, Wide ≈ 80ch.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Measure {
    Narrow,
    Wide,
}
impl Measure {
    fn width(self) -> f32 {
        match self {
            Measure::Narrow => 700.0,
            Measure::Wide => 880.0,
        }
    }
    fn key(self) -> &'static str {
        match self {
            Measure::Narrow => "narrow",
            Measure::Wide => "wide",
        }
    }
    fn from_key(s: &str) -> Option<Self> {
        match s {
            "narrow" => Some(Measure::Narrow),
            "wide" => Some(Measure::Wide),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------- library index
#[derive(Deserialize)]
struct Index {
    books: Vec<Book>,
}
#[derive(Deserialize, Clone)]
struct Book {
    id: String,
    title: String,
    #[serde(default)]
    blurb: String,
    #[serde(default)]
    kind: String,
    root: PathBuf,
    #[serde(default)]
    entry: String,
    #[serde(default)]
    chapters: Vec<Chapter>,
}
#[derive(Deserialize, Clone)]
struct Chapter {
    title: String,
    path: String,
}

#[derive(Serialize, Deserialize, Clone)]
struct Bookmark {
    title: String,
    path: PathBuf,
}
#[derive(Serialize, Deserialize, Default)]
struct State {
    #[serde(default)]
    last_path: Option<PathBuf>,
    #[serde(default)]
    last_title: Option<String>,
    #[serde(default)]
    positions: Vec<(PathBuf, usize)>,
    #[serde(default)]
    zen: Option<bool>,
    #[serde(default)]
    music: Option<bool>,
    #[serde(default)]
    sfx: Option<bool>,
    #[serde(default)]
    liquid: Option<bool>,
    #[serde(default)]
    bookmarks: Vec<Bookmark>,
    #[serde(default)]
    dark: Option<bool>,
    #[serde(default)]
    wpm: Option<f32>,
    #[serde(default)]
    font: Option<f32>,
    #[serde(default)]
    sidebar_favs: Vec<PathBuf>,
    #[serde(default)]
    voice: Option<bool>,
    #[serde(default)]
    voice_model: Option<String>,
    #[serde(default)]
    theme: Option<String>,
    #[serde(default)]
    highlight: Option<String>,
    #[serde(default)]
    measure: Option<String>,
    #[serde(default)]
    pause_code: Option<bool>,
    #[serde(default)]
    show_rustup: Option<bool>,
    #[serde(default)]
    reduce_motion: Option<bool>,
}



/// Resolve a book root stored in index.json against the installed data root.
/// - relative ("html/book") → `<data>/library/html/book`
/// - absolute & exists → as-is (dev checkouts)
/// - absolute & missing (stale temp-build path) → rebased onto `<data>/library/html/…`
fn resolve_book_root(data_root: &std::path::Path, raw: &std::path::Path) -> PathBuf {
    if !raw.is_absolute() {
        return data_root.join("library").join(raw);
    }
    if raw.exists() {
        return raw.to_path_buf();
    }
    let comps: Vec<std::ffi::OsString> = raw.components().map(|c| c.as_os_str().to_os_string()).collect();
    if let Some(pos) = comps.iter().position(|c| c == "html") {
        let mut rebased = data_root.join("library");
        for c in &comps[pos..] { rebased.push(c); }
        return rebased;
    }
    raw.to_path_buf()
}

fn project_root() -> PathBuf {
    // 1) explicit override
    if let Ok(h) = std::env::var("RUSTBOOK_HOME") {
        let h = PathBuf::from(h);
        if h.join("library/index.json").exists() { return h; }
    }
    // 2) installed layout: $PREFIX/bin/rust-book -> $PREFIX/share/rust-book
    if let Ok(exe) = std::env::current_exe() {
        if let Some(bin_dir) = exe.parent() {
            let share = bin_dir.join("../share/rust-book");
            if share.join("library/index.json").exists() {
                if let Ok(c) = share.canonicalize() { return c; }
                return share;
            }
        }
    }
    // 3) cwd ancestors (running from a checkout)
    if let Ok(cwd) = std::env::current_dir() {
        let mut d: Option<&Path> = Some(&cwd);
        while let Some(p) = d {
            if p.join("library/index.json").exists() { return p.to_path_buf(); }
            d = p.parent();
        }
    }
    // 4) exe ancestors (dev builds: target/release/rust-book -> repo root)
    if let Ok(exe) = std::env::current_exe() {
        let mut d = exe.parent().map(|p| p.to_path_buf());
        while let Some(p) = d {
            if p.join("library/index.json").exists() { return p; }
            d = p.parent().map(|x| x.to_path_buf());
        }
    }
    // 5) compile-time manifest dir (dev fallback)
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}
fn state_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
    base.join("rust-book/state.json")
}
fn load_state() -> State {
    std::fs::read_to_string(state_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}
// ---------------------------------------------------------------- HTML -> blocks
#[derive(Clone, Copy, PartialEq)]
enum SegStyle {
    Plain,
    Bold,
    Italic,
    Code,
}
#[derive(Clone)]
struct Seg {
    text: String,
    style: SegStyle,
    link: Option<String>,
}
#[derive(Clone, Copy, PartialEq)]
enum BlockKind {
    Heading(u8),
    Para,
    List,
    Code,
    Quote,
}
#[derive(Clone)]
struct Block {
    kind: BlockKind,
    segs: Vec<Seg>,
}

fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';') else {
            out.push_str(rest);
            break;
        };
        let ent = &rest[1..end];
        let rep: Option<String> = match ent {
            "amp" => Some("&".into()),
            "lt" => Some("<".into()),
            "gt" => Some(">".into()),
            "quot" => Some("\"".into()),
            "apos" | "#39" => Some("'".into()),
            "nbsp" => Some(" ".into()),
            "rsquo" | "lsquo" => Some("’".into()),
            "ldquo" => Some("“".into()),
            "rdquo" => Some("”".into()),
            "hellip" => Some("…".into()),
            "mdash" => Some("—".into()),
            "ndash" => Some("–".into()),
            "rarr" => Some("→".into()),
            "larr" => Some("←".into()),
            "times" => Some("×".into()),
            "le" => Some("≤".into()),
            "ge" => Some("≥".into()),
            "ne" => Some("≠".into()),
            "plusmn" => Some("±".into()),
            "infin" => Some("∞".into()),
            "bull" => Some("•".into()),
            "copy" => Some("©".into()),
            _ => {
                if let Some(n) = ent.strip_prefix("#x").and_then(|h| u32::from_str_radix(h, 16).ok()) {
                    char::from_u32(n).map(|c| c.to_string())
                } else if let Some(n) = ent.strip_prefix('#').and_then(|d| d.parse::<u32>().ok()) {
                    char::from_u32(n).map(|c| c.to_string())
                } else {
                    None
                }
            }
        };
        match rep {
            Some(r) => out.push_str(&r),
            None => out.push_str(&rest[..=end]),
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

fn class_of(tag: &str) -> &str {
    if let Some(i) = tag.find("class=\"") {
        let v = &tag[i + 7..];
        let end = v.find('"').unwrap_or(v.len());
        // leak-free enough: return slice of the tag itself
        return &v[..end];
    }
    ""
}
fn href_of(tag: &str) -> Option<String> {
    let i = tag.find("href=\"")?;
    let v = &tag[i + 6..];
    Some(v[..v.find('"').unwrap_or(v.len())].to_string())
}
const SKIP_TAGS: &[&str] = &["script", "style", "noscript", "nav", "header", "footer", "aside", "form", "button", "svg", "select", "textarea"];
const SKIP_CLASS_WORDS: &[&str] = &["sidebar", "sidebar-scrollbox", "nav-chapters", "nav-wide-wrapper", "menu", "header", "footer", "toc", "playground", "toolbar", "pagination", "searchbar", "search-wrapper"];

fn strip_sections(html: &str, tag: &str) -> String {
    let mut s = html.to_string();
    loop {
        let Some(start) = s.find(&format!("<{tag}")) else { break };
        let Some(end_rel) = s[start..].find(&format!("</{tag}>")) else { break };
        let end = start + end_rel + tag.len() + 3;
        s.replace_range(start..end, " ");
    }
    s
}

fn parse_html(html_in: &str) -> Vec<Block> {
    // script/style/head contain '<' in code that would desync the tokenizer: cut them whole.
    let owned = strip_sections(html_in, "script");
    let owned = strip_sections(&owned, "style");
    let owned = strip_sections(&owned, "head");
    let owned = strip_sections(&owned, "svg");
    let html: &str = Box::leak(owned.into_boxed_str());
    let mut blocks: Vec<Block> = Vec::new();
    let mut segs: Vec<Seg> = Vec::new();
    let mut kind = BlockKind::Para;
    let mut skip_stack: Vec<String> = Vec::new();
    let is_void = |n: &str| matches!(n, "link" | "meta" | "img" | "br" | "hr" | "input" | "source" | "col" | "wbr");
    let mut bold: usize = 0;
    let mut italic: usize = 0;
    let mut code: usize = 0;
    let mut pre = false;
    let mut links: Vec<Option<String>> = Vec::new();
    let bytes = html.as_bytes();
    let mut i = 0usize;

    let flush = |blocks: &mut Vec<Block>, segs: &mut Vec<Seg>, kind: BlockKind| {
        let joined: String = segs.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" ");
        if joined.trim().is_empty() {
            segs.clear();
            return;
        }
        // merge adjacent same-style segs
        let mut merged: Vec<Seg> = Vec::new();
        for s in segs.drain(..) {
            if let Some(last) = merged.last_mut() {
                let last: &mut Seg = last;
                if last.style == s.style && last.link == s.link {
                    last.text.push(' ');
                    last.text.push_str(&s.text);
                    continue;
                }
            }
            merged.push(s);
        }
        blocks.push(Block { kind, segs: merged });
    };

    while i < bytes.len() {
        if html[i..].starts_with("<!--") {
            match html[i + 4..].find("-->") {
                Some(e) => { i += 4 + e + 3; continue; }
                None => break,
            }
        }
        if bytes[i] == b'<' {
            let Some(rel) = html[i..].find('>') else { break };
            let tag_full = &html[i + 1..i + rel];
            let closing = tag_full.starts_with('/');
            let self_close = tag_full.ends_with('/');
            let name_end = tag_full
                .trim_start_matches('/')
                .find(|c: char| c.is_whitespace() || c == '/')
                .unwrap_or(tag_full.trim_start_matches('/').len());
            let name = tag_full.trim_start_matches('/')[..name_end].to_ascii_lowercase();
            let cls = class_of(tag_full).to_ascii_lowercase();
            let class_skip = !matches!(name.as_str(), "html" | "body" | "main" | "article" | "section" | "div" if cls == "content")
                && !matches!(name.as_str(), "html" | "body" | "main" | "article")
                && cls.split_whitespace().any(|c| SKIP_CLASS_WORDS.contains(&c));
            let id_skip = tag_full.split("id=\"").nth(1).and_then(|v| v.split('"').next())
                .is_some_and(|id| id.starts_with("mdbook-") && !matches!(id, "mdbook-content" | "mdbook-body-container" | "mdbook-page-wrapper" | "mdbook-main"))
                || tag_full.contains("keyboard-shortcuts-popup");
            let is_skip = SKIP_TAGS.contains(&name.as_str()) || class_skip || id_skip;
            i += rel + 1;
            if closing {
                if !skip_stack.is_empty() {
                    if let Some(pos) = skip_stack.iter().rposition(|x| x == &name) {
                        skip_stack.truncate(pos);
                    }
                    continue;
                }
                match name.as_str() {
                    "p" | "div" | "section" | "article" | "main" | "li" | "tr" | "blockquote" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                        flush(&mut blocks, &mut segs, kind);
                        kind = BlockKind::Para;
                    }
                    "pre" => {
                        flush(&mut blocks, &mut segs, BlockKind::Code);
                        pre = false;
                        kind = BlockKind::Para;
                    }
                    "strong" | "b" => bold = bold.saturating_sub(1),
                    "em" | "i" => italic = italic.saturating_sub(1),
                    "code" if !pre => code = code.saturating_sub(1),
                    "a" => {
                        links.pop();
                    }
                    "ul" | "ol" | "table" => flush(&mut blocks, &mut segs, kind),
                    _ => {}
                }
                continue;
            }
            if is_skip {
                if !self_close && !is_void(&name) {
                    skip_stack.push(name.clone());
                }
                continue;
            }
            if !skip_stack.is_empty() {
                continue;
            }
            match name.as_str() {
                "br" => segs.push(Seg { text: " ".into(), style: SegStyle::Plain, link: None }),
                "hr" => flush(&mut blocks, &mut segs, kind),
                "img" => {
                    let alt = tag_full
                        .split("alt=\"")
                        .nth(1)
                        .and_then(|a| a.split('"').next())
                        .unwrap_or("image");
                    segs.push(Seg { text: format!("[{alt}]"), style: SegStyle::Italic, link: None });
                }
                "p" | "div" | "section" | "article" | "main" | "li" | "tr" => {
                    flush(&mut blocks, &mut segs, kind);
                    kind = if name == "li" { BlockKind::List } else { BlockKind::Para };
                    if name == "tr" {
                        segs.push(Seg { text: String::new(), style: SegStyle::Plain, link: None });
                    }
                }
                "td" | "th" => segs.push(Seg { text: "|".into(), style: SegStyle::Plain, link: None }),
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                    flush(&mut blocks, &mut segs, kind);
                    kind = BlockKind::Heading(name.as_bytes()[1] - b'0');
                }
                "blockquote" => {
                    flush(&mut blocks, &mut segs, kind);
                    kind = BlockKind::Quote;
                }
                "pre" => {
                    flush(&mut blocks, &mut segs, kind);
                    kind = BlockKind::Code;
                    pre = true;
                }
                "strong" | "b" => bold += 1,
                "em" | "i" => italic += 1,
                "code" if !pre => code += 1,
                "a" => links.push(href_of(tag_full)),
                _ => {}
            }
        } else {
            let start = i;
            while i < bytes.len() && bytes[i] != b'<' {
                i += 1;
            }
            if !skip_stack.is_empty() {
                continue;
            }
            let raw = &html[start..i];
            let text = if pre {
                decode_entities(raw)
            } else {
                decode_entities(raw).split_whitespace().collect::<Vec<_>>().join(" ")
            };
            if text.trim().is_empty() && !pre {
                continue;
            }
            let style = if pre || code > 0 {
                SegStyle::Code
            } else if bold > 0 {
                SegStyle::Bold
            } else if italic > 0 {
                SegStyle::Italic
            } else {
                SegStyle::Plain
            };
            let link = links.last().cloned().flatten();
            segs.push(Seg { text: text.trim().to_string(), style, link });
        }
    }
    flush(&mut blocks, &mut segs, kind);
    if std::env::var_os("RUSTBOOK_DEBUG").is_some() {
        eprintln!("PARSE blocks={} skip_stack={skip_stack:?} html_len={}", blocks.len(), html.len());
    }
    blocks.retain(|b| b.segs.iter().any(|s| !s.text.trim().is_empty()));
    blocks
}

// ---------------------------------------------------------------- words
#[derive(Clone)]
struct Word {
    text: String,
    block: usize,
    link: Option<String>,
    end_pause: f32, // multiplier after this word when playing
    code: bool,     // inline code / code block (Settings: pause before code)
}
fn build_words(blocks: &[Block]) -> Vec<Word> {
    let mut words = Vec::new();
    for (bi, b) in blocks.iter().enumerate() {
        for seg in &b.segs {
            for w in seg.text.split_whitespace() {
                let pause = if w.ends_with(|c| ".!?…".contains(c)) {
                    2.0
                } else if w.ends_with(',') || w.ends_with(';') || w.ends_with(':') {
                    1.5
                } else {
                    1.0
                };
                words.push(Word { text: w.to_string(), block: bi, link: seg.link.clone(), end_pause: pause, code: seg.style == SegStyle::Code || b.kind == BlockKind::Code });
            }
        }
    }
    words
}

// ---------------------------------------------------------------- app
#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Home,
    Reader,
    Settings,
}
struct Page {
    path: PathBuf,
    title: String,
    blocks: Vec<Block>,
    words: Vec<Word>,
}
// ---------------------------------------------------------------- offline voice (Piper, bundled in tts/)
struct ReadySent { start: usize, end: usize, wav: PathBuf, dur: f32 }
struct SentPlay {
    start: usize, end: usize, weights: Vec<f32>, total: f32,
    started: Instant, dur: f32, child: Child, wav: PathBuf,
}
fn find_in_path(prog: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| std::env::split_paths(&paths).any(|d| d.join(prog).is_file()))
}
fn wav_duration(path: &Path) -> f32 {
    let Ok(b) = std::fs::read(path) else { return 0.0 };
    if b.len() < 44 || &b[0..4] != b"RIFF" { return 0.0; }
    let mut rate = 22050u32; let mut data_len = 0u32; let mut fmt: Option<(u16, u16)> = None;
    let mut i = 12usize;
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let size = u32::from_le_bytes([b[i + 4], b[i + 5], b[i + 6], b[i + 7]]) as usize;
        if id == b"fmt " && i + 24 <= b.len() {
            let ch = u16::from_le_bytes([b[i + 10], b[i + 11]]);
            let bits = u16::from_le_bytes([b[i + 22], b[i + 23]]);
            fmt = Some((ch, bits));
            rate = u32::from_le_bytes([b[i + 12], b[i + 13], b[i + 14], b[i + 15]]);
        } else if id == b"data" {
            data_len = size as u32;
        }
        i += 8 + size + (size % 2);
    }
    let (ch, bits) = fmt.unwrap_or((1, 16));
    let frames = data_len / ((ch.max(1) as u32) * (bits.max(8) as u32) / 8).max(1);
    frames as f32 / rate.max(1) as f32
}
fn spawn_tts_worker(root: PathBuf) -> Option<(mpsc::Sender<(u64, String, f32, PathBuf)>, Arc<Mutex<mpsc::Receiver<(u64, PathBuf, f32)>>>)> {
    let piper = root.join("tts/piper/piper");
    let fallbacks = [
        root.join("tts/voice/en_US-ljspeech-high.onnx"),
        root.join("tts/voice/en_US-ryan-high.onnx"),
    ];
    if !piper.is_file() { return None; }
    let (tx_in, rx_in) = mpsc::channel::<(u64, String, f32, PathBuf)>();
    let (tx_out, rx_out) = mpsc::channel::<(u64, PathBuf, f32)>();
    std::thread::spawn(move || {
        use std::io::BufRead;
        // Persistent Piper processes: the model loads ONCE, then each sentence
        // streams in on stdin and the finished wav path comes back on stdout.
        // (Verified against the bundled binary: prints "<path>.wav\n" per sentence
        // while staying alive.) One process per voice model + length-scale.
        struct Proc {
            child: std::process::Child,
            stdin: std::process::ChildStdin,
            lines: mpsc::Receiver<String>,
            scale_s: String,
        }
        let out_dir = std::env::temp_dir().join("rustbook-piper-out");
        let _ = std::fs::create_dir_all(&out_dir);
        let debug = std::env::var_os("RUSTBOOK_DEBUG").is_some();
        let mut procs: HashMap<PathBuf, Proc> = HashMap::new();

        fn spawn_proc(piper: &Path, model: &Path, scale_s: &str, out_dir: &Path, debug: bool) -> Option<Proc> {
            if let Ok(rd) = std::fs::read_dir(out_dir) {
                for e in rd.flatten() {
                    if e.path().extension().is_some_and(|x| x == "wav") { let _ = std::fs::remove_file(e.path()); }
                }
            }
            let mut child = Command::new(piper)
                .args(["--model"]).arg(model)
                .args(["--length-scale"]).arg(scale_s)
                .args(["--sentence-silence"]).arg("0.35")
                .current_dir(out_dir)
                .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null())
                .spawn().ok()?;
            if debug { eprintln!("[tts] spawn piper {} scale={}", model.display(), scale_s); }
            let stdin = child.stdin.take()?;
            let stdout = child.stdout.take()?;
            let (tx, rx) = mpsc::channel::<String>();
            std::thread::spawn(move || {
                let mut reader = std::io::BufReader::new(stdout);
                let mut line = String::new();
                loop {
                    line.clear();
                    match reader.read_line(&mut line) {
                        Ok(0) | Err(_) => break,
                        Ok(_) => { if tx.send(line.clone()).is_err() { break; } }
                    }
                }
            });
            Some(Proc { child, stdin, lines: rx, scale_s: scale_s.to_string() })
        }

        fn synth_once(procs: &mut HashMap<PathBuf, Proc>, piper: &Path, out_dir: &Path, debug: bool, model: &Path, text: &str, scale_s: &str, wav: &Path) -> bool {
            if !model.is_file() { return false; }
            let need = match procs.get_mut(model) {
                None => true,
                Some(pr) => pr.scale_s != scale_s || pr.child.try_wait().map(|s| s.is_some()).unwrap_or(true),
            };
            if need {
                if let Some(mut old) = procs.remove(model) { let _ = old.child.kill(); let _ = old.child.wait(); }
                match spawn_proc(piper, model, scale_s, out_dir, debug) {
                    Some(pr) => { procs.insert(model.to_path_buf(), pr); }
                    None => return false,
                }
            }
            let sent = {
                let pr = procs.get_mut(model).unwrap();
                let one_line = text.replace('\n', " ");
                pr.stdin.write_all(one_line.as_bytes()).is_ok() && pr.stdin.write_all(b"\n").is_ok()
            };
            let mut ok = false;
            if sent {
                let pr = procs.get_mut(model).unwrap();
                if let Ok(path_line) = pr.lines.recv_timeout(Duration::from_secs(20)) {
                    let src = PathBuf::from(path_line.trim().to_string());
                    if src.is_file() {
                        if std::fs::rename(&src, wav).is_err() { let _ = std::fs::copy(&src, wav); }
                        ok = wav.is_file() && wav_duration(wav) > 0.0;
                    }
                }
            }
            if !ok {
                if let Some(mut dead) = procs.remove(model) { let _ = dead.child.kill(); let _ = dead.child.wait(); }
            }
            ok
        }

        while let Ok((id, text, scale, model)) = rx_in.recv() {
            let wav = std::env::temp_dir().join(format!("rustbook-tts-{id}.wav"));
            let scale_s = format!("{scale:.2}");
            // chosen voice first, then the other top voice — never stall on a crash
            let mut ok = synth_once(&mut procs, &piper, &out_dir, debug, &model, &text, &scale_s, &wav);
            if !ok {
                for fb in &fallbacks {
                    if fb != &model && synth_once(&mut procs, &piper, &out_dir, debug, fb, &text, &scale_s, &wav) { ok = true; break; }
                }
            }
            if ok {
                let dur = wav_duration(&wav);
                if tx_out.send((id, wav, dur)).is_err() { break; }
            }
            // on total failure: send nothing; app-side watchdog advances silently (see update_speech)
            else if tx_out.send((id, PathBuf::new(), 0.0)).is_err() { break; }
        }
        for (_, mut pr) in procs { let _ = pr.child.kill(); let _ = pr.child.wait(); }
    });
    Some((tx_in, Arc::new(Mutex::new(rx_out))))
}

struct App {
    root: PathBuf,
    index: Index,
    texts: Option<HashMap<String, HashMap<String, String>>>,
    screen: Screen,
    page: Option<Page>,
    focus: usize,
    focus_block: usize,
    playing: bool,
    last_step: Instant,
    pin_pending: bool,
    wpm: f32,
    font: f32,
    dark: bool,
    dim: bool,
    show_sidebar: bool,
    query: String,
    home_filter: String,
    bookmarks: Vec<Bookmark>,
    state: State,
    // per-frame geometry (screen coords), rebuilt while rendering the reader
    word_rects: Vec<Rect>,
    block_heights: HashMap<usize, f32>,
    height_key: (u32, u32, bool),
    search_lower: Option<HashMap<String, String>>,
    last_state_json: Option<String>,
    show_help: bool,
    line_y: f32,
    prev_offset: f32,
    saved_pos: HashMap<PathBuf, usize>,
    frames: u64,
    shot_done: bool,
    // offline voice narration
    voice_on: bool,
    tts_available: bool,
    tts_tx: Option<mpsc::Sender<(u64, String, f32, PathBuf)>>,
    voices: Vec<(String, String, PathBuf)>, // (file stem, label, path)
    voice_idx: usize,
    tts_rx: Option<Arc<Mutex<mpsc::Receiver<(u64, PathBuf, f32)>>>>,
    tts_seq: u64,
    req_cur: Option<(u64, usize, usize)>,
    req_next: Option<(u64, usize, usize)>,
    ready_cur: Option<ReadySent>,
    ready_next: Option<ReadySent>,
    cur_sent: Option<SentPlay>,
    speech_driving: bool,
    // focus (zen) mode + reading cheer stats
    zen: bool,
    prev_dim: Option<bool>,
    saved_on_close: bool,
    liquid: bool,
    music_on: bool,
    sfx_on: bool,
    music_child: Option<Child>,
    last_sfx: Option<Instant>,
    last_rest: Instant,
    breath_until: Option<Instant>,
    last_music_try: Option<Instant>,
    // self-update + toasts + search cache
    upd: Upd,
    upd_rx: Option<mpsc::Receiver<UpdMsg>>,
    upd_manual: bool,
    upd_dismissed: String,
    toast: Option<(String, Instant)>,
    search_q: String,
    search_hits: Vec<(String, String, PathBuf, String)>,
    // Stitch UI preferences (Settings screen; persisted in State)
    theme: Theme,
    highlight: Highlight,
    measure: Measure,
    pause_code: bool,
    show_rustup: bool,
    screen_before_settings: Screen,
    settings_confirm_reset: bool,
    rustc_label: String,
    reduce_motion: bool,
    /// Undo snapshot taken before Clear progress (bookmarks + positions).
    progress_backup: Option<(Vec<Bookmark>, Vec<(PathBuf, usize)>)>,
}


// ---------------------------------------------------------------- self-update
#[derive(Clone)]
enum Upd {
    Idle,
    Checking,
    Downloading,
    Available { ver: String, url: String },
    Ready,
    UpToDate,
    Failed(String),
}
#[derive(Clone, Copy, PartialEq)]
enum UpdChip { Check, Download, Restart, Spinner }
enum UpdMsg {
    Check(Result<(String, String), String>),
    Downloaded(Result<PathBuf, String>),
}

fn ver_tuple(s: &str) -> Vec<i64> {
    s.trim().trim_start_matches('v')
        .split('.')
        .map(|part| {
            let digits: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
            digits.parse::<i64>().unwrap_or(0)
        })
        .collect()
}
fn is_newer_version(latest: &str, current: &str) -> bool {
    let (a, b) = (ver_tuple(latest), ver_tuple(current));
    let n = a.len().max(b.len());
    for i in 0..n {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y { return x > y; }
    }
    false
}
fn json_string_after(s: &str, key: &str) -> Option<String> {
    let idx = s.find(&format!("\"{key}\""))?;
    let rest = &s[idx + key.len() + 2..];
    let q1 = rest.find('"')?;
    let q2 = rest[q1 + 1..].find('"')?;
    Some(rest[q1 + 1..q1 + 1 + q2].to_string())
}
fn json_strings_after(s: &str, key: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(rel) = s[from..].find(&format!("\"{key}\"")) {
        let idx = from + rel;
        if let Some(v) = json_string_after(&s[idx..], key) { out.push(v); }
        from = idx + key.len() + 2;
    }
    out
}
fn curl_get_text(url: &str) -> Result<String, String> {
    if !find_in_path("curl") { return Err("curl not found".into()); }
    let out = std::process::Command::new("curl")
        .args(["-fsSL", "--max-time", "20", url])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() { return Err(format!("curl failed ({})", out.status)); }
    String::from_utf8(out.stdout).map_err(|e| e.to_string())
}
/// (latest_version, tarball_url) from the GitHub releases API (or RUSTBOOK_UPDATE_API override).
fn latest_release() -> Result<(String, String), String> {
    let api = std::env::var("RUSTBOOK_UPDATE_API")
        .unwrap_or_else(|_| "https://api.github.com/repos/sudu-mahaththaya/rust-book/releases/latest".into());
    let body = curl_get_text(&api)?;
    let tag = json_string_after(&body, "tag_name").ok_or("no tag_name in release response")?;
    let url = json_strings_after(&body, "browser_download_url").into_iter()
        .find(|u| u.contains("linux-x86_64.tar.gz"))
        .ok_or("no linux tarball asset in release")?;
    Ok((tag, url))
}
fn update_cache_dir() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(|| PathBuf::from(".cache"));
    base.join("rust-book").join("update")
}
fn find_named_file(dir: &Path, name: &str, depth: usize) -> Option<PathBuf> {
    if depth == 0 { return None; }
    for e in std::fs::read_dir(dir).ok()? {
        let e = e.ok()?;
        let p = e.path();
        if p.is_file() && p.file_name().is_some_and(|n| n == name) { return Some(p); }
        if p.is_dir() {
            if let Some(x) = find_named_file(&p, name, depth - 1) { return Some(x); }
        }
    }
    None
}
fn download_and_stage(url: &str) -> Result<PathBuf, String> {
    let dir = update_cache_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let pkg = dir.join("pkg.tar.gz");
    let _ = std::fs::remove_file(&pkg);
    if !find_in_path("curl") { return Err("curl not found".into()); }
    let st = std::process::Command::new("curl").args(["-fL", "--progress-bar", "-o"]).arg(&pkg).arg(url)
        .status().map_err(|e| e.to_string())?;
    if !st.success() { return Err(format!("download failed ({st})")); }
    let extract = dir.join("extract");
    let _ = std::fs::remove_dir_all(&extract);
    std::fs::create_dir_all(&extract).map_err(|e| e.to_string())?;
    let st = std::process::Command::new("tar").args(["-xzf"]).arg(&pkg).arg("-C").arg(&extract)
        .status().map_err(|e| e.to_string())?;
    if !st.success() { return Err("extracting the update failed".into()); }
    find_named_file(&extract, "rust-book", 4).ok_or_else(|| "rust-book binary not found in tarball".to_string())
}
fn replace_exe(staged: &Path) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let tmp = exe.with_extension("update-new");
    std::fs::copy(staged, &tmp).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755));
    }
    std::fs::rename(&tmp, &exe).map_err(|e| e.to_string())
}
fn cli_update() -> Result<(), String> {
    let cur = env!("CARGO_PKG_VERSION");
    println!("Checking for RustBook updates…");
    let (ver, url) = latest_release()?;
    if !is_newer_version(&ver, cur) {
        println!("✓ RustBook {cur} is up to date (latest release: {ver}).");
        return Ok(());
    }
    println!("⬆ RustBook {ver} available — downloading…");
    let staged = download_and_stage(&url)?;
    replace_exe(&staged)?;
    println!("✅ Updated to {ver}. Restart RustBook to finish: rust-book");
    Ok(())
}


// ---------------------------------------------------------------- soft sounds + calm ambient music
fn sfx_dir() -> PathBuf {
    let d = update_cache_dir().parent().map(|p| p.join("sfx")).unwrap_or_else(|| PathBuf::from("sfx"));
    let _ = std::fs::create_dir_all(&d);
    d
}
fn write_wav_mono(path: &Path, samples: &[f32], rate: u32) -> std::io::Result<()> {
    let mut v: Vec<u8> = Vec::with_capacity(44 + samples.len() * 2);
    let data_len = (samples.len() * 2) as u32;
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + data_len).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes()); // PCM
    v.extend_from_slice(&1u16.to_le_bytes()); // mono
    v.extend_from_slice(&rate.to_le_bytes());
    v.extend_from_slice(&(rate * 2).to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        let x = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        v.extend_from_slice(&x.to_le_bytes());
    }
    std::fs::write(path, v)
}
fn pseudo_noise(i: usize) -> f32 {
    let x = (i as u32).wrapping_mul(22695477).wrapping_add(1);
    (((x >> 8) & 0xff) as f32) / 127.5 - 1.0
}
fn ensure_sfx(name: &str) -> Option<PathBuf> {
    let path = sfx_dir().join(format!("{name}.wav"));
    if path.exists() { return Some(path); }
    let rate = 22050u32;
    let samples: Vec<f32> = match name {
        "tick" => {
            let n = (rate as f32 * 0.05) as usize;
            (0..n).map(|i| {
                let tt = i as f32 / rate as f32;
                let env = (-tt * 140.0).exp();
                ((tt * 1890.0 * std::f32::consts::TAU).sin() * 0.7 + (tt * 2870.0 * std::f32::consts::TAU).sin() * 0.3) * env * 0.45
                    + pseudo_noise(i) * env * 0.10
            }).collect()
        }
        "thock" => {
            let n = (rate as f32 * 0.10) as usize;
            (0..n).map(|i| {
                let tt = i as f32 / rate as f32;
                let f = 210.0 - 115.0 * (tt * 8.0).min(1.0);
                (tt * f * std::f32::consts::TAU).sin() * (-tt * 26.0).exp() * 0.6
                    + pseudo_noise(i) * (-tt * 320.0).exp() * 0.18
            }).collect()
        }
        "whoosh" => {
            let n = (rate as f32 * 0.22) as usize;
            let mut prev = 0.0f32;
            (0..n).map(|i| {
                prev += 0.22 * (pseudo_noise(i) - prev);
                let tt = i as f32 / n as f32;
                prev * (std::f32::consts::PI * tt).sin().powf(1.5) * 0.5
            }).collect()
        }
        "chime" => {
            let n = (rate as f32 * 0.6) as usize;
            (0..n).map(|i| {
                let tt = i as f32 / rate as f32;
                let (f, lt) = if tt < 0.25 { (880.0, tt) } else { (1318.5, tt - 0.25) };
                (lt * f * std::f32::consts::TAU).sin() * (-lt * 9.0).exp() * 0.30
                    + (lt * f * 2.0 * std::f32::consts::TAU).sin() * (-lt * 14.0).exp() * 0.08
            }).collect()
        }
        _ => return None,
    };
    write_wav_mono(&path, &samples, rate).ok()?;
    Some(path)
}
fn ensure_ambient() -> Option<PathBuf> {
    let path = sfx_dir().join("ambient.wav");
    if path.exists() { return Some(path); }
    let rate = 22050u32;
    let chord_dur = 12.0f32;
    let total = chord_dur * 4.0;
    let n = (rate as f32 * total) as usize;
    // Am9 · Fmaj9 · Cmaj9 · Gadd9 — low, warm, no melody to chase
    let chords: [[f32; 5]; 4] = [
        [110.00, 164.81, 246.94, 261.63, 329.63],
        [87.31, 130.81, 196.00, 220.00, 329.63],
        [130.81, 196.00, 246.94, 293.66, 329.63],
        [98.00, 146.83, 220.00, 246.94, 369.99],
    ];
    let gains = [0.20f32, 0.15, 0.10, 0.12, 0.09];
    let smooth = |x: f32| { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) };
    let mut samples = vec![0.0f32; n];
    for (ci, chord) in chords.iter().enumerate() {
        let cstart = ci as f32 * chord_dur;
        for i in 0..n {
            let tt = i as f32 / rate as f32;
            // weight: fade in over first 3s of the chord, out over last 3s (overlap = crossfade)
            let local = tt - cstart;
            if local < -3.0 || local > chord_dur + 3.0 { continue; }
            let w = smooth((local + 3.0) / 3.0) * (1.0 - smooth((local - (chord_dur - 3.0)) / 3.0));
            if w <= 0.001 { continue; }
            let env = (1.0 + 0.18 * (tt * 0.07 * std::f32::consts::TAU + ci as f32).sin())
                * (1.0 + 0.12 * (tt * 0.11 * std::f32::consts::TAU + ci as f32 * 1.7).sin());
            let mut s = 0.0f32;
            for (pi, f) in chord.iter().enumerate() {
                s += (tt * f * std::f32::consts::TAU + pi as f32 * 0.9).sin() * gains[pi];
                s += (tt * f * 2.0 * std::f32::consts::TAU).sin() * gains[pi] * 0.25;
            }
            samples[i] += s * w * env;
        }
    }
    // global fade in/out for a clean loop point, gentle overall gain
    let fade_n = (rate as f32 * 3.0) as usize;
    for i in 0..n {
        let g = if i < fade_n { i as f32 / fade_n as f32 } else if i >= n - fade_n { (n - i) as f32 / fade_n as f32 } else { 1.0 };
        samples[i] *= g * g * 0.55;
    }
    write_wav_mono(&path, &samples, rate).ok()?;
    Some(path)
}
fn spawn_music_player(path: &Path) -> Option<Child> {
    if find_in_path("ffplay") {
        if let Ok(c) = std::process::Command::new("ffplay")
            .args(["-nodisp", "-autoexit", "-loglevel", "quiet", "-loop", "1", "-volume", "14"])
            .arg(path).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn() {
            return Some(c);
        }
    }
    if find_in_path("paplay") {
        if let Ok(c) = std::process::Command::new("paplay").args(["--volume=9000"]).arg(path)
            .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn() {
            return Some(c);
        }
    }
    if find_in_path("pw-play") {
        if let Ok(c) = std::process::Command::new("pw-play").args(["--volume=0.14"]).arg(path)
            .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn() {
            return Some(c);
        }
    }
    None
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let root = project_root();
        let mut index: Index = std::fs::read_to_string(root.join("library/index.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or(Index { books: vec![] });
        // Book roots in index.json may be relative ("html/book") or absolute paths
        // from the machine/workspace that built the library (fetch-data clone mode
        // builds in a temp workspace that is deleted afterwards). Normalize both.
        for book in &mut index.books {
            book.root = resolve_book_root(&root, &book.root);
        }
        if std::env::var_os("RUSTBOOK_DEBUG").is_some() {
            if let Some(b) = index.books.first() {
                eprintln!("[rustbook] first book root={:?} exists={}", b.root, b.root.exists());
            }
        }
        let mut state = load_state();
        // Theme wins over the legacy dark flag; Warm Paper is the light theme.
        let theme = state.theme.as_deref().and_then(Theme::from_key)
            .unwrap_or(if state.dark.unwrap_or(true) { Theme::EditorialDark } else { Theme::WarmPaper });
        let dark = theme.is_dark();
        let highlight = state.highlight.as_deref().and_then(Highlight::from_key).unwrap_or(Highlight::Pill);
        let measure = state.measure.as_deref().and_then(Measure::from_key).unwrap_or(Measure::Narrow);
        let pause_code = state.pause_code.unwrap_or(true);
        let show_rustup = state.show_rustup.unwrap_or(false);
        let reduce_motion0 = state.reduce_motion.unwrap_or(false);
        let saved_pos: HashMap<PathBuf, usize> = state.positions.iter().cloned().collect();
        let zen0 = state.zen.unwrap_or(false) || std::env::var_os("RUSTBOOK_ZEN").is_some();
        let music0 = state.music.unwrap_or(false);
        let sfx0 = state.sfx.unwrap_or(true) && std::env::var("RUSTBOOK_SFX").map(|v| v != "0").unwrap_or(true);
        let liquid0 = state.liquid.unwrap_or(true) && std::env::var("RUSTBOOK_LIQUID").map(|v| v != "0").unwrap_or(true);
        let app = App {
            root,
            index,
            texts: None,
            screen: Screen::Home,
            page: None,
            focus: 0,
            focus_block: 0,
            playing: false,
            last_step: Instant::now(),
            pin_pending: false,
            wpm: state.wpm.unwrap_or(190.0),
            font: state.font.unwrap_or(18.0),
            dark,
            dim: true,
            show_sidebar: true,
            query: String::new(),
            home_filter: String::new(),
            bookmarks: std::mem::take(&mut state.bookmarks),
            state,
            word_rects: Vec::new(),
            block_heights: HashMap::new(),
            height_key: (0, 0, false),
            search_lower: None,
            last_state_json: None,
            show_help: std::env::var_os("RUSTBOOK_HELP").is_some(),
            line_y: 0.0,
            prev_offset: -1.0,
            saved_pos,
            zen: zen0,
            prev_dim: None,
            saved_on_close: false,
            music_on: music0,
            sfx_on: sfx0,
            music_child: None,
            last_sfx: None,
            last_rest: Instant::now(),
            breath_until: None,
            last_music_try: None,
            liquid: liquid0,
            frames: 0,
            shot_done: false,
            voice_on: false,
            tts_available: false,
            tts_tx: None,
            voices: Vec::new(),
            voice_idx: 0,
            tts_rx: None,
            tts_seq: 0,
            req_cur: None,
            req_next: None,
            ready_cur: None,
            ready_next: None,
            cur_sent: None,
            speech_driving: false,
            upd: Upd::Idle,
            upd_rx: None,
            upd_manual: false,
            upd_dismissed: String::new(),
            toast: None,
            search_q: String::new(),
            search_hits: Vec::new(),
            theme,
            highlight,
            measure,
            pause_code,
            show_rustup,
            screen_before_settings: Screen::Home,
            settings_confirm_reset: false,
            rustc_label: String::new(),
            reduce_motion: reduce_motion0,
            progress_backup: None,
        };
        install_stitch_fonts(&cc.egui_ctx);
        apply_visuals(&cc.egui_ctx, theme);
        let mut app = app;
        // discover installed Piper voices (any .onnx in tts/voice); Ryan-high preferred
        {
            let vdir = app.root.join("tts/voice");
            let mut found: Vec<(String, String, PathBuf)> = Vec::new();
            if let Ok(rd) = std::fs::read_dir(&vdir) {
                for e in rd.flatten() {
                    let path = e.path();
                    if path.extension().is_some_and(|x| x == "onnx") {
                        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()).map(|s| s.to_string()) {
                            let label = voice_label(&stem);
                            found.push((stem, label, path));
                        }
                    }
                }
            }
            // exactly two narrators: the top male and the top female voice
            let top = ["en_US-ryan-high", "en_US-ljspeech-high"];
            if found.iter().any(|(s, _, _)| top.contains(&s.as_str())) {
                found.retain(|(s, _, _)| top.contains(&s.as_str()));
            }
            let rank = |s: &str| if s.contains("ryan") { 0 } else if s.contains("ljspeech") { 1 } else { 2 };
            found.sort_by_key(|(s, _, _)| rank(s));
            app.voices = found;
            let want = app.state.voice_model.clone();
            app.voice_idx = app.voices.iter().position(|(s, _, _)| Some(s) == want.as_ref())
                .or_else(|| app.voices.iter().position(|(s, _, _)| s.contains("ryan")))
                .unwrap_or(0);
        }
        if std::env::var_os("RUSTBOOK_DEBUG").is_some() {
            eprintln!("[tts] root={:?} piper={} voices={:?} state_voice={:?}", app.root, app.root.join("tts/piper/piper").is_file(), app.voices.iter().map(|v| v.0.clone()).collect::<Vec<_>>(), app.state.voice);
        }
        if let Some((tx, rx)) = spawn_tts_worker(app.root.clone()) {
            app.tts_available = true;
            app.tts_tx = Some(tx);
            app.tts_rx = Some(rx);
            app.voice_on = app.state.voice.unwrap_or(app.state.last_path.is_none());
        }
        app
    }

    fn persist(&mut self) {
        self.state.wpm = Some(self.wpm);
        self.state.font = Some(self.font);
        self.state.dark = Some(self.dark);
        self.state.voice = Some(self.voice_on);
        self.state.voice_model = self.voices.get(self.voice_idx).map(|v| v.0.clone());
        self.state.bookmarks = self.bookmarks.clone();
        self.state.last_path = self.page.as_ref().map(|p| p.path.clone());
        self.state.last_title = self.page.as_ref().map(|p| p.title.clone());
        self.state.positions = self.saved_pos.iter().take(120).map(|(k, v)| (k.clone(), *v)).collect();
        self.state.zen = Some(self.zen);
        self.state.music = Some(self.music_on);
        self.state.sfx = Some(self.sfx_on);
        self.state.liquid = Some(self.liquid);
        self.state.theme = Some(self.theme.key().to_string());
        self.state.highlight = Some(self.highlight.key().to_string());
        self.state.measure = Some(self.measure.key().to_string());
        self.state.pause_code = Some(self.pause_code);
        self.state.show_rustup = Some(self.show_rustup);
        self.state.reduce_motion = Some(self.reduce_motion);
        let json = serde_json::to_string_pretty(&self.state).unwrap_or_default();
        if self.last_state_json.as_deref() == Some(json.as_str()) { return; }
        self.last_state_json = Some(json.clone());
        let path = state_path();
        if let Some(d) = path.parent() { let _ = std::fs::create_dir_all(d); }
        let _ = std::fs::write(path, json);
    }

    fn open_path(&mut self, path: PathBuf, title_hint: &str) {
        let open_t0 = Instant::now();
        let Ok(html) = std::fs::read_to_string(&path) else {
            eprintln!("[rustbook] cannot open {path:?}");
            return;
        };
        let title = html
            .split("<title>")
            .nth(1)
            .and_then(|t| t.split('<').next())
            .map(|t| decode_entities(t.trim()))
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| title_hint.to_string());
        let blocks = parse_html(&html);
        let words = build_words(&blocks);
        if std::env::var_os("RUSTBOOK_DEBUG").is_some() {
            eprintln!("OPEN {path:?} blocks={} words={} in {:?}", blocks.len(), words.len(), open_t0.elapsed());
        }
        self.block_heights.clear();
        self.focus = self.saved_pos.get(&path).copied().unwrap_or(0).min(words.len().saturating_sub(1));
        self.focus_block = words.get(self.focus).map(|w| w.block).unwrap_or(0);
        self.page = Some(Page { path, title, blocks, words });
        self.screen = Screen::Reader;
        self.playing = false;
        self.pin_pending = true;
        self.prev_offset = -1.0;
        self.persist();
    }

    fn set_focus(&mut self, idx: usize, pin: bool) {
        let (total, first_block_of) = match &self.page {
            Some(pg) if !pg.words.is_empty() => (pg.words.len(), pg.words[idx.min(pg.words.len() - 1)].block),
            _ => return,
        };
        let _ = total;
        let old_focus = self.focus;
        let new_focus = idx.min(total - 1);
        self.focus = new_focus;
        self.focus_block = first_block_of;
        // soft ASMR tick on deliberate single-word steps (never under narration)
        let want_tick = pin
            && self.sfx_on
            && !self.speech_driving
            && self.cur_sent.is_none()
            && !(self.voice_on && self.playing)
            && new_focus == old_focus + 1;
        if want_tick { self.sfx("tick"); }
        if !self.speech_driving && self.cur_sent.is_some() {
            self.cancel_speech();
            if pin { self.pin_pending = true; }
        }
        if pin {
            self.pin_pending = true;
        }
    }
    fn para_jump(&mut self, dir: i32) {
        let target_first = match &self.page {
            Some(page) => {
                let mut target = self.focus_block as i32 + dir;
                let mut found = None;
                while target >= 0 && (target as usize) < page.blocks.len() {
                    let b = target as usize;
                    if let Some(first) = page.words.iter().position(|w| w.block == b) { found = Some(first); break; }
                    target += dir;
                }
                found
            }
            None => None,
        };
        if let Some(first) = target_first {
            self.set_focus(first, true);
            self.sfx("thock");
        }
    }
    fn sentence_at(&self, from: usize) -> usize {
        let Some(page) = &self.page else { return from };
        let block = page.words[from].block;
        let mut end = from;
        while end + 1 < page.words.len() && page.words[end + 1].block == block && end + 1 - from < 48 {
            let w = &page.words[end].text;
            if w.ends_with(|c| ".!?\u{2026}".contains(c)) { break; }
            end += 1;
        }
        end
    }
    /// First word >= from that is worth narrating (skips code blocks entirely).
    fn speakable_start(&self, from: usize) -> Option<usize> {
        let page = self.page.as_ref()?;
        let mut i = from;
        while i < page.words.len() {
            let b = page.words[i].block;
            if page.blocks[b].kind == BlockKind::Code {
                while i < page.words.len() && page.words[i].block == b { i += 1; }
            } else {
                return Some(i);
            }
        }
        None
    }
    fn speak_text(&self, start: usize, end: usize) -> String {
        let Some(page) = &self.page else { return String::new() };
        page.words[start..=end].iter().map(|w| w.text.trim_start_matches(['\u{2022}', '#', '*', '|', '`']).to_string())
            .collect::<Vec<_>>().join(" ")
    }
    fn request_sentence(&mut self, start: usize) -> Option<(u64, usize, usize)> {
        let tx = self.tts_tx.clone()?;
        let end = self.sentence_at(start);
        let text = self.speak_text(start, end);
        if text.trim().is_empty() { return None; }
        self.tts_seq += 1;
        let id = self.tts_seq;
        let scale = (190.0 / self.wpm.max(40.0)).clamp(0.6, 1.7);
        let model = self.voices.get(self.voice_idx).map(|v| v.2.clone())
            .unwrap_or_else(|| self.root.join("tts/voice/en_US-ryan-high.onnx"));
        let _ = tx.send((id, text, scale, model));
        Some((id, start, end))
    }
    fn spawn_player(&self, wav: &Path) -> Option<Child> {
        for prog in ["paplay", "pw-play"] {
            if find_in_path(prog) {
                if let Ok(c) = Command::new(prog).arg(wav).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
                    return Some(c);
                }
            }
        }
        if find_in_path("ffplay") {
            return Command::new("ffplay").args(["-nodisp", "-autoexit", "-loglevel", "quiet"]).arg(wav)
                .stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok();
        }
        None
    }
    fn start_playing(&mut self, ready: ReadySent) {
        let Some(child) = self.spawn_player(&ready.wav) else {
            let _ = std::fs::remove_file(&ready.wav);
            return;
        };
        let weights: Vec<f32> = if let Some(page) = &self.page {
            page.words[ready.start..=ready.end].iter().map(|w| w.text.chars().count() as f32 + 1.0).collect()
        } else { vec![] };
        let total: f32 = weights.iter().sum();
        self.cur_sent = Some(SentPlay {
            start: ready.start, end: ready.end, weights, total,
            started: Instant::now(), dur: ready.dur.max(0.05), child, wav: ready.wav.clone(),
        });
        self.req_cur = None;
        self.ready_cur = None;
        // prefetch the next sentence while this one plays
        if self.req_next.is_none() && self.ready_next.is_none() {
            if let Some(nxt) = self.speakable_start(ready.end + 1) {
                self.req_next = self.request_sentence(nxt);
            }
        }
        self.speech_driving = true;
        self.set_focus(ready.start, true);
        self.speech_driving = false;
        if std::env::var_os("RUSTBOOK_DEBUG").is_some() {
            eprintln!("[voice] speak words {}..={} dur={:.2}s", ready.start, ready.end, ready.dur);
        }
    }
    fn cancel_speech(&mut self) {
        if let Some(mut cur) = self.cur_sent.take() {
            let _ = cur.child.kill();
            let _ = cur.child.wait();
            let _ = std::fs::remove_file(&cur.wav);
        }
        for r in [self.ready_cur.take(), self.ready_next.take()].into_iter().flatten() {
            let _ = std::fs::remove_file(&r.wav);
        }
        self.req_cur = None;
        self.req_next = None;
    }
    fn update_speech(&mut self) {
        if !self.playing || !self.voice_on || !self.tts_available {
            if self.cur_sent.is_some() { self.cancel_speech(); }
            return;
        }
        // collect finished generations (lock released before touching self)
        let mut msgs: Vec<(u64, PathBuf, f32)> = Vec::new();
        if let Some(rx) = self.tts_rx.clone() {
            if let Ok(rx) = rx.lock() {
                while let Ok(m) = rx.try_recv() { msgs.push(m); }
            }
        }
        {
            for (id, wav, dur) in msgs {
                    if wav.as_os_str().is_empty() {
                        // synthesis failed even after fallback: skip ahead, never stall
                        if self.req_cur.map(|r| r.0) == Some(id) {
                            self.req_cur = None;
                            if let Some(s) = self.speakable_start(self.focus + 1) {
                                self.speech_driving = true;
                                self.set_focus(s, true);
                                self.speech_driving = false;
                            } else { self.playing = false; }
                        } else if self.req_next.map(|r| r.0) == Some(id) {
                            self.req_next = None;
                        }
                        continue;
                    }
                    if self.req_cur.map(|r| r.0) == Some(id) {
                        let (_, start, end) = self.req_cur.unwrap();
                        self.ready_cur = Some(ReadySent { start, end, wav, dur });
                    } else if self.req_next.map(|r| r.0) == Some(id) {
                        let (_, start, end) = self.req_next.unwrap();
                        self.ready_next = Some(ReadySent { start, end, wav, dur });
                        self.req_next = None;
                    } else {
                        let _ = std::fs::remove_file(&wav);
                    }
            }
        }
        // external jump (arrows set speech_driving=false paths / scroll sync) left the sentence?
        if let Some(cur) = &self.cur_sent {
            if self.focus < cur.start || self.focus > cur.end {
                self.cancel_speech();
            }
        }
        if self.cur_sent.is_none() {
            if let Some(until) = self.breath_until {
                if Instant::now() < until { return; }
                self.breath_until = None;
            }
            if let Some(r) = self.ready_cur.take() {
                self.start_playing(r);
            } else if let Some(r) = self.ready_next.take() {
                // prefetched sentence is exactly where we are
                if r.start == self.focus {
                    self.start_playing(r);
                } else {
                    // stale prefetch (user jumped): start fresh from focus
                    let _ = std::fs::remove_file(&r.wav);
                }
            }
            if self.cur_sent.is_none() && self.req_cur.is_none() && self.ready_cur.is_none() {
                match self.speakable_start(self.focus) {
                    Some(s) => {
                        if s != self.focus {
                            self.speech_driving = true;
                            self.set_focus(s, true);
                            self.speech_driving = false;
                        }
                        self.req_cur = self.request_sentence(s);
                    }
                    None => { self.playing = false; }
                }
            }
            return;
        }
        // playing: interpolate the lit word over the audio duration
        let (elapsed, dur, start, end, total, weights) = {
            let cur = self.cur_sent.as_ref().unwrap();
            (cur.started.elapsed().as_secs_f32(), cur.dur, cur.start, cur.end, cur.total, cur.weights.clone())
        };
        if elapsed >= dur {
            let mut cur = self.cur_sent.take().unwrap();
            let _ = cur.child.kill();
            let _ = cur.child.wait();
            let _ = std::fs::remove_file(&cur.wav);
            let nwords = self.page.as_ref().map(|p| p.words.len()).unwrap_or(0);
            if end + 1 >= nwords {
                self.playing = false;
                self.cancel_speech();
                return;
            }
            let nxt = self.speakable_start(end + 1);
            match nxt {
                None => { self.playing = false; self.cancel_speech(); return; }
                Some(nxt) => {
                    let block_changed = self.page.as_ref().is_some_and(|pg| {
                        end < pg.words.len() && nxt < pg.words.len() && pg.words[end].block != pg.words[nxt].block
                    });
                    if block_changed {
                        self.breath_until = Some(Instant::now() + Duration::from_millis(650));
                    }
                    self.speech_driving = true;
                    self.set_focus(nxt, true);
                    self.speech_driving = false;
                    if let Some(r) = self.ready_next.take() {
                        if r.start == nxt && block_changed {
                            self.ready_cur = Some(r);
                        } else if r.start == nxt {
                            self.start_playing(r);
                        } else {
                            let _ = std::fs::remove_file(&r.wav);
                            if self.req_next.is_some() && self.req_next.map(|r| r.1) == Some(nxt) {
                                self.req_cur = self.req_next.take();
                            } else {
                                self.req_next = None;
                                self.req_cur = self.request_sentence(nxt);
                            }
                        }
                    } else if self.req_next.is_some() && self.req_next.map(|r| r.1) == Some(nxt) {
                        self.req_cur = self.req_next.take();
                    } else {
                        self.req_next = None;
                        self.req_cur = self.request_sentence(nxt);
                    }
                }
            }
            return;
        }
        if total > 0.0 {
            let target = (elapsed / dur) * total;
            let mut acc = 0.0f32;
            let mut idx = weights.len().saturating_sub(1);
            for (i, w) in weights.iter().enumerate() {
                acc += w;
                if target <= acc { idx = i; break; }
            }
            let gi = start + idx;
            if gi != self.focus {
                self.speech_driving = true;
                self.set_focus(gi, true);
                self.speech_driving = false;
            }
        }
        let _ = end;
    }

    fn toggle_play(&mut self) {
        self.playing = !self.playing;
        if !self.playing {
            self.cancel_speech();
            self.sfx("thock");
        }
        if self.playing {
            self.last_step = Instant::now();
            self.pin_pending = true;
            self.last_rest = Instant::now();
            self.sfx("tick");
        }
    }

    fn toggle_voice(&mut self) {
        if !self.tts_available { return; }
        self.voice_on = !self.voice_on;
        if !self.voice_on { self.cancel_speech(); }
        if self.voice_on && !self.playing { self.toggle_play(); }
        self.persist();
    }
    fn set_voice(&mut self, idx: usize) {
        if idx == self.voice_idx || idx >= self.voices.len() { return; }
        self.cancel_speech();
        self.voice_idx = idx;
        self.persist();
        self.toast(format!("AI voice · {}", self.voices[idx].1));
        if std::env::var_os("RUSTBOOK_DEBUG").is_some() {
            eprintln!("[voice] model -> {}", self.voices[idx].0);
        }
    }
    fn toggle_bookmark(&mut self) {
        let Some(page) = &self.page else { return };
        let bm = Bookmark { title: page.title.clone(), path: page.path.clone() };
        if let Some(pos) = self.bookmarks.iter().position(|b| b.path == bm.path) {
            self.bookmarks.remove(pos);
        } else {
            self.bookmarks.push(bm);
        }
        let added = self.is_bookmarked();
        self.toast(if added { "★ Bookmarked" } else { "Bookmark removed" });
        self.persist();
    }
    fn is_bookmarked(&self) -> bool {
        self.page.as_ref().is_some_and(|p| self.bookmarks.iter().any(|b| b.path == p.path))
    }


    fn continue_info(&self) -> Option<(PathBuf, String, String)> {
        let (path, fallback) = match (&self.page, &self.state.last_path) {
            (Some(p), _) => (p.path.clone(), p.title.clone()),
            (None, Some(p)) => (p.clone(), self.state.last_title.clone().unwrap_or_default()),
            (None, None) => return None,
        };
        for book in &self.index.books {
            for c in &book.chapters {
                if book.root.join(&c.path) == path {
                    return Some((path, c.title.trim().to_string(), book.title.clone()));
                }
            }
            if book.root.join(&book.entry) == path {
                return Some((path, fallback, book.title.clone()));
            }
        }
        Some((path.clone(), fallback, String::new()))
    }

    fn random_chapter(&self) -> Option<(PathBuf, String)> {
        let mut all: Vec<(PathBuf, String)> = Vec::new();
        for book in &self.index.books {
            for c in &book.chapters {
                all.push((book.root.join(&c.path), c.title.trim().to_string()));
            }
        }
        if all.is_empty() { return None; }
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| (d.subsec_nanos() as usize) ^ (d.as_secs() as usize).rotate_left(17))
            .unwrap_or(0);
        Some(all[seed % all.len()].clone())
    }

    fn book_matches_filter(&self, book: &Book) -> bool {
        // Stitch library toggle: local rustup duplicates stay hidden until asked for.
        let is_dup = book.title.trim_end().ends_with("(rustup)");
        if is_dup && !self.show_rustup { return false; }
        match self.home_filter.as_str() {
            "book" => book.kind == "book",
            "rustdoc" => book.kind == "rustdoc",
            "saved" => self.bookmarks.iter().any(|b| b.path.starts_with(&book.root)),
            _ => true,
        }
    }

    // ---- Stitch theme helpers ----
    fn bg_c(&self) -> Color32 { self.theme.bg() }
    fn lowest_c(&self) -> Color32 { self.theme.lowest() }
    fn accent_c(&self) -> Color32 { self.theme.accent() }
    fn text_c(&self) -> Color32 { if self.dark { TEXT } else { TEXT_L } }
    fn dim_c(&self) -> Color32 { if self.dark { TEXT_DIM } else { DIM_L } }
    fn faint_c(&self) -> Color32 { if self.dark { TEXT_FAINT } else { FAINT_L } }
    fn set_theme(&mut self, theme: Theme, ctx: &egui::Context) {
        self.theme = theme;
        self.dark = theme.is_dark();
        apply_visuals(ctx, theme);
        self.block_heights.clear();
        self.persist();
        self.toast(format!("Theme: {}", theme.label()));
    }

    fn open_settings(&mut self) {
        if self.screen != Screen::Settings {
            self.screen_before_settings = self.screen;
        }
        self.screen = Screen::Settings;
        self.playing = false;
        self.settings_confirm_reset = false;
    }

    fn close_settings(&mut self) {
        self.screen = if self.screen_before_settings == Screen::Settings { Screen::Home } else { self.screen_before_settings };
    }

    /// Furthest-read chapter in a book → percent read (for card/sidebar bars).
    fn book_progress_pct(&self, book: &Book) -> Option<i32> {
        if book.chapters.is_empty() { return None; }
        let mut best: Option<usize> = None;
        for (i, c) in book.chapters.iter().enumerate() {
            if self.saved_pos.contains_key(&book.root.join(&c.path)) {
                best = Some(i);
            }
        }
        if let Some(p) = &self.page {
            if p.path.starts_with(&book.root) {
                if let Some(i) = book.chapters.iter().position(|c| book.root.join(&c.path) == p.path) {
                    best = Some(best.map_or(i, |b: usize| b.max(i)));
                }
            }
        }
        best.map(|i| (((i + 1) as f32 / book.chapters.len().max(1) as f32) * 100.0).round() as i32)
    }

    fn chapter_neighbors(&self) -> (Option<(PathBuf, String)>, Option<(PathBuf, String)>) {
        let Some(page) = &self.page else { return (None, None) };
        for book in &self.index.books {
            if let Some(i) = book.chapters.iter().position(|c| book.root.join(&c.path) == page.path) {
                let at = |j: usize| book.chapters.get(j).map(|c| (book.root.join(&c.path), c.title.trim().to_string()));
                let prev = i.checked_sub(1).and_then(at);
                return (prev, at(i + 1));
            }
        }
        (None, None)
    }

    /// Directory shown in Settings → Local rustup docs (parent of a rustdoc root).
    fn rustup_docs_dir(&self) -> String {
        for book in &self.index.books {
            if book.kind == "rustdoc" {
                if let Some(parent) = book.root.parent() {
                    return parent.display().to_string();
                }
            }
        }
        "~/.rustup/toolchains/stable-*/share/doc/rust/html".to_string()
    }

    fn rustc_label(&mut self) -> String {
        if self.rustc_label.is_empty() {
            self.rustc_label = std::process::Command::new("rustc")
                .arg("--version")
                .output()
                .ok()
                .and_then(|o| String::from_utf8(o.stdout).ok())
                .and_then(|s| {
                    let ver = s.split_whitespace().nth(1)?;
                    Some(format!("rustc {ver} · edition 2024"))
                })
                .unwrap_or_else(|| "edition 2024".to_string());
        }
        self.rustc_label.clone()
    }

    fn chapter_jump(&mut self, dir: i32) {
        let Some(page) = &self.page else { return };
        let cur = page.path.clone();
        let mut target: Option<(PathBuf, String)> = None;
        for book in &self.index.books {
            if let Some(i) = book.chapters.iter().position(|c| book.root.join(&c.path) == cur) {
                let j = i as i32 + dir;
                if j >= 0 && (j as usize) < book.chapters.len() {
                    let c = &book.chapters[j as usize];
                    target = Some((book.root.join(&c.path), c.title.trim().to_string()));
                }
                break;
            }
        }
        if let Some((p, title)) = target {
            self.open_path(p, &title);
            self.sfx("whoosh");
        }
    }
    fn toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    fn start_update_check(&mut self, manual: bool) {
        if self.upd_rx.is_some() { return; }
        self.upd = Upd::Checking;
        self.upd_manual = manual;
        let (tx, rx) = mpsc::channel();
        self.upd_rx = Some(rx);
        std::thread::spawn(move || { let _ = tx.send(UpdMsg::Check(latest_release())); });
    }

    fn start_update_download(&mut self, url: String) {
        if self.upd_rx.is_some() { return; }
        self.upd = Upd::Downloading;
        let (tx, rx) = mpsc::channel();
        self.upd_rx = Some(rx);
        std::thread::spawn(move || { let _ = tx.send(UpdMsg::Downloaded(download_and_stage(&url))); });
    }

    fn on_update_chip(&mut self) {
        match self.upd.clone() {
            Upd::Idle | Upd::UpToDate | Upd::Failed(_) => self.start_update_check(true),
            Upd::Available { url, .. } => self.start_update_download(url),
            Upd::Ready => self.restart_app(),
            Upd::Checking | Upd::Downloading => {}
        }
    }

    fn restart_app(&mut self) {
        if let Ok(exe) = std::env::current_exe() {
            let args: Vec<String> = std::env::args().skip(1).collect();
            let _ = std::process::Command::new(exe).args(&args).spawn();
        }
        std::process::exit(0);
    }

    fn poll_updates(&mut self) {
        let mut msgs = Vec::new();
        if let Some(rx) = &self.upd_rx {
            while let Ok(m) = rx.try_recv() { msgs.push(m); }
        }
        for m in msgs {
            match m {
                UpdMsg::Check(Ok((ver, url))) => {
                    if is_newer_version(&ver, env!("CARGO_PKG_VERSION")) {
                        self.toast(format!("⬆ RustBook {ver} is available — tap the ⬆ button to update"));
                        self.upd = Upd::Available { ver, url };
                    } else {
                        self.upd = Upd::UpToDate;
                        if self.upd_manual {
                            self.toast(format!("✓ You're up to date (v{})", env!("CARGO_PKG_VERSION")));
                        }
                    }
                }
                UpdMsg::Check(Err(e)) => {
                    self.upd = Upd::Failed(e.clone());
                    if self.upd_manual { self.toast(format!("✕ Update check failed: {e}")); }
                }
                UpdMsg::Downloaded(Ok(staged)) => {
                    match replace_exe(&staged) {
                        Ok(()) => {
                            self.upd = Upd::Ready;
                            self.toast("✅ Update installed — restart RustBook to finish");
                        }
                        Err(e) => {
                            self.upd = Upd::Failed(e.clone());
                            self.toast(format!("✕ Could not install update: {e}"));
                        }
                    }
                }
                UpdMsg::Downloaded(Err(e)) => {
                    self.upd = Upd::Failed(e.clone());
                    self.toast(format!("✕ Update failed: {e}"));
                }
            }
        }
        if !matches!(self.upd, Upd::Checking | Upd::Downloading) {
            self.upd_rx = None;
        }
    }


    fn toggle_zen(&mut self, ctx: &egui::Context) {
        if !self.zen {
            self.prev_dim = Some(self.dim);
            self.dim = true;
            self.zen = true;
            self.persist();
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
            self.toast("🧘 Focus mode — just the text. F11 or Esc to exit");
        } else {
            self.zen = false;
            if let Some(d) = self.prev_dim.take() { self.dim = d; }
            self.persist();
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        }
    }


    fn sfx(&mut self, name: &str) {
        if !self.sfx_on { return; }
        if let Some(last) = self.last_sfx {
            if last.elapsed() < Duration::from_millis(30) { return; }
        }
        self.last_sfx = Some(Instant::now());
        if let Some(p) = ensure_sfx(name) {
            let _ = self.spawn_player(&p);
        }
    }

    fn sync_music(&mut self) {
        let want = self.music_on && !(self.voice_on && self.playing);
        if want {
            if let Some(ch) = &mut self.music_child {
                match ch.try_wait() {
                    Ok(Some(_)) => self.music_child = None,
                    Ok(None) => {}
                    Err(_) => self.music_child = None,
                }
            }
            let retry_ok = self.last_music_try.map(|lt| lt.elapsed() >= Duration::from_secs(2)).unwrap_or(true);
            if self.music_child.is_none() && retry_ok {
                self.last_music_try = Some(Instant::now());
                if let Some(p) = ensure_ambient() {
                    self.music_child = spawn_music_player(&p);
                }
            }
        } else if let Some(mut ch) = self.music_child.take() {
            let _ = ch.kill();
            let _ = ch.wait();
        }
    }

    fn stop_music(&mut self) {
        if let Some(mut ch) = self.music_child.take() {
            let _ = ch.kill();
            let _ = ch.wait();
        }
    }

    fn texts(&mut self) -> &HashMap<String, HashMap<String, String>> {
        if self.texts.is_none() {
            self.texts = std::fs::read_to_string(self.root.join("library/texts.json"))
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok());
        }
        self.texts.as_ref().unwrap()
    }

    // ------------------------------------------------------------- reader render
    fn reader(&mut self, ui: &mut egui::Ui) {
        let Some(page) = &self.page else { return };
        let (bg, dim_t, _faint, surface) = if self.dark {
            (self.theme.bg(), TEXT_DIM, TEXT_FAINT, SURFACE)
        } else {
            (BG_L, DIM_L, FAINT_L, SURFACE_L)
        };
        ui.painter().rect_filled(ui.max_rect(), 0.0, bg);

        let focus = self.focus;
        let focus_block = self.focus_block;
        let font = self.font;
        let dim_on = self.dim;
        let measure_w = if self.zen { 680.0 } else { self.measure.width() };
        // breathing room on each side when the measure fills the window (tighter on small screens)
        let rpad = if ui.available_width() < 560.0 { 12.0 } else { 16.0 };
        let wrap_w = (ui.available_width() - rpad * 2.0).clamp(240.0, measure_w);
        let bookmarked = self.is_bookmarked();
        // precomputed: the scroll closure borrows `page`, so no &self methods in there
        let r_faint = self.faint_c();
        let r_dim = self.dim_c();
        let r_text = self.text_c();
        let r_accent = self.accent_c();
        let mut save_click = false;
        let mut chap_open: Option<(PathBuf, String)> = None;
        let (prev_chap, next_chap) = self.chapter_neighbors();
        let hkey = (font.to_bits(), wrap_w.to_bits(), self.zen);
        if self.height_key != hkey {
            self.block_heights.clear();
            self.height_key = hkey;
        }
        let mut word_rects: Vec<Rect> = Vec::with_capacity(page.words.len());
        let pointer: Option<egui::Pos2> = ui.input(|i| i.pointer.hover_pos());
        let mut click_pos: Option<egui::Pos2> = None;
        let mut line_y = 0.0f32;

        // block -> global word indices
        let mut block_words: Vec<Vec<usize>> = vec![Vec::new(); page.blocks.len()];
        for (wi, w) in page.words.iter().enumerate() {
            block_words[w.block].push(wi);
        }

        let total_words = page.words.len().max(1);
        let pct_now = (focus as f32 / total_words as f32 * 100.0).round() as i32;
        let mins_left = (((total_words - focus.min(total_words)) as f32 / self.wpm.max(1.0)).ceil()) as i32;
        let meta_line = if wrap_w < 400.0 {
            format!("{pct_now}% · ~{mins_left} min left")
        } else {
            format!("{pct_now}% · ~{mins_left} min left · word {} of {}", focus + 1, total_words)
        };
        let scroll = ScrollArea::vertical()
            .id_salt("reader-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.set_max_width(wrap_w);
                    ui.add_space(if self.zen { 30.0 } else { 18.0 });
                    if !self.zen {
                        // Stitch reader meta row: progress left (mono), Save chapter pill right.
                        ui.horizontal(|ui| {
                            ui.set_max_width(wrap_w);
                            ui.label(RichText::new(meta_line.clone()).font(egui::FontId::new(12.0, egui::FontFamily::Monospace)).color(r_faint));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let lbl = if bookmarked { "★ Saved" } else { "☆ Save chapter" };
                                let btn = egui::Button::new(RichText::new(lbl).size(12.0).color(if bookmarked { AMBER } else { r_dim }))
                                    .fill(if self.dark { SURFACE } else { Color32::WHITE })
                                    .stroke(Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(0.55)))
                                    .corner_radius(CornerRadius::same(255));
                                if ui.add(btn).on_hover_text("Bookmark this page (Ctrl+D)").clicked() {
                                    save_click = true;
                                }
                            });
                        });
                        ui.separator();
                    }
                    ui.add_space(2.0);
                    let clip = ui.clip_rect();
                    line_y = clip.min.y + clip.height() * 0.38;
                    // focus line band (karaoke-style guide, very subtle)
                    if dim_on {
                        let band = Rect::from_min_max(
                            egui::pos2(clip.min.x, line_y - font * 0.85),
                            egui::pos2(clip.max.x, line_y + font * 0.85),
                        );
                        ui.painter().rect_filled(band, 0.0, r_accent.gamma_multiply(0.055));
                        ui.painter().hline(egui::Rangef::new(clip.min.x, clip.max.x), band.min.y, Stroke::new(1.0, r_accent.gamma_multiply(0.28)));
                        ui.painter().hline(egui::Rangef::new(clip.min.x, clip.max.x), band.max.y, Stroke::new(1.0, r_accent.gamma_multiply(0.28)));
                    }

                    for (bi, block) in page.blocks.iter().enumerate() {
                        let gwords = &block_words[bi];
                        let dist = (bi as i32 - focus_block as i32).unsigned_abs() as f32;
                        let alpha: f32 = if !dim_on {
                            1.0
                        } else if dist == 0.0 {
                            1.0
                        } else if dist == 1.0 {
                            0.78
                        } else if dist == 2.0 {
                            0.55
                        } else {
                            0.34
                        };
                        let code_block = block.kind == BlockKind::Code;
                        let (size, pad_top) = match block.kind {
                            BlockKind::Heading(1) => (font * 1.75, 30.0),
                            BlockKind::Heading(2) => (font * 1.4, 26.0),
                            BlockKind::Heading(_) => (font * 1.18, 20.0),
                            BlockKind::Code => (font * 0.82, 12.0),
                            _ => (font, 6.0),
                        };
                        // virtualization: blocks far off-screen reuse cached heights
                        // (exact same layout params) instead of rebuilding their text jobs
                        if bi != focus_block {
                            if let Some(eh) = self.block_heights.get(&bi).copied() {
                                let cur_y = ui.cursor().min.y;
                                if cur_y > clip.max.y + 240.0 || cur_y + eh + pad_top < clip.min.y - 240.0 {
                                    ui.add_space(pad_top);
                                    ui.allocate_exact_size(Vec2::new(wrap_w, eh + 4.0), egui::Sense::hover());
                                    for _ in gwords { word_rects.push(Rect::NOTHING); }
                                    continue;
                                }
                            }
                        }
                        ui.add_space(pad_top);

                        // build job; track per-global-word glyph ranges
                        let mut job = LayoutJob::default();
                        job.wrap.max_width = wrap_w - if code_block { 20.0 } else { 0.0 };
                        let mut glyph_cursor = 0usize;
                        let mut ranges: HashMap<usize, (usize, usize)> = HashMap::new();
                        job.append("", 0.0, TextFormat::default());
                        if block.kind == BlockKind::List {
                            let p = "•  ";
                            job.append(p, 0.0, TextFormat {
                                font_id: FontId::new(size, FontFamily::Proportional),
                                color: dim_t,
                                ..Default::default()
                            });
                            glyph_cursor += p.chars().count();
                        }
                        if block.kind == BlockKind::Quote {
                            let p = "❝ ";
                            job.append(p, 0.0, TextFormat {
                                font_id: FontId::new(size, FontFamily::Proportional),
                                color: RED_SOFT.gamma_multiply(alpha),
                                ..Default::default()
                            });
                            glyph_cursor += p.chars().count();
                        }
                        let mut wi_iter = gwords.iter().copied();
                        for seg in &block.segs {
                            let is_now_seg = true;
                            let _ = is_now_seg;
                            let seg_font = if code_block || seg.style == SegStyle::Code {
                                FontId::new(size, FontFamily::Monospace)
                            } else {
                                FontId::new(size, FontFamily::Proportional)
                            };
                            for token in seg.text.split_whitespace() {
                                let gi = wi_iter.next();
                                let is_focus = gi == Some(focus);
                                // Stitch: links in primary peach, inline code in tertiary cyan.
                                let inline_code = seg.style == SegStyle::Code && !code_block;
                                let base = if seg.link.is_some() {
                                    if self.dark { RED_SOFT } else { EMBER_L }
                                } else if inline_code {
                                    if self.dark { CYAN } else { EMBER_L }
                                } else if self.dark {
                                    TEXT
                                } else {
                                    TEXT_L
                                };
                                let col = if is_focus {
                                    match self.highlight {
                                        Highlight::Pill => Color32::WHITE,
                                        _ => if self.dark { RED_SOFT } else { EMBER_L },
                                    }
                                } else {
                                    base.gamma_multiply(alpha * if seg.style == SegStyle::Italic { 0.92 } else { 1.0 })
                                };
                                let start = glyph_cursor;
                                job.append(token, 0.0, TextFormat {
                                    font_id: seg_font.clone(),
                                    color: col,
                                    italics: seg.style == SegStyle::Italic,
                                    ..Default::default()
                                });
                                glyph_cursor += token.chars().filter(|c| *c != '\n').count();
                                if let Some(g) = gi {
                                    ranges.insert(g, (start, glyph_cursor));
                                }
                                // trailing space as its own (non-word) section
                                job.append(" ", 0.0, TextFormat {
                                    font_id: seg_font.clone(),
                                    color: col,
                                    ..Default::default()
                                });
                                glyph_cursor += 1;
                            }
                        }
                        if code_block {
                            // newlines between lines: represented via separate segs already flattened;
                            // add explicit breaks by rebuilding handled in parser (spaces) — fine.
                        }
                        let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
                        let h = galley.size().y.max(size * 1.4);
                        self.block_heights.insert(bi, h);
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(wrap_w, h + 4.0), Sense::click());
                        if resp.clicked() {
                            click_pos = ui.input(|i| i.pointer.interact_pos());
                        }
                        let origin = rect.min + Vec2::new(if code_block { 10.0 } else { 0.0 }, 2.0);
                        if code_block {
                            ui.painter().rect_filled(
                                Rect::from_min_max(origin - Vec2::new(10.0, 4.0), origin + Vec2::new(wrap_w - 2.0, h + 6.0)),
                                10.0,
                                surface,
                            );
                        }
                        if block.kind == BlockKind::Quote {
                            ui.painter().rect_filled(
                                Rect::from_min_max(origin - Vec2::new(8.0, 0.0), egui::pos2(origin.x - 4.0, origin.y + h)),
                                2.0,
                                r_accent.gamma_multiply(0.7 * alpha),
                            );
                        }
                        // glyph rects (flattened in reading order)
                        let glyph_rects: Vec<Rect> = glyph_rects_of(&galley, origin);
                        // focus highlight behind the lit word (Settings → style)
                        if gwords.contains(&focus) {
                            if let Some(&(a, b)) = ranges.get(&focus) {
                                if let Some(r) = union_range(&glyph_rects, a, b) {
                                    let accent = r_accent;
                                    let pulse = if self.playing && !self.reduce_motion {
                                        let tt = ui.ctx().input(|i| i.time);
                                        (0.5 + 0.5 * (tt * 4.0).sin()) as f32
                                    } else { 0.35 };
                                    match self.highlight {
                                        Highlight::Pill => {
                                            let glow = r.expand(4.0 + pulse * 4.0);
                                            ui.painter().rect_filled(glow, 9.0, accent.gamma_multiply(0.10 + 0.10 * pulse));
                                            let pill = r.expand2(Vec2::new(4.0, 1.5 + pulse * 0.8));
                                            ui.painter().rect_filled(pill, 7.0, accent);
                                            let shadow = Rect::from_min_max(pill.min + Vec2::new(0.0, 2.0), pill.max + Vec2::new(0.0, 2.0));
                                            ui.painter().rect_filled(shadow, 6.0, accent.gamma_multiply(0.25));
                                        }
                                        Highlight::Underline => {
                                            let tint = r.expand2(Vec2::new(3.0, 1.0));
                                            ui.painter().rect_filled(tint, 6.0, accent.gamma_multiply(0.14));
                                            let y = r.max.y + 2.0;
                                            ui.painter().hline(egui::Rangef::new(r.min.x - 2.0, r.max.x + 2.0), y, Stroke::new(2.0, accent));
                                        }
                                        Highlight::Tint => {
                                            let tint = r.expand2(Vec2::new(4.0, 1.5));
                                            ui.painter().rect_filled(tint, 7.0, accent.gamma_multiply(0.22 + 0.06 * pulse));
                                        }
                                    }
                                }
                            }
                        }
                        ui.painter().galley(origin, galley, TEXT);
                        // record this block's word rects in global order
                        for &g in gwords {
                            let r = ranges
                                .get(&g)
                                .and_then(|&(a, b)| union_range(&glyph_rects, a, b))
                                .unwrap_or(Rect::NOTHING);
                            word_rects.push(r);
                        }
                    }
                    // Stitch chapter footer: ← prev chapter · next chapter →
                    if !self.zen && (prev_chap.is_some() || next_chap.is_some()) {
                        ui.add_space(28.0);
                        ui.separator();
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.set_max_width(wrap_w);
                            if let Some((p, t)) = &prev_chap {
                                if ui.button(RichText::new(format!("← {}", t.chars().take(28).collect::<String>())).size(14.0).color(r_dim))
                                    .on_hover_text("Previous chapter ([)")
                                    .clicked()
                                {
                                    chap_open = Some((p.clone(), t.clone()));
                                }
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if let Some((p, t)) = &next_chap {
                                    let btn = egui::Button::new(RichText::new(format!("{} →", t.chars().take(28).collect::<String>())).size(14.0).color(r_text))
                                        .fill(if self.dark { SURFACE } else { Color32::WHITE })
                                        .stroke(Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(0.55)))
                                        .corner_radius(CornerRadius::same(255));
                                    if ui.add(btn).on_hover_text("Next chapter (])").clicked() {
                                        chap_open = Some((p.clone(), t.clone()));
                                    }
                                }
                            });
                        });
                    }
                    ui.add_space(120.0);

                    // pin focus word to the line (play / arrows / click)
                    if self.pin_pending {
                        if let Some(r) = word_rects.get(focus) {
                            if r.is_finite() && r.width() > 0.0 {
                                let delta = r.center().y - line_y;
                                if delta.abs() > 3.0 {
                                    ui.scroll_with_delta(Vec2::new(0.0, -delta));
                                }
                            }
                        }
                        self.pin_pending = false;
                    }
                });
            });

        self.line_y = line_y;
        if save_click {
            self.toggle_bookmark();
            return;
        }
        if let Some((p, t)) = chap_open {
            self.open_path(p, &t);
            return;
        }
        // click a word -> it becomes the lit word (link word -> open it)
        if let Some(pos) = click_pos.or_else(|| if ui.input(|i| i.pointer.primary_clicked() && i.pointer.hover_pos().is_some()) { pointer } else { None }) {
            if let Some(wi) = word_rects.iter().position(|r| r.is_finite() && r.contains(pos)) {
                if let Some(link) = page.words.get(wi).and_then(|w| w.link.clone()) {
                    if link.starts_with("http") {
                        ui.ctx().open_url(egui::OpenUrl { url: link, new_tab: false });
                    } else if !link.starts_with('#') {
                        let dest = page.path.parent().map(|p| p.join(link.split('#').next().unwrap_or("")));
                        if let Some(d) = dest {
                            if d.exists() {
                                self.open_path(d, "");
                                return;
                            }
                        }
                    }
                }
                self.set_focus(wi, false);
                self.playing = false;
            }
        }
        self.word_rects = word_rects;

        // user scrolled? -> move the lit word to the focus line (only source of truth update)
        let off = scroll.state.clamped_offset().y;
        if self.prev_offset >= 0.0 && (off - self.prev_offset).abs() > 0.5 && !self.playing {
            if let Some(wi) = selfocus_at_line(&self.word_rects, self.line_y) {
                self.focus = wi;
                if let Some(p) = &self.page {
                    self.focus_block = p.words[wi].block;
                }
            }
        }
        self.prev_offset = off;
        let _ = bg;
    }

    fn player_bar(&mut self, ui: &mut egui::Ui) {
        let (title, prog) = if let Some(p) = &self.page {
            (format!("{} · {}", p.title, p.words.len().max(1)), self.focus as f32 / p.words.len().max(1) as f32)
        } else {
            (String::new(), 0.0)
        };
        let mut toggle = false;
        let mut wpm = self.wpm;
        let mut step: i32 = 0;
        let mut para: i32 = 0;
        let mut font_delta: i32 = 0;
        let mut seek: Option<f32> = None;
        let mut chap_step: i32 = 0;
        let bar_pad: i8 = if ui.available_width() < 700.0 { 8 } else { 16 };
        Frame::new()
            .fill(match self.theme {
                Theme::EditorialDark => SURFACE,
                Theme::Obsidian => Color32::from_rgb(10, 10, 14),
                Theme::WarmPaper => SURFACE_L,
            })
            .stroke(Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(0.5)))
            .shadow(egui::epaint::Shadow { offset: [0, -6], blur: 24, spread: 0, color: Color32::from_black_alpha(90) })
            .inner_margin(egui::Margin::symmetric(bar_pad, 6))
            .show(ui, |ui| {
                let tnow = ui.ctx().input(|i| i.time);
                glass_glow(ui.painter(), ui.max_rect(), tnow, self.dark, self.liquid && !self.reduce_motion, 0.8);
                ui.set_width(ui.available_width());
                // progress hairline (click to seek)
                let words_total = self.page.as_ref().map(|p| p.words.len()).unwrap_or(0);
                let (pr, presp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 8.0), Sense::click());
                let presp = presp.on_hover_text(format!("{title} — {} words", words_total));
                let painter = ui.painter();
                painter.rect_filled(pr, 4.0, if self.dark { SURFACE_HIGHEST } else { SURFACE_L });
                let fill = Rect::from_min_max(pr.min, egui::pos2(pr.min.x + pr.width() * prog, pr.max.y));
                painter.rect_filled(fill, 4.0, self.accent_c());
                if prog > 0.0 {
                    let head = egui::pos2(pr.min.x + pr.width() * prog, pr.center().y);
                    painter.circle_filled(head, 5.0, self.accent_c());
                    painter.circle_filled(head, 2.2, Color32::WHITE);
                }
                if presp.clicked() {
                    if let Some(p) = presp.interact_pointer_pos() {
                        seek = Some(((p.x - pr.min.x) / pr.width()).clamp(0.0, 1.0));
                    }
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.set_width(ui.available_width());
                    let dark_c = self.dark;
                    let txt_c = if dark_c { TEXT } else { TEXT_L };
                    let gf = if dark_c { SURFACE_HIGH } else { Color32::WHITE };
                    let avail0 = ui.available_width();
                    let bs: f32 = if avail0 > 760.0 { 36.0 } else { 32.0 };
                    let ps: f32 = if avail0 > 760.0 { 46.0 } else { 40.0 };
                    let b = |ui: &mut egui::Ui, label: &str, tip: &str| {
                        let btn = egui::Button::new(RichText::new(label).size(14.0).color(txt_c))
                            .fill(gf)
                            .corner_radius(CornerRadius::same(255));
                        let r = ui.add_sized(Vec2::new(bs, bs), btn).on_hover_text(tip);
                        r.clicked()
                    };
                    // Stitch transport order: chapter · paragraph · word · play · word · paragraph · chapter
                    if avail0 > 900.0 && b(ui, "«", "Previous chapter ([)") { chap_step = -1; }
                    if b(ui, "|◀", "Previous paragraph (↑)") { para = -1; }
                    if b(ui, "◀", "Previous word (←)") { step = -1; }
                    let play_label = if self.playing { "❚❚" } else { "▶" };
                    let play = egui::Button::new(
                        RichText::new(play_label).size(16.0).color(if self.dark { ON_EMBER } else { Color32::WHITE }),
                    )
                    .fill(self.accent_c())
                    .corner_radius(CornerRadius::same(255));
                    if ui.add_sized(Vec2::new(ps, ps), play).on_hover_text("Play / pause the moving focus word (Space)").clicked() {
                        toggle = true;
                    }
                    if b(ui, "▶", "Next word (→)") { step = 1; }
                    if b(ui, "▶|", "Next paragraph (↓)") { para = 1; }
                    if avail0 > 900.0 && b(ui, "»", "Next chapter (])") { chap_step = 1; }
                    ui.separator();
                    // title cell: painter-drawn in a fixed slice, can never overlap neighbours
                    let avail_now = ui.available_width();
                    let tw = if avail_now > 620.0 { (avail_now * 0.30).clamp(80.0, 260.0) } else { 0.0 };
                    if tw > 0.0 {
                        let (trect, _) = ui.allocate_exact_size(Vec2::new(tw, 36.0), Sense::hover());
                        let maxchars = (tw / 6.5) as usize;
                        let short: String = title.chars().take(maxchars).collect();
                        let short = if title.chars().count() > maxchars { format!("{short}…") } else { short };
                        let tcol = if self.dark { TEXT_DIM } else { DIM_L };
                        let tjob = LayoutJob::simple(short, FontId::new(13.0, FontFamily::Proportional), tcol, tw);
                        let tg = ui.ctx().fonts_mut(|f| f.layout_job(tjob));
                        ui.painter().galley(trect.min + Vec2::new(2.0, 10.0), tg, tcol);
                    }
                    ui.label(RichText::new(format!("{:.0}%", prog * 100.0)).font(egui::FontId::new(12.5, egui::FontFamily::Monospace)).color(self.dim_c()))
                        .on_hover_text(format!("{} words into this page", (prog * words_total as f32) as usize));
                    let slider_w = if avail_now > 760.0 { 150.0 } else if avail_now > 560.0 { 110.0 } else { 84.0 };
                    ui.add_sized(Vec2::new(slider_w, 32.0), egui::Slider::new(&mut wpm, 60.0..=420.0).show_value(false))
                        .on_hover_text("Reading speed");
                    ui.label(RichText::new(format!("{wpm:.0} wpm")).font(egui::FontId::new(12.5, egui::FontFamily::Monospace)).color(self.dim_c()))
                        .on_hover_text("Focus words per minute");
                    if self.tts_available && !self.voices.is_empty() {
                        let cur_label = self.voices[self.voice_idx].1.split('·').next().unwrap_or("Voice").trim().to_string();
                        let mut chosen: Option<usize> = None;
                        ui.menu_button(RichText::new(format!("{cur_label} ▾")).size(13.0), |ui| {
                            ui.label(RichText::new("AI narrator — pick a voice (tiny local models, fully offline)").size(12.0).color(TEXT_FAINT));
                            for (i, (_, label, _)) in self.voices.iter().enumerate() {
                                let mark = if i == self.voice_idx { "● " } else { "○ " };
                                if ui.button(RichText::new(format!("{mark}{label}")).size(13.0)).clicked() { chosen = Some(i); }
                            }
                        }).response.on_hover_text("Choose narrator: Ryan ♂ warm male or Lily ♀ clear female (tiny on-device AI models)");
                        if let Some(i) = chosen { self.set_voice(i); }
                    }
                    let v_enabled = self.tts_available;
                    let v_btn = egui::Button::new(RichText::new("Voice").size(13.0).color(if v_enabled { if self.voice_on { RED_SOFT } else { txt_c } } else { TEXT_FAINT }))
                        .fill(if self.voice_on { self.accent_c().gamma_multiply(0.28) } else { gf })
                        .corner_radius(CornerRadius::same(255));
                    let v_tip = if v_enabled { "Human-like AI narration (tiny local neural voice) synced to the lit word — V" } else { "AI voice models not installed in tts/" };
                    if ui.add(v_btn).on_hover_text(v_tip).clicked() { self.toggle_voice(); }
                    let dim_lbl = if avail_now > 760.0 { if self.dim { "◎ focused" } else { "◎ focus" } } else { "◎" };
                    let dim_btn = egui::Button::new(RichText::new(dim_lbl).size(13.0).color(if self.dim { RED_SOFT } else { txt_c }))
                        .fill(if self.dim { self.accent_c().gamma_multiply(0.28) } else { gf })
                        .corner_radius(CornerRadius::same(255));
                    if ui.add(dim_btn).on_hover_text("Dim everything but the focus block (F)").clicked() {
                        self.dim = !self.dim;
                    }
                    let ghost = |ui: &mut egui::Ui, label: &str, tip: &str| {
                        let btn = egui::Button::new(RichText::new(label).size(14.0).color(txt_c))
                            .fill(gf)
                            .corner_radius(CornerRadius::same(255));
                        ui.add_sized(Vec2::new(32.0, 32.0), btn).on_hover_text(tip).clicked()
                    };
                    if avail_now > 640.0 {
                        if ghost(ui, "A−", "Smaller text (−)") { font_delta = -1; }
                        if ghost(ui, "A+", "Bigger text (+)") { font_delta = 1; }
                    }
                    if avail_now > 760.0 {
                        // chapter steppers now flank the transport (Stitch order)
                    }
                });
                            });
        if let Some(f) = seek {
            if let Some(p) = &self.page {
                self.set_focus((f * p.words.len() as f32) as usize, true);
            }
        }
        if step != 0 && self.focus > 0 || step > 0 {
            self.playing = false;
            let n = self.focus as i32 + step;
            self.set_focus(n.max(0) as usize, true);
        }
        if para != 0 {
            self.para_jump(para);
        }
        if font_delta != 0 {
            self.font = (self.font + font_delta as f32).clamp(14.0, 30.0);
            self.persist();
        }
        if (wpm - self.wpm).abs() > 0.5 {
            self.wpm = wpm;
            self.persist();
        }
        if chap_step != 0 { self.chapter_jump(chap_step); }
        if toggle {
            self.toggle_play();
        }
    }
}

/// Responsive page padding (per side) for a given viewport width.
fn page_padding(viewport_w: f32) -> f32 {
    if viewport_w < 560.0 { 12.0 } else if viewport_w < 900.0 { 24.0 } else { 32.0 }
}

/// Library grid columns: as many as fit at a 252px minimum card width, max 3.
fn grid_cols(page_w: f32, gap: f32) -> f32 {
    ((page_w + gap) / (252.0 + gap)).floor().clamp(1.0, 3.0)
}

/// Truncate `text` with an ellipsis so it wraps to at most `max_lines`
/// lines at `max_width` (card titles/blurbs must never collide).
fn fit_lines(ctx: &egui::Context, text: &str, font_id: FontId, max_width: f32, max_lines: usize) -> String {
    if max_lines == 0 || max_width <= 0.0 { return String::new(); }
    let rows_of = |s: &str| -> usize {
        let job = LayoutJob::simple(s.to_string(), font_id.clone(), Color32::WHITE, max_width);
        ctx.fonts_mut(|f| f.layout_job(job)).rows.len()
    };
    if rows_of(text) <= max_lines { return text.to_string(); }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let cand: String = chars[..mid].iter().collect::<String>() + "…";
        if rows_of(&cand) <= max_lines { lo = mid; } else { hi = mid - 1; }
    }
    chars[..lo].iter().collect::<String>() + "…"
}

/// Stitch card categories: (footer label, accent, tinted-tile glyph).
/// rustdoc APIs are cyan, the unsafe/guide/tooling books amber, the rest ember.
fn book_category(title: &str, kind: &str) -> (&'static str, Color32, &'static str) {
    let t = title.to_lowercase();
    if kind == "rustdoc" {
        return ("rustdoc", CYAN, "ƒ");
    }
    if t.contains("nomicon") {
        ("Unsafe & FFI", AMBER, "◆")
    } else if t.contains("edition guide") {
        ("Guide", AMBER, "↺")
    } else if t.contains("embedded") {
        ("Embedded", AMBER, "▦")
    } else if t.contains("cargo book") {
        ("Tooling", AMBER, "▣")
    } else if t.contains("reference") {
        ("Specification", EMBER, "§")
    } else if t.contains("rust by example") || t.contains("rust-by-example") {
        ("Core Book", EMBER, ">_")
    } else {
        ("Core Book", EMBER, "T")
    }
}

fn i_key_v(ctx: &egui::Context) -> bool { ctx.input(|i| i.key_pressed(Key::V)) }
fn voice_label(stem: &str) -> String {
    if stem.contains("ryan") { "Ryan · male ⭐".into() }
    else if stem.contains("ljspeech") { "Lily · female".into() }
    else { stem.trim_start_matches("en_US-").trim_start_matches("en_GB-").replace('-', " · ").into() }
}
fn glyph_rects_of(galley: &egui::Galley, origin: egui::Pos2) -> Vec<Rect> {
    let mut out = Vec::new();
    for row in &galley.rows {
        let y = origin.y + row.pos.y;
        let h = if row.size.y > 1.0 { row.size.y } else { 20.0 };
        for g in &row.glyphs {
            out.push(Rect::from_min_size(
                egui::pos2(origin.x + row.pos.x + g.pos.x, y),
                Vec2::new(g.advance_width.max(1.0), h),
            ));
        }
    }
    out
}
fn union_range(rects: &[Rect], a: usize, b: usize) -> Option<Rect> {
    if a >= rects.len() || b <= a {
        return None;
    }
    let b = b.min(rects.len());
    let mut r = rects[a];
    for x in &rects[a + 1..b] {
        r = r.union(*x);
    }
    Some(r)
}
fn selfocus_at_line(rects: &[Rect], line_y: f32) -> Option<usize> {
    rects.iter().position(|r| r.is_finite() && r.width() > 0.0 && r.max.y >= line_y)
}

/// Soft coloured glow blobs behind the glass panels (concentric alpha rings).
fn glass_glow(painter: &egui::Painter, rect: Rect, time: f64, dark: bool, animate: bool, gain: f32) {
    // Slow-drifting liquid blobs. Motion is deliberately glacial (20-40s cycles)
    // and alphas are capped low, especially away from the corners, so the text
    // column in the middle always sits on near-flat background: magic, not noise.
    let tt = if animate { time } else { 0.0 };
    let t = tt as f32;
    let peak = (if dark { 0.050 } else { 0.026 }) * gain;
    let blobs: [(egui::Pos2, f32, Color32, f32); 3] = [
        (
            egui::pos2(rect.max.x - 40.0 + (t * 0.13).sin() * 70.0, rect.min.y - 20.0 + (t * 0.09).cos() * 46.0),
            285.0 + (t * 0.05).sin() * 32.0,
            RED, 1.0,
        ),
        (
            egui::pos2(rect.min.x + 30.0 + (t * 0.10 + 1.7).cos() * 58.0, rect.max.y + 20.0 + (t * 0.07 + 0.6).sin() * 44.0),
            325.0 + (t * 0.04 + 2.0).cos() * 38.0,
            Color32::from_rgb(96, 64, 190), 1.0,
        ),
        (
            egui::pos2(rect.center().x + (t * 0.06 + 3.1).sin() * 140.0, rect.min.y - 70.0),
            250.0 + (t * 0.045 + 1.0).sin() * 28.0,
            Color32::from_rgb(255, 122, 61), 0.55,
        ),
    ];
    let steps = 18;
    for (c, r, col, w) in blobs {
        for i in (0..steps).rev() {
            let f = 1.0 - (i as f32) * (1.0 / steps as f32) * 0.94;
            let fade = ((steps - i) as f32 / steps as f32).powf(2.2);
            // tiny per-ring shimmer so the edge feels liquid rather than stepped
            let shimmer = egui::vec2((t * 0.21 + i as f32 * 0.55).sin() * 3.0, (t * 0.17 + i as f32 * 0.4).cos() * 3.0);
            painter.circle_filled(c + shimmer, r * f, col.gamma_multiply(peak * w * fade));
        }
    }
}
fn glass_fill(dark: bool, alpha: u8) -> Color32 {
    if dark { Color32::from_rgba_unmultiplied(33, 30, 38, alpha) } else { Color32::from_rgba_unmultiplied(255, 255, 255, alpha) }
}

/// Register the bundled Stitch families (Albert Sans / Inter Tight /
/// Spline Sans Mono, OFL — assets/fonts/) ahead of egui's defaults so
/// headings, UI text and code use them wherever bundled fonts load.
fn install_stitch_fonts(ctx: &egui::Context) {
    let mut defs = egui::FontDefinitions::default();
    defs.font_data.insert("Albert Sans".into(), Arc::new(egui::FontData::from_static(include_bytes!("../assets/fonts/AlbertSans.ttf"))));
    defs.font_data.insert("Inter Tight".into(), Arc::new(egui::FontData::from_static(include_bytes!("../assets/fonts/InterTight.ttf"))));
    defs.font_data.insert("Spline Sans Mono".into(), Arc::new(egui::FontData::from_static(include_bytes!("../assets/fonts/SplineSansMono.ttf"))));
    let prop = defs.families[&FontFamily::Proportional].clone();
    defs.families.insert(
        FontFamily::Proportional,
        ["Albert Sans".to_string(), "Inter Tight".to_string()].into_iter().chain(prop).collect(),
    );
    let mono = defs.families[&FontFamily::Monospace].clone();
    defs.families.insert(
        FontFamily::Monospace,
        ["Spline Sans Mono".to_string()].into_iter().chain(mono).collect(),
    );
    ctx.set_fonts(defs);
}

fn apply_visuals(ctx: &egui::Context, theme: Theme) {
    let dark = theme.is_dark();
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    let accent = theme.accent();
    v.panel_fill = theme.bg();
    v.window_fill = match theme {
        Theme::WarmPaper => Color32::from_rgb(250, 246, 238),
        _ => SURFACE_CONTAINER,
    };
    v.extreme_bg_color = match theme {
        Theme::WarmPaper => SURFACE_L,
        Theme::EditorialDark => SURFACE_LOWEST,
        Theme::Obsidian => Color32::BLACK,
    };
    v.override_text_color = Some(if dark { TEXT } else { TEXT_L });
    v.selection.bg_fill = accent.gamma_multiply(0.45);
    v.hyperlink_color = if dark { RED_SOFT } else { EMBER_L };
    let r = CornerRadius::same(12);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = r;
        w.bg_fill = if dark { SURFACE_HIGH } else { Color32::from_rgb(255, 255, 255) };
        w.weak_bg_fill = if dark { SURFACE } else { SURFACE_L };
        w.bg_stroke = Stroke::new(1.0, if dark { OUTLINE_VAR.gamma_multiply(0.55) } else { Color32::from_rgba_unmultiplied(90, 70, 60, 60) });
    }
    v.widgets.hovered.bg_fill = if dark { SURFACE_HIGHEST } else { Color32::WHITE };
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, if dark { OUTLINE_VAR } else { Color32::from_rgba_unmultiplied(90, 70, 60, 90) });
    v.widgets.active.bg_fill = accent;
    ctx.set_visuals(v);
}

impl App {
    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let tnow = ui.ctx().input(|i| i.time);
        glass_glow(ui.painter(), ui.max_rect(), tnow, self.dark, self.liquid && !self.reduce_motion, 0.55);
        let q = self.query.trim().to_lowercase();
        egui::ScrollArea::vertical().id_salt("side").auto_shrink([false, false]).show(ui, |ui| {
            // Stitch sidebar header: OFFLINE LIBRARY + book-count chip.
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("OFFLINE LIBRARY").size(11.0).color(self.faint_c()));
                    ui.label(RichText::new("read at the speed of focus").size(12.0).color(self.dim_c()));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    Frame::new()
                        .fill(if self.dark { SURFACE } else { SURFACE_L })
                        .stroke(Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(0.6)))
                        .corner_radius(CornerRadius::same(255))
                        .inner_margin(egui::Margin::symmetric(8, 2))
                        .show(ui, |ui| {
                            ui.label(RichText::new(format!("{} books", self.index.books.len())).font(egui::FontId::new(12.0, egui::FontFamily::Monospace)).color(self.dim_c()));
                        });
                });
            });
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(2.0);
            if !self.bookmarks.is_empty() {
                egui::CollapsingHeader::new(RichText::new(format!("🔖 Bookmarks ({})", self.bookmarks.len())).size(14.0))
                    .default_open(true)
                    .show(ui, |ui| {
                        let bms = self.bookmarks.clone();
                        for bm in &bms {
                            if ui.button(RichText::new(&bm.title).size(13.0)).clicked() {
                                let (p, t) = (bm.path.clone(), bm.title.clone());
                                self.open_path(p, &t);
                                return;
                            }
                        }
                    });
                ui.separator();
            }
            if !q.is_empty() {
                if ui.label(RichText::new(format!("🔎 “{q}”")).color(TEXT_DIM).size(13.0)).clicked() {}
                if self.search_q != q {
                    let t0 = Instant::now();
                    let mut hits: Vec<(String, String, PathBuf, String)> = Vec::new();
                    for book in &self.index.books {
                        for c in &book.chapters {
                            if hits.len() >= 40 { break; }
                            if c.title.to_lowercase().contains(&q) {
                                hits.push((book.title.clone(), c.title.trim().into(), book.root.join(&c.path), String::new()));
                            }
                        }
                    }
                    self.texts();
                    if self.search_lower.is_none() {
                        let mut lower: HashMap<String, String> = HashMap::new();
                        if let Some(tmap) = &self.texts {
                            for (bid, pages) in tmap {
                                for (rel, text) in pages {
                                    lower.insert(format!("{bid}\0{rel}"), text.to_lowercase());
                                }
                            }
                        }
                        self.search_lower = Some(lower);
                    }
                    let texts_map = self.texts.as_ref().unwrap();
                    let lower_map = self.search_lower.as_ref().unwrap();
                    'outer: for book in &self.index.books {
                        if book.kind != "book" { continue; }
                        let Some(pages) = texts_map.get(&book.id) else { continue };
                        for (rel, text) in pages {
                            if hits.len() >= 60 { break 'outer; }
                            let low = lower_map.get(&format!("{}\0{rel}", book.id)).map(|s| s.as_str()).unwrap_or("");
                            if let Some(i) = low.find(&q) {
                                let title = book
                                    .chapters
                                    .iter()
                                    .find(|c| c.path == *rel)
                                    .map(|c| c.title.trim().to_string())
                                    .unwrap_or_else(|| rel.clone());
                                let snip = text.get(i.saturating_sub(60)..(i + 110).min(text.len())).unwrap_or("").to_string();
                                hits.push((book.title.clone(), title, book.root.join(rel), snip));
                            }
                        }
                    }
                    if std::env::var_os("RUSTBOOK_DEBUG").is_some() {
                        eprintln!("[search] {:?} -> {} hits in {:?}", q, hits.len(), t0.elapsed());
                    }
                    self.search_hits = hits;
                    self.search_q = q.clone();
                }
                let hits = self.search_hits.clone();
                if hits.is_empty() {
                    ui.label(RichText::new("No hits — std/core use their own search box on the page.").color(TEXT_FAINT).size(12.0));
                }
                for (btitle, title, path, snip) in hits {
                    let label = if snip.is_empty() {
                        format!("{title}\n{btitle}")
                    } else {
                        format!("{title}\n…{snip}…")
                    };
                    if ui.button(RichText::new(label).size(12.5)).clicked() {
                        self.open_path(path, &title);
                        return;
                    }
                }
                return;
            }
            for book in self.index.books.clone() {
                // Stitch tree row: title left, mono count (or % read) right.
                let tail = match self.book_progress_pct(&book) {
                    Some(p) if self.page.as_ref().is_some_and(|p| p.path.starts_with(&book.root)) => format!("{p}%"),
                    _ => format!("{}", book.chapters.len().max(1)),
                };
                let head = format!("{} · {tail}", book.title);
                let open = self.page.as_ref().is_some_and(|p| p.path.starts_with(&book.root));
                egui::CollapsingHeader::new(RichText::new(head).size(13.0).color(self.dim_c()))
                    .default_open(open)
                    .show(ui, |ui| {
                        if !book.blurb.is_empty() {
                            ui.label(RichText::new(&book.blurb).color(TEXT_FAINT).size(11.5));
                        }
                        if book.chapters.is_empty() {
                            if ui.button(RichText::new("Open book →").size(13.0)).clicked() {
                                self.open_path(book.root.join(&book.entry), &book.title);
                                return;
                            }
                        }
                        for c in &book.chapters {
                            let cur = self.page.as_ref().is_some_and(|p| p.path == book.root.join(&c.path));
                            let lbl = if cur { format!("▶ {}", c.title.trim()) } else { c.title.trim().to_string() };
                            let accent = self.accent_c();
                            let txt = if cur { RED_SOFT } else { self.dim_c() };
                            let mut btn = egui::Button::new(RichText::new(lbl).size(12.5).color(txt))
                                .corner_radius(CornerRadius::same(8));
                            if cur {
                                btn = btn.fill(accent.gamma_multiply(0.18)).stroke(Stroke::new(1.0, accent.gamma_multiply(0.35)));
                            } else {
                                btn = btn.fill(Color32::TRANSPARENT);
                            }
                            if ui.add_sized(Vec2::new(ui.available_width(), 26.0), btn).clicked() {
                                self.open_path(book.root.join(&c.path), &c.title);
                                return;
                            }
                        }
                    });
            }
        });
    }

    fn home(&mut self, ui: &mut egui::Ui) {
        let rustc_label = self.rustc_label();
        let mut dup_changed = false;
        egui::ScrollArea::vertical().id_salt("home").auto_shrink([false, false]).show(ui, |ui| {
            let mut open: Option<(PathBuf, String)> = None;
            // ---- Stitch hero: chip + display title left, Continue/Surprise right ----
            let clip_w = ui.clip_rect().width();
            let page_w = (clip_w - page_padding(clip_w) * 2.0).clamp(260.0, 1120.0);
            let display_sz = if page_w < 560.0 { 30.0 } else { 40.0 };
            ui.vertical_centered(|ui| {
                ui.set_max_width(page_w);
                ui.add_space(if page_w < 560.0 { 20.0 } else { 32.0 });
                // hero actions, shared by the wide (right-aligned) and narrow (stacked) layouts
                let hero_actions = |ui: &mut egui::Ui, open: &mut Option<(PathBuf, String)>| {
                    let dice = egui::Button::new(RichText::new("⚄ Surprise me").size(14.0).color(self.text_c()))
                        .fill(if self.dark { SURFACE_HIGH } else { Color32::WHITE })
                        .stroke(Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(0.6)))
                        .corner_radius(CornerRadius::same(255));
                    if ui.add(dice).on_hover_text("Open a random chapter — serendipity mode").clicked() {
                        if let Some(x) = self.random_chapter() { *open = Some(x); }
                    }
                    if let Some((path, title, book)) = self.continue_info() {
                        let pct = self.index.books.iter().find(|b| b.title == book).and_then(|b| self.book_progress_pct(b));
                        let lbl = match pct {
                            Some(p) if !book.is_empty() => format!("▶ Continue: {} ({p}%)", book.trim_end_matches(" (rustup)")),
                            _ => "▶ Continue".to_string(),
                        };
                        let on_accent = if self.dark { ON_EMBER } else { Color32::WHITE };
                        let btn = egui::Button::new(RichText::new(lbl).size(14.0).strong().color(on_accent))
                            .fill(self.accent_c()).corner_radius(CornerRadius::same(255));
                        if ui.add(btn).on_hover_text(format!("{title} · {book} — resume where you left off (Space)")).clicked() {
                            *open = Some((path, title.clone()));
                        }
                    } else if let Some(first_book) = self.index.books.iter().find(|b| b.kind == "book") {
                        let p = first_book.chapters.first().map(|c| first_book.root.join(&c.path)).unwrap_or_else(|| first_book.root.join(&first_book.entry));
                        let on_accent = if self.dark { ON_EMBER } else { Color32::WHITE };
                        let btn = egui::Button::new(RichText::new("▶ Start reading").size(14.0).strong().color(on_accent))
                            .fill(self.accent_c()).corner_radius(CornerRadius::same(255));
                        if ui.add(btn).on_hover_text(first_book.title.clone()).clicked() { *open = Some((p, first_book.title.clone())); }
                    }
                };
                ui.horizontal(|ui| {
                    ui.set_max_width(page_w);
                    ui.vertical(|ui| {
                        ui.set_max_width(page_w.min(620.0));
                        ui.horizontal(|ui| {
                            let accent = self.accent_c();
                            Frame::new()
                                .fill(accent.gamma_multiply(0.15))
                                .stroke(Stroke::new(1.0, accent.gamma_multiply(0.35)))
                                .corner_radius(CornerRadius::same(255))
                                .inner_margin(egui::Margin::symmetric(10, 3))
                                .show(ui, |ui| {
                                    ui.label(RichText::new("● Offline Rust Library").size(12.0).color(if self.dark { RED_SOFT } else { EMBER_L }));
                                });
                            ui.label(RichText::new(rustc_label.clone()).font(egui::FontId::new(12.0, egui::FontFamily::Monospace)).color(self.faint_c()));
                        });
                        ui.add_space(6.0);
                        ui.label(RichText::new("RustBook").size(display_sz).strong().color(self.text_c()));
                        ui.label(
                            RichText::new("Pick a book, press Space, and read with the moving word. Use ← → to step words, ↑ ↓ for paragraphs, or F for focus mode.")
                                .size(14.0)
                                .color(self.dim_c()),
                        );
                    });
                    if page_w > 880.0 {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            hero_actions(ui, &mut open);
                        });
                    }
                });
                if page_w <= 880.0 {
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            hero_actions(ui, &mut open);
                        });
                    });
                }
                ui.add_space(24.0);
            });
            // update banner + filter chips (same width-capped column as the cards)
            {
                let avail_w = page_w;
                ui.vertical_centered(|ui| {
                    ui.set_max_width(avail_w);
                    let upd_now = self.upd.clone();
                    match &upd_now {
                        Upd::Available { ver, url } if self.upd_dismissed != *ver => {
                            ui.add_space(8.0);
                            Frame::new()
                                .fill(if self.dark { Color32::from_white_alpha(14) } else { Color32::WHITE })
                                .stroke(Stroke::new(1.0, RED.gamma_multiply(0.7)))
                                .corner_radius(CornerRadius::same(16))
                                .inner_margin(egui::Margin::same(12))
                                .show(ui, |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(RichText::new(format!("🎉 RustBook {ver} is available")).size(14.0).strong());
                                        let b = egui::Button::new(RichText::new("⬆ Update now").size(13.0).strong().color(Color32::WHITE))
                                            .fill(RED).corner_radius(CornerRadius::same(255));
                                        if ui.add(b).clicked() { self.start_update_download(url.clone()); }
                                        if ui.button(RichText::new("Later").size(13.0)).clicked() { self.upd_dismissed = ver.clone(); }
                                    });
                                });
                        }
                        Upd::Ready => {
                            ui.add_space(8.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new("✅ Update installed —").size(14.0).strong());
                                let b = egui::Button::new(RichText::new("↻ Restart RustBook").size(13.0).strong().color(Color32::WHITE))
                                    .fill(RED).corner_radius(CornerRadius::same(255));
                                if ui.add(b).clicked() { self.restart_app(); }
                            });
                        }
                        Upd::Checking => { ui.add_space(6.0); ui.horizontal(|ui| { ui.spinner(); ui.label(RichText::new("Checking for updates…").size(12.0).color(TEXT_FAINT)); }); }
                        Upd::Downloading => { ui.add_space(6.0); ui.horizontal(|ui| { ui.spinner(); ui.label(RichText::new("Downloading update…").size(12.0).color(TEXT_FAINT)); }); }
                        _ => {}
                    }
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        ui.set_max_width(avail_w);
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                        ui.horizontal_wrapped(|ui| {
                            for (lbl, val) in [("All books", ""), ("Books", "book"), ("</> rustdoc APIs", "rustdoc"), ("★ Saved", "saved")] {
                                let sel = self.home_filter == val;
                                let on_accent = if self.dark { ON_EMBER } else { Color32::WHITE };
                                let btn = if sel {
                                    egui::Button::new(RichText::new(lbl).size(13.0).strong().color(on_accent)).fill(self.accent_c()).corner_radius(CornerRadius::same(255))
                                } else {
                                    egui::Button::new(RichText::new(lbl).size(13.0).color(self.dim_c()))
                                        .fill(if self.dark { SURFACE } else { Color32::WHITE })
                                        .stroke(Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(0.55)))
                                        .corner_radius(CornerRadius::same(255))
                                };
                                if ui.add(btn).clicked() { self.home_filter = val.to_string(); }
                            }
                        });
                        if avail_w >= 640.0 {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let dim_c = self.dim_c();
                                if ui.checkbox(&mut self.show_rustup, RichText::new("Show local rustup duplicates").size(12.5).color(dim_c)).changed() {
                                    dup_changed = true;
                                }
                            });
                        }
                    });
                    if avail_w < 640.0 {
                        // narrow: duplicates toggle gets its own row under the chips
                        ui.horizontal(|ui| {
                            ui.set_max_width(avail_w);
                            let dim_c = self.dim_c();
                            if ui.checkbox(&mut self.show_rustup, RichText::new("Show local rustup duplicates").size(12.5).color(dim_c)).changed() {
                                dup_changed = true;
                            }
                        });
                    }
                    ui.add_space(20.0);
                });
            }
            let mut shown = 0usize;
            let avail_w = page_w;
            ui.vertical_centered(|ui| {
                ui.set_max_width(avail_w);
                ui.horizontal_wrapped(|ui| {
                    ui.set_max_width(avail_w);
                    let gap = if avail_w > 900.0 { 20.0 } else if avail_w > 560.0 { 16.0 } else { 12.0 };
                    ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
                    let cols = grid_cols(avail_w, gap);
                    let card_w = (avail_w - (cols - 1.0) * gap) / cols;
                    let card_h = 152.0;
                    // responsive card chrome: tighter padding/tile on small cards
                    let cpad = if card_w < 300.0 { 12.0 } else { 16.0 };
                    let tile_s = if card_w < 300.0 { 36.0 } else { 40.0 };
                    let head_x = cpad + tile_s + 12.0;
                    let head_w = (card_w - head_x - cpad).max(80.0);
                    for book in &self.index.books {
                        if !self.book_matches_filter(book) { continue; }
                        shown += 1;
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                        let p = ui.painter();
                        let (cat_label, accent, glyph) = book_category(&book.title, &book.kind);
                        let pct = self.book_progress_pct(book);
                        let fill = if resp.hovered() {
                            if self.dark { SURFACE_CONTAINER } else { Color32::WHITE }
                        } else if self.dark { SURFACE } else { Color32::from_rgba_unmultiplied(255, 255, 255, 190) };
                        if resp.hovered() {
                            // Motion as feedback: the card settles upward under the pointer.
                            let lift = Rect::from_min_max(rect.min + Vec2::new(0.0, 4.0), rect.max + Vec2::new(0.0, 4.0));
                            p.rect_filled(lift, CornerRadius::same(12), Color32::from_black_alpha(70));
                        }
                        p.rect_filled(rect, CornerRadius::same(12), fill);
                        p.rect_stroke(rect, CornerRadius::same(12),
                            if resp.hovered() { Stroke::new(1.25, accent.gamma_multiply(0.6)) }
                            else { Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(if self.dark { 0.45 } else { 0.3 })) },
                            egui::StrokeKind::Inside);
                        // category tile: tinted rounded square with glyph (Stitch icon tile)
                        let tile = Rect::from_min_size(rect.min + Vec2::new(cpad, cpad), Vec2::new(tile_s, tile_s));
                        p.rect_filled(tile, CornerRadius::same(8), accent.gamma_multiply(0.15));
                        p.rect_stroke(tile, CornerRadius::same(8), Stroke::new(1.0, accent.gamma_multiply(0.35)), egui::StrokeKind::Inside);
                        let job = LayoutJob::simple(glyph.to_string(), FontId::new(16.0, FontFamily::Monospace), accent, tile.width());
                        let g = ui.ctx().fonts_mut(|f| f.layout_job(job));
                        p.galley(tile.center() - g.size() / 2.0, g, accent);
                        // title (max 2 lines, measured) — blurb flows below it, never fixed y
                        let text_col = self.text_c();
                        let ctx = ui.ctx().clone();
                        let title_fid = FontId::new(16.0, FontFamily::Proportional);
                        let title_txt = fit_lines(&ctx, &book.title, title_fid.clone(), head_w, 2);
                        let mut job = LayoutJob::default();
                        job.wrap.max_width = head_w;
                        job.append(&title_txt, 0.0, TextFormat {
                            font_id: title_fid,
                            color: text_col,
                            ..Default::default()
                        });
                        let g = ui.ctx().fonts_mut(|f| f.layout_job(job));
                        let title_h = g.size().y;
                        p.galley(rect.min + Vec2::new(head_x, cpad), g.clone(), text_col);
                        // blurb under the title (max 2 lines, truncated with ellipsis)
                        let blurb_raw = if book.blurb.is_empty() { book.kind.clone() } else { book.blurb.clone() };
                        let blurb_fid = FontId::new(12.5, FontFamily::Proportional);
                        let blurb = fit_lines(&ctx, &blurb_raw, blurb_fid.clone(), head_w, 2);
                        let mut job2 = LayoutJob::default();
                        job2.wrap.max_width = head_w;
                        job2.append(&blurb, 0.0, TextFormat {
                            font_id: blurb_fid,
                            color: self.dim_c(),
                            ..Default::default()
                        });
                        let g2 = ui.ctx().fonts_mut(|f| f.layout_job(job2));
                        let blurb_y = (cpad + title_h + 6.0).min(card_h - 64.0);
                        p.galley(rect.min + Vec2::new(head_x, blurb_y), g2, self.dim_c());
                        // progress bar (only when started) + footer, anchored to the card bottom
                        let footer_y = rect.max.y - 36.0;
                        if let Some(pct) = pct {
                            if pct > 0 {
                                let track = Rect::from_min_size(egui::pos2(rect.min.x + cpad, footer_y - 14.0), Vec2::new(card_w - cpad * 2.0, 4.0));
                                p.rect_filled(track, 2.0, if self.dark { SURFACE_HIGHEST } else { SURFACE_L });
                                let done = Rect::from_min_size(track.min, Vec2::new(track.width() * pct as f32 / 100.0, 4.0));
                                p.rect_filled(done, 2.0, accent);
                            }
                        }
                        p.hline(egui::Rangef::new(rect.min.x + cpad, rect.max.x - cpad), footer_y, Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(0.3)));
                        let pages_lbl = if book.kind == "rustdoc" && book.chapters.len() <= 1 {
                            "1 index".to_string()
                        } else {
                            format!("{} pages", book.chapters.len().max(1))
                        };
                        let pages_lbl = match pct {
                            Some(pct) if pct > 0 => format!("{pages_lbl} · {pct}% read"),
                            _ => pages_lbl,
                        };
                        let job3 = LayoutJob::simple(pages_lbl, FontId::new(12.0, FontFamily::Monospace), self.faint_c(), card_w);
                        let g3 = ui.ctx().fonts_mut(|f| f.layout_job(job3));
                        p.galley(egui::pos2(rect.min.x + cpad, footer_y + 9.0), g3, self.faint_c());
                        let right_lbl = match pct {
                            Some(pct) if pct > 0 && pct < 100 => "In progress".to_string(),
                            Some(100) => "Finished".to_string(),
                            _ => cat_label.to_string(),
                        };
                        let job4 = LayoutJob::simple(right_lbl.clone(), FontId::new(12.0, FontFamily::Proportional), accent, card_w);
                        let g4 = ui.ctx().fonts_mut(|f| f.layout_job(job4));
                        let w4 = g4.size().x;
                        p.galley(egui::pos2(rect.max.x - cpad - w4, footer_y + 9.0), g4, accent);
                        if resp.clicked() {
                            let p = book
                                .chapters
                                .first()
                                .map(|c| book.root.join(&c.path))
                                .unwrap_or_else(|| book.root.join(&book.entry));
                            open = Some((p, book.title.clone()));
                        }
                    }
                });
            });
            if shown == 0 {
                // Designed empty states (craft detail): icon, plain-language reason, next action.
                ui.vertical_centered(|ui| {
                    Frame::new()
                        .fill(if self.dark { SURFACE } else { Color32::WHITE })
                        .stroke(Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(0.45)))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(egui::Margin::same(20))
                        .show(ui, |ui| {
                            ui.vertical_centered(|ui| {
                                let (icon, head, body) = if self.home_filter == "saved" {
                                    ("☆", "Nothing saved yet", "Press ☆ or Ctrl+D on any page and it will live here.")
                                } else if !self.show_rustup {
                                    ("🦀", "No books match", "Local rustup copies are hidden — show them to see the full set.")
                                } else {
                                    ("📚", "Nothing here yet", "Pick a book above to start reading.")
                                };
                                ui.label(RichText::new(icon).size(26.0).color(self.accent_c()));
                                ui.label(RichText::new(head).size(16.0).strong().color(self.text_c()));
                                ui.label(RichText::new(body).size(13.0).color(self.dim_c()));
                                ui.add_space(6.0);
                                if self.home_filter == "saved" {
                                    let b = egui::Button::new(RichText::new("Browse all books").size(13.0).strong().color(if self.dark { ON_EMBER } else { Color32::WHITE }))
                                        .fill(self.accent_c()).corner_radius(CornerRadius::same(255));
                                    if ui.add(b).clicked() { self.home_filter = String::new(); }
                                } else if !self.show_rustup {
                                    let b = egui::Button::new(RichText::new("Show rustup duplicates").size(13.0).strong().color(if self.dark { ON_EMBER } else { Color32::WHITE }))
                                        .fill(self.accent_c()).corner_radius(CornerRadius::same(255));
                                    if ui.add(b).on_hover_text("Local copies shipped with your rustup toolchain").clicked() {
                                        self.show_rustup = true;
                                        dup_changed = true;
                                    }
                                }
                            });
                        });
                });
            }
            ui.add_space(32.0);
            if let Some((p, t)) = open {
                self.open_path(p, &t);
            }
            if dup_changed { self.persist(); }
        });
    }

    /// Settings & Theme Preferences (Stitch screen 3): theme cards, moving-word
    /// highlight, typography, audio & speed, offline library/rustup.
    fn settings(&mut self, ui: &mut egui::Ui) {
        let mut theme_pick: Option<Theme> = None;
        let mut hl_pick: Option<Highlight> = None;
        let mut measure_pick: Option<Measure> = None;
        let mut font_local = self.font;
        let mut wpm_local = self.wpm;
        let mut voice_pick: Option<usize> = None;
        let mut voice_on_local = self.voice_on;
        let mut pause_local = self.pause_code;
        let mut music_local = self.music_on;
        let mut sfx_local = self.sfx_on;
        let mut liquid_local = self.liquid;
        let mut reduce_local = self.reduce_motion;
        let mut do_restore = false;
        let has_backup = self.progress_backup.is_some();
        let state_path_s = state_path().display().to_string();
        let mut confirm_local = self.settings_confirm_reset;
        let mut do_reset = false;
        let mut do_reindex = false;
        let mut do_back = false;
        let mut jump_req: Option<u8> = None;
        let rustup_dir = self.rustup_docs_dir();
        let voices = self.voices.clone();
        let voice_idx = self.voice_idx;
        let tts_available = self.tts_available;
        let hl_now = self.highlight;
        let measure_now = self.measure;
        let theme_now = self.theme;
        let dark = self.dark;
        let back_label = if self.screen_before_settings == Screen::Reader { "← Back to Reader" } else { "← Back to Library" };
        let col_w = (ui.clip_rect().width() - page_padding(ui.clip_rect().width()) * 2.0).clamp(260.0, 880.0);

        egui::ScrollArea::vertical().id_salt("settings").auto_shrink([false, false]).show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.set_max_width(col_w);
                ui.add_space(24.0);
                ui.horizontal(|ui| {
                    ui.set_max_width(col_w);
                    let back_btn = egui::Button::new(RichText::new(back_label).size(13.0).color(self.dim_c()))
                        .fill(if dark { SURFACE } else { Color32::WHITE })
                        .stroke(Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(0.55)))
                        .corner_radius(CornerRadius::same(255));
                    if ui.add(back_btn).clicked() { do_back = true; }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        Frame::new()
                            .fill(if dark { SURFACE } else { SURFACE_L })
                            .stroke(Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(0.5)))
                            .corner_radius(CornerRadius::same(255))
                            .inner_margin(egui::Margin::symmetric(10, 3))
                            .show(ui, |ui| {
                                ui.label(RichText::new(format!("Saved locally · config v{}", env!("CARGO_PKG_VERSION"))).font(egui::FontId::new(12.0, egui::FontFamily::Monospace)).color(self.faint_c()));
                            });
                    });
                });
                ui.add_space(14.0);
                ui.label(RichText::new("Settings & Theme Preferences").size(32.0).strong().color(self.text_c()));
                ui.label(RichText::new("Customize your reading surface, moving-word highlight, TTS voice defaults, and local rustup paths.").size(14.0).color(self.dim_c()));
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    ui.set_max_width(col_w);
                    for (lbl, n) in [("◐ Theme & Highlight", 1u8), ("Aa Reading Typography", 2u8), ("♪ Audio & Speed", 3u8), ("▣ Offline Library & rustup", 4u8)] {
                        let btn = egui::Button::new(RichText::new(lbl).size(12.5).color(self.dim_c()))
                            .fill(if dark { SURFACE } else { Color32::WHITE })
                            .stroke(Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(0.5)))
                            .corner_radius(CornerRadius::same(255));
                        if ui.add(btn).clicked() { jump_req = Some(n); }
                    }
                });
                ui.add_space(18.0);

                // ---- 1. Theme & Appearance ----
                ui.label(RichText::new("Theme & Appearance").size(22.0).strong().color(self.text_c()));
                ui.label(RichText::new("Choose a low-glare reading palette and how the active spoken word is highlighted.").size(13.0).color(self.faint_c()));
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.set_max_width(col_w);
                    ui.spacing_mut().item_spacing = Vec2::new(16.0, 16.0);
                    // theme cards: 3-up on wide columns, 2-up mid, full-width stacked on narrow
                    let card_w = if col_w >= 720.0 {
                        (col_w - 32.0) / 3.0
                    } else if col_w >= 460.0 {
                        (col_w - 16.0) / 2.0
                    } else {
                        col_w
                    };
                    let themes: [(Theme, [Color32; 4]); 3] = [
                        (Theme::EditorialDark, [BG, SURFACE_HIGH, EMBER, CYAN]),
                        (Theme::Obsidian, [Color32::BLACK, SURFACE_CONTAINER, Color32::from_rgb(238, 152, 0), TEXT]),
                        (Theme::WarmPaper, [Color32::from_rgb(230, 224, 235), TEXT_DIM, EMBER_L, TEXT_L]),
                    ];
                    for (th, swatches) in themes {
                        let sel = theme_now == th;
                        let accent = th.accent();
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, 126.0), Sense::click());
                        let p = ui.painter();
                        let fill = if th.is_dark() { SURFACE } else { Color32::from_rgb(250, 246, 238) };
                        p.rect_filled(rect, CornerRadius::same(12), fill);
                        p.rect_stroke(rect, CornerRadius::same(12),
                            if sel { Stroke::new(1.5, accent) }
                            else if resp.hovered() { Stroke::new(1.25, accent.gamma_multiply(0.55)) }
                            else { Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(0.45)) },
                            egui::StrokeKind::Inside);
                        let title_col = if th == Theme::WarmPaper { TEXT_L } else { TEXT };
                        let dim_col = if th == Theme::WarmPaper { DIM_L } else { TEXT_DIM };
                        let mut job = LayoutJob::default();
                        job.append(th.label(), 0.0, TextFormat { font_id: FontId::new(16.0, FontFamily::Proportional), color: title_col, ..Default::default() });
                        let g = ui.ctx().fonts_mut(|f| f.layout_job(job));
                        p.galley(rect.min + Vec2::new(16.0, 14.0), g, title_col);
                        let radio = if sel { "●" } else { "○" };
                        let rjob = LayoutJob::simple(radio.to_string(), FontId::new(16.0, FontFamily::Proportional), if sel { accent } else { dim_col }, 24.0);
                        let rg = ui.ctx().fonts_mut(|f| f.layout_job(rjob));
                        p.galley(egui::pos2(rect.max.x - 16.0 - rg.size().x, rect.min.y + 14.0), rg, dim_col);
                        for (i, sw) in swatches.iter().enumerate() {
                            let srect = Rect::from_min_size(rect.min + Vec2::new(16.0 + i as f32 * 30.0, 50.0), Vec2::new(24.0, 24.0));
                            p.rect_filled(srect, CornerRadius::same(4), *sw);
                            p.rect_stroke(srect, CornerRadius::same(4), Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(0.5)), egui::StrokeKind::Inside);
                        }
                        let djob = LayoutJob::simple(th.desc().to_string(), FontId::new(12.5, FontFamily::Proportional), dim_col, card_w - 32.0);
                        let dg = ui.ctx().fonts_mut(|f| f.layout_job(djob));
                        p.galley(rect.min + Vec2::new(16.0, 88.0), dg, dim_col);
                        if resp.clicked() { theme_pick = Some(th); }
                    }
                });
                ui.add_space(12.0);
                // Moving-word highlight + live preview
                let hl_eff = hl_pick.unwrap_or(hl_now);
                let hl_resp = Frame::new()
                    .fill(if dark { SURFACE } else { Color32::WHITE })
                    .stroke(Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(0.45)))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(egui::Margin::same(16))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.set_max_width(col_w - 32.0);
                            ui.vertical(|ui| {
                                ui.label(RichText::new("Moving-Word Highlight").size(16.0).strong().color(self.text_c()));
                                ui.label(RichText::new("Visual style for the active word during TTS or RSVP playback.").size(12.5).color(self.faint_c()));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                for (lbl, hl) in [("Soft tint", Highlight::Tint), ("Underline", Highlight::Underline), ("Ember pill", Highlight::Pill)] {
                                    let sel = hl_eff == hl;
                                    let on_accent = if dark { ON_EMBER } else { Color32::WHITE };
                                    let btn = if sel {
                                        egui::Button::new(RichText::new(lbl).size(13.0).strong().color(on_accent)).fill(self.accent_c()).corner_radius(CornerRadius::same(255))
                                    } else {
                                        egui::Button::new(RichText::new(lbl).size(13.0).color(self.dim_c()))
                                            .fill(if dark { SURFACE_HIGH } else { SURFACE_L })
                                            .stroke(Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(0.5)))
                                            .corner_radius(CornerRadius::same(255))
                                    };
                                    if ui.add(btn).clicked() { hl_pick = Some(hl); }
                                }
                            });
                        });
                        ui.add_space(12.0);
                        // live preview sentence with the chosen highlight on “programming”
                        let (prect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 60.0), Sense::hover());
                        let p = ui.painter();
                        p.rect_filled(prect, CornerRadius::same(8), if dark { self.theme.bg() } else { SURFACE_L });
                        p.rect_stroke(prect, CornerRadius::same(8), Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(0.35)), egui::StrokeKind::Inside);
                        let pre = "High-level ergonomics and low-level control are often at odds in ";
                        let word = "programming";
                        let post = " language design; Rust challenges that conflict.";
                        let dim = self.dim_c();
                        let word_col = match hl_eff {
                            Highlight::Pill => Color32::WHITE,
                            _ => if dark { RED_SOFT } else { EMBER_L },
                        };
                        let mut job = LayoutJob::default();
                        job.wrap.max_width = prect.width() - 24.0;
                        let fid = FontId::new(17.0, FontFamily::Proportional);
                        job.append(pre, 0.0, TextFormat { font_id: fid.clone(), color: dim, ..Default::default() });
                        job.append(word, 0.0, TextFormat { font_id: fid.clone(), color: word_col, ..Default::default() });
                        job.append(post, 0.0, TextFormat { font_id: fid, color: dim, ..Default::default() });
                        let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
                        let origin = prect.min + Vec2::new(12.0, 14.0);
                        let glyphs = glyph_rects_of(&galley, origin);
                        let a = pre.chars().count();
                        if let Some(r) = union_range(&glyphs, a, a + word.chars().count()) {
                            let accent = self.accent_c();
                            match hl_eff {
                                Highlight::Pill => { p.rect_filled(r.expand2(Vec2::new(4.0, 1.5)), 7.0, accent); }
                                Highlight::Underline => {
                                    p.rect_filled(r.expand2(Vec2::new(3.0, 1.0)), 6.0, accent.gamma_multiply(0.14));
                                    p.hline(egui::Rangef::new(r.min.x - 2.0, r.max.x + 2.0), r.max.y + 2.0, Stroke::new(2.0, accent));
                                }
                                Highlight::Tint => { p.rect_filled(r.expand2(Vec2::new(4.0, 1.5)), 7.0, accent.gamma_multiply(0.25)); }
                            }
                        }
                        p.galley(origin, galley, dim);
                    });
                if jump_req == Some(1) { ui.scroll_to_rect(hl_resp.response.rect, Some(egui::Align::Center)); }
                ui.add_space(28.0);

                // ---- 2. Reading Typography ----
                ui.label(RichText::new("Reading Typography").size(22.0).strong().color(self.text_c()));
                ui.label(RichText::new("Tune text size, line spacing, and column width for long study sessions.").size(13.0).color(self.faint_c()));
                ui.add_space(8.0);
                let typo_resp = Frame::new()
                    .fill(if dark { SURFACE } else { Color32::WHITE })
                    .stroke(Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(0.45)))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(egui::Margin::same(16))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new("Reader font size").size(14.0).strong().color(self.text_c()));
                                ui.label(RichText::new("Applies to book prose; inline code scales proportionally.").size(12.5).color(self.faint_c()));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let inc = egui::Button::new(RichText::new("A+").size(13.0).color(self.text_c())).fill(if dark { SURFACE_HIGH } else { SURFACE_L }).corner_radius(CornerRadius::same(255));
                                if ui.add_sized(Vec2::new(36.0, 32.0), inc).clicked() { font_local = (font_local + 1.0).min(30.0); }
                                ui.label(RichText::new(format!("{font_local:.0}px")).font(egui::FontId::new(15.0, egui::FontFamily::Monospace)).color(self.text_c()));
                                let dec = egui::Button::new(RichText::new("A−").size(13.0).color(self.text_c())).fill(if dark { SURFACE_HIGH } else { SURFACE_L }).corner_radius(CornerRadius::same(255));
                                if ui.add_sized(Vec2::new(36.0, 32.0), dec).clicked() { font_local = (font_local - 1.0).max(14.0); }
                            });
                        });
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new("Column measure").size(14.0).strong().color(self.text_c()));
                                ui.label(RichText::new("Narrower columns reduce eye travel across wide monitors.").size(12.5).color(self.faint_c()));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                for (lbl, m) in [("Wide (80ch)", Measure::Wide), ("Narrow (65ch)", Measure::Narrow)] {
                                    let sel = measure_now == m;
                                    let on_accent = if dark { ON_EMBER } else { Color32::WHITE };
                                    let btn = if sel {
                                        egui::Button::new(RichText::new(lbl).size(13.0).strong().color(on_accent)).fill(self.accent_c()).corner_radius(CornerRadius::same(255))
                                    } else {
                                        egui::Button::new(RichText::new(lbl).size(13.0).color(self.dim_c())).fill(if dark { SURFACE_HIGH } else { SURFACE_L }).stroke(Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(0.5))).corner_radius(CornerRadius::same(255))
                                    };
                                    if ui.add(btn).clicked() { measure_pick = Some(m); }
                                }
                            });
                        });
                    });
                if jump_req == Some(2) { ui.scroll_to_rect(typo_resp.response.rect, Some(egui::Align::Center)); }
                ui.add_space(28.0);

                // ---- 3. Audio & Speed Reading ----
                ui.label(RichText::new("Audio & Speed Reading").size(22.0).strong().color(self.text_c()));
                ui.label(RichText::new("Default speech rate, voice model, and scroll tracking behavior.").size(13.0).color(self.faint_c()));
                ui.add_space(8.0);
                let audio_resp = Frame::new()
                    .fill(if dark { SURFACE } else { Color32::WHITE })
                    .stroke(Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(0.45)))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(egui::Margin::same(16))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new("Default reading speed").size(14.0).strong().color(self.text_c()));
                                ui.label(RichText::new("Adjusts both TTS cadence and moving-word pacing.").size(12.5).color(self.faint_c()));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(RichText::new(format!("{wpm_local:.0} wpm")).font(egui::FontId::new(15.0, egui::FontFamily::Monospace)).color(if dark { RED_SOFT } else { EMBER_L }));
                                ui.add_sized(Vec2::new(170.0, 28.0), egui::Slider::new(&mut wpm_local, 60.0..=420.0).show_value(false));
                            });
                        });
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new("Narrator voice").size(14.0).strong().color(self.text_c()));
                                ui.label(RichText::new("Offline neural voice used when pressing Space.").size(12.5).color(self.faint_c()));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if voices.is_empty() {
                                    ui.label(RichText::new("No voices installed in tts/").size(13.0).color(self.faint_c()));
                                } else {
                                    let cur = voices.get(voice_idx).map(|v| v.1.clone()).unwrap_or_else(|| "Voice".to_string());
                                    let mut chosen: Option<usize> = None;
                                    ui.menu_button(RichText::new(format!("{cur} ▾")).size(13.0).color(self.text_c()), |ui| {
                                        for (i, (_, label, _)) in voices.iter().enumerate() {
                                            let mark = if i == voice_idx { "● " } else { "○ " };
                                            if ui.button(RichText::new(format!("{mark}{label}")).size(13.0)).clicked() { chosen = Some(i); }
                                        }
                                    });
                                    if let Some(i) = chosen { voice_pick = Some(i); }
                                }
                            });
                        });
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new("Voice narration").size(14.0).strong().color(self.text_c()));
                                ui.label(RichText::new("Speak the focused sentence aloud, synced to the lit word (V).").size(12.5).color(self.faint_c()));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.add_enabled(tts_available, egui::Checkbox::new(&mut voice_on_local, ""));
                            });
                        });
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new("Pause briefly on inline code blocks").size(14.0).strong().color(self.text_c()));
                                ui.label(RichText::new("Adds a 250ms beat before reading Rust syntax tokens.").size(12.5).color(self.faint_c()));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.add(egui::Checkbox::new(&mut pause_local, ""));
                            });
                        });
                        ui.separator();
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("Ambience:").size(13.0).color(self.dim_c()));
                            ui.checkbox(&mut music_local, RichText::new("♪ calm music").size(13.0).color(self.text_c()));
                            ui.checkbox(&mut sfx_local, RichText::new("click sounds").size(13.0).color(self.text_c()));
                            ui.checkbox(&mut liquid_local, RichText::new("🌊 liquid background").size(13.0).color(self.text_c()));
                        });
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new("Reduce motion").size(14.0).strong().color(self.text_c()));
                                ui.label(RichText::new("Stops the liquid background drift and the focus-word pulse.").size(12.5).color(self.faint_c()));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.add(egui::Checkbox::new(&mut reduce_local, ""));
                            });
                        });
                    });
                if jump_req == Some(3) { ui.scroll_to_rect(audio_resp.response.rect, Some(egui::Align::Center)); }
                ui.add_space(28.0);

                // ---- 4. Offline Library & rustup ----
                ui.label(RichText::new("Offline Library & rustup").size(22.0).strong().color(self.text_c()));
                ui.label(RichText::new("Manage local toolchain documentation paths and reading history.").size(13.0).color(self.faint_c()));
                ui.add_space(8.0);
                let lib_resp = Frame::new()
                    .fill(if dark { SURFACE } else { Color32::WHITE })
                    .stroke(Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(0.45)))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(egui::Margin::same(16))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Local rustup docs directory").size(14.0).strong().color(self.text_c()));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let btn = egui::Button::new(RichText::new("Re-index library").size(13.0).color(self.text_c()))
                                    .fill(if dark { SURFACE_HIGH } else { SURFACE_L })
                                    .stroke(Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(0.5)))
                                    .corner_radius(CornerRadius::same(255));
                                if ui.add(btn).on_hover_text("Clear the cached search corpus; it rebuilds on the next search").clicked() { do_reindex = true; }
                            });
                        });
                        ui.add_space(6.0);
                        Frame::new()
                            .fill(if dark { self.theme.bg() } else { SURFACE_L })
                            .stroke(Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(0.35)))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(egui::Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.label(RichText::new(rustup_dir.clone()).font(egui::FontId::new(12.0, egui::FontFamily::Monospace)).color(if dark { CYAN } else { EMBER_L }));
                            });
                        ui.label(RichText::new(format!("settings & progress: {state_path_s}")).font(egui::FontId::new(11.0, egui::FontFamily::Monospace)).color(self.faint_c()));
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new("Reset reading progress").size(14.0).strong().color(if dark { Color32::from_rgb(255, 180, 171) } else { EMBER_L }));
                                ui.label(RichText::new("Clears saved bookmarks and per-book word positions.").size(12.5).color(self.faint_c()));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let (lbl, fill, col) = if confirm_local {
                                    ("Confirm clear?", EMBER, Color32::WHITE)
                                } else if dark {
                                    ("Clear progress", ERROR_C, Color32::from_rgb(255, 218, 214))
                                } else {
                                    ("Clear progress", Color32::from_rgb(255, 218, 214), Color32::from_rgb(105, 0, 5))
                                };
                                let btn = egui::Button::new(RichText::new(lbl).size(13.0).strong().color(col)).fill(fill).corner_radius(CornerRadius::same(255));
                                if ui.add(btn).clicked() {
                                    if confirm_local { do_reset = true; } else { confirm_local = true; }
                                }
                            });
                        });
                        if has_backup {
                            // Showing our work: a clear can be undone until the next reset.
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Progress was cleared.").size(12.5).color(self.faint_c()));
                                let on_accent = if dark { ON_EMBER } else { Color32::WHITE };
                                let ub = egui::Button::new(RichText::new("↩ Undo").size(12.5).strong().color(on_accent))
                                    .fill(self.accent_c()).corner_radius(CornerRadius::same(255));
                                if ui.add(ub).on_hover_text("Restore bookmarks and reading positions").clicked() { do_restore = true; }
                            });
                        }
                        ui.separator();
                        // About & contact: RustBook is open source on GitHub.
                        ui.vertical(|ui| {
                            ui.label(RichText::new("About & contact").size(14.0).strong().color(self.text_c()));
                            ui.label(RichText::new("RustBook is free and open source — report issues, grab releases, or say hello on GitHub.").size(12.5).color(self.faint_c()));
                        });
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            for (lbl, url) in [
                                ("⌂ Repository", "https://github.com/sudu-mahaththaya/rust-book"),
                                ("🐛 Report an issue", "https://github.com/sudu-mahaththaya/rust-book/issues"),
                                ("⬇ Releases", "https://github.com/sudu-mahaththaya/rust-book/releases"),
                            ] {
                                let btn = egui::Button::new(RichText::new(lbl).size(13.0).color(self.text_c()))
                                    .fill(if dark { SURFACE_HIGH } else { SURFACE_L })
                                    .stroke(Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(0.5)))
                                    .corner_radius(CornerRadius::same(255));
                                if ui.add(btn).on_hover_text(url).clicked() {
                                    ui.ctx().open_url(egui::OpenUrl { url: url.to_string(), new_tab: true });
                                }
                            }
                        });
                    });
                if jump_req == Some(4) { ui.scroll_to_rect(lib_resp.response.rect, Some(egui::Align::Center)); }
                ui.add_space(48.0);
            });
        });

        // apply changes made inside the scroll area
        if let Some(t) = theme_pick {
            let ctx = ui.ctx().clone();
            self.set_theme(t, &ctx);
        }
        if let Some(hl) = hl_pick {
            self.highlight = hl;
            self.persist();
        }
        if let Some(m) = measure_pick {
            self.measure = m;
            self.block_heights.clear();
            self.persist();
        }
        if (font_local - self.font).abs() > 0.01 {
            self.font = font_local;
            self.persist();
        }
        if (wpm_local - self.wpm).abs() > 0.5 {
            self.wpm = wpm_local;
            self.persist();
        }
        if let Some(i) = voice_pick { self.set_voice(i); }
        if voice_on_local != self.voice_on && tts_available { self.toggle_voice(); }
        if pause_local != self.pause_code {
            self.pause_code = pause_local;
            self.persist();
        }
        if music_local != self.music_on {
            self.music_on = music_local;
            self.persist();
            self.sync_music();
        }
        if sfx_local != self.sfx_on {
            self.sfx_on = sfx_local;
            self.persist();
            if self.sfx_on { self.sfx("chime"); }
        }
        if liquid_local != self.liquid {
            self.liquid = liquid_local;
            self.persist();
        }
        if reduce_local != self.reduce_motion {
            self.reduce_motion = reduce_local;
            self.persist();
            self.toast(if self.reduce_motion { "Motion reduced — liquid drift and pulse off" } else { "Motion restored" });
        }
        if do_restore {
            if let Some((bms, positions)) = self.progress_backup.take() {
                let had = !bms.is_empty() || !positions.is_empty();
                self.bookmarks = bms;
                self.saved_pos = positions.into_iter().collect();
                self.persist();
                self.toast(if had { "Reading progress restored" } else { "Nothing to restore" });
            }
        }
        self.settings_confirm_reset = confirm_local && !do_reset;
        if do_reindex {
            self.search_lower = None;
            self.texts = None;
            self.search_q = String::new();
            self.search_hits.clear();
            self.toast("Library index cleared — search will rebuild it on the next query");
        }
        if do_reset {
            // snapshot first so the Undo banner can restore everything
            self.progress_backup = Some((self.bookmarks.clone(), self.saved_pos.iter().map(|(k, v)| (k.clone(), *v)).collect()));
            self.bookmarks.clear();
            self.saved_pos.clear();
            self.focus = 0;
            self.focus_block = 0;
            self.settings_confirm_reset = false;
            self.persist();
            self.toast("Reading progress cleared — Undo is in Settings");
        }
        if do_back { self.close_settings(); }
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        let editing = ctx.memory(|m| m.focused().is_some());
        let (space, left, right, up, down, f, plus, minus, esc, kmax, dkey, slash, open_b, close_b, f11) =
            ctx.input(|i| {
                (
                    i.key_pressed(Key::Space),
                    i.key_pressed(Key::ArrowLeft),
                    i.key_pressed(Key::ArrowRight),
                    i.key_pressed(Key::ArrowUp),
                    i.key_pressed(Key::ArrowDown),
                    i.key_pressed(Key::F),
                    i.modifiers.shift || i.key_pressed(Key::Plus),
                    i.key_pressed(Key::Minus),
                    i.key_pressed(Key::Escape),
                    i.modifiers.ctrl && i.key_pressed(Key::K),
                    i.modifiers.ctrl && i.key_pressed(Key::D),
                    i.key_pressed(Key::Slash),
                    i.key_pressed(Key::OpenBracket),
                    i.key_pressed(Key::CloseBracket),
                    i.key_pressed(Key::F11),
                )
            });
        if kmax {
            ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with("top-search")));
            return;
        }
        if dkey {
            self.toggle_bookmark();
            return;
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(Key::Comma)) {
            if matches!(self.screen, Screen::Settings) { self.close_settings(); } else { self.open_settings(); }
            return;
        }
        let quest = ctx.input(|i| i.key_pressed(Key::Questionmark) || (i.modifiers.shift && i.key_pressed(Key::Slash)));
        if quest && !editing {
            self.show_help = !self.show_help;
            return;
        }
        if slash && !editing {
            ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with("top-search")));
            return;
        }
        if plus {
            self.font = (self.font + 1.0).min(30.0);
            self.persist();
            return;
        }
        if minus {
            self.font = (self.font - 1.0).max(14.0);
            self.persist();
            return;
        }
        if editing {
            return;
        }
        if space {
            match self.screen {
                Screen::Reader => self.toggle_play(),
                Screen::Home => {
                    if let Some((p, t, _)) = self.continue_info() {
                        self.open_path(p, &t);
                        return;
                    }
                }
                Screen::Settings => {}
            }
        }
        if open_b { self.chapter_jump(-1); }
        if close_b { self.chapter_jump(1); }
        if f {
            self.dim = !self.dim;
        }
        if i_key_v(&ctx) { self.toggle_voice(); }
        if f11 {
            self.toggle_zen(ctx);
            return;
        }
        if esc {
            if self.show_help {
                self.show_help = false;
            } else if self.zen {
                self.toggle_zen(ctx);
            } else if self.playing {
                self.toggle_play();
            } else if matches!(self.screen, Screen::Settings) {
                self.close_settings();
            } else if self.dim {
                self.dim = false;
            } else if matches!(self.screen, Screen::Reader) {
                self.screen = Screen::Home;
            }
        }
        let shift = ctx.input(|i| i.modifiers.shift);
        let step = if shift { 10 } else { 1 };
        if right {
            self.playing = false;
            self.set_focus(self.focus + step, true);
        }
        if left {
            self.playing = false;
            self.set_focus(self.focus.saturating_sub(step), true);
        }
        if down {
            self.para_jump(1);
        }
        if up {
            self.para_jump(-1);
        }
        // play advance
        if self.playing && !self.voice_on {
            if let Some(p) = &self.page {
                if self.focus + 1 >= p.words.len() {
                    self.playing = false;
                } else {
                    let unit = 60_000.0 / self.wpm.max(1.0);
                    let pause = p.words[self.focus].end_pause;
                    // a real breath before a new paragraph — we are not machines
                    let breath_ms = if p.words[self.focus + 1].block != p.words[self.focus].block { 550.0 } else { 0.0 };
                    // Settings: a 250ms beat before inline code tokens
                    let code_ms = if self.pause_code && p.words[self.focus + 1].code && !p.words[self.focus].code { 250.0 } else { 0.0 };
                    let breath_ms = breath_ms + code_ms;
                    if self.last_step.elapsed() >= Duration::from_millis((unit * pause + breath_ms) as u64) {
                        self.last_step = Instant::now();
                        self.set_focus(self.focus + 1, true);
                    }
                }
            }
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.frames += 1;
        if !self.saved_on_close && ctx.input(|i| i.viewport().close_requested()) {
            self.persist();
            self.stop_music();
            self.saved_on_close = true;
        }
        if !self.shot_done && std::env::var_os("RUSTBOOK_SCREENSHOT").is_some() {
            ctx.request_repaint();
        }
        if !self.shot_done && matches!(self.frames, 8 | 16 | 24 | 40) {
            if let Ok(path) = std::env::var("RUSTBOOK_SCREENSHOT") {
                self.shot_done = true;
                ctx.request_screenshot(move |shot: std::sync::Arc<egui::ColorImage>| {
                    eprintln!("SHOT {}x{}", shot.width(), shot.height());
                    write_bmp(&path, &shot);
                    std::process::exit(0);
                });
            }
        }
        self.handle_keys(&ctx);
        if self.liquid && !self.reduce_motion && ctx.input(|i| i.viewport().focused.unwrap_or(true)) {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
        self.poll_updates();
        self.update_speech();
        self.sync_music();
        if self.playing && self.last_rest.elapsed() >= Duration::from_secs(12 * 60) {
            self.last_rest = Instant::now();
            self.toast("🌿 Breath break — look away for 20 seconds, relax your eyes");
            self.sfx("chime");
        }
        if self.playing && self.voice_on { ctx.request_repaint_after(Duration::from_millis(30)); }

        let (chip_label, chip_tip, chip_action) = match &self.upd {
            Upd::Idle => ("⬆".to_string(), "Check for updates".to_string(), UpdChip::Check),
            Upd::UpToDate => ("✓".to_string(), "You're up to date — click to check again".to_string(), UpdChip::Check),
            Upd::Failed(e) => ("⬆".to_string(), format!("Update check failed: {e} — click to retry"), UpdChip::Check),
            Upd::Available { ver, .. } => (format!("⬆ {ver}"), "Update available — click to install".to_string(), UpdChip::Download),
            Upd::Ready => ("↻ Restart".to_string(), "Update installed — click to restart RustBook".to_string(), UpdChip::Restart),
            Upd::Checking => ("…".to_string(), "Checking for updates…".to_string(), UpdChip::Spinner),
            Upd::Downloading => ("…".to_string(), "Downloading update…".to_string(), UpdChip::Spinner),
        };
        let mut upd_click = false;
        // top bar (ytm-rs style: slim, centred search, pill controls)
        if !self.zen {
        egui::Panel::top("topbar")
            .frame(Frame::new().fill(self.lowest_c()).stroke(Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(0.4))).inner_margin(egui::Margin::symmetric(12, 7)).shadow(egui::epaint::Shadow { offset: [0, 4], blur: 18, spread: 0, color: Color32::from_black_alpha(70) }))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let label = if self.show_sidebar { "⟨" } else { "☰" };
                    if ui.button(RichText::new(label).size(16.0)).on_hover_text("Library sidebar").clicked() {
                        self.show_sidebar = !self.show_sidebar;
                    }
                    // Stitch brand: ember R tile + RustBook + mono version chip
                    {
                        let (brep_rect, bresp) = ui.allocate_exact_size(Vec2::new(150.0, 32.0), Sense::click());
                        let bresp = bresp.on_hover_text("RustBook — back to library");
                        let p = ui.painter();
                        if bresp.hovered() {
                            p.rect_filled(brep_rect, CornerRadius::same(8), if self.dark { SURFACE } else { SURFACE_L });
                        }
                        let tile = Rect::from_min_size(brep_rect.min + Vec2::new(2.0, 2.0), Vec2::new(28.0, 28.0));
                        p.rect_filled(tile, CornerRadius::same(8), self.accent_c());
                        let on_accent = if self.dark { ON_EMBER } else { Color32::WHITE };
                        let job = LayoutJob::simple("R".to_string(), FontId::new(17.0, FontFamily::Proportional), on_accent, tile.width());
                        let g = ui.ctx().fonts_mut(|f| f.layout_job(job));
                        p.galley(tile.center() - g.size() / 2.0, g, on_accent);
                        let name_job = LayoutJob::simple("RustBook".to_string(), FontId::new(16.0, FontFamily::Proportional), self.text_c(), 80.0);
                        let ng = ui.ctx().fonts_mut(|f| f.layout_job(name_job));
                        p.galley(brep_rect.min + Vec2::new(38.0, 7.0), ng, self.text_c());
                        let vjob = LayoutJob::simple(env!("CARGO_PKG_VERSION").to_string(), FontId::new(11.0, FontFamily::Monospace), self.faint_c(), 48.0);
                        let vg = ui.ctx().fonts_mut(|f| f.layout_job(vjob));
                        let vrect = Rect::from_min_size(brep_rect.min + Vec2::new(104.0, 8.0), Vec2::new(vg.size().x + 12.0, 16.0));
                        p.rect_filled(vrect, CornerRadius::same(255), if self.dark { SURFACE_HIGH } else { SURFACE_L });
                        p.galley(vrect.min + Vec2::new(6.0, 2.0), vg, self.faint_c());
                        if bresp.clicked() {
                            self.screen = Screen::Home;
                            self.playing = false;
                        }
                    }
                    ui.add_space(10.0);
                    let search_w = {
                        // leave room for the brand (left) + pill/icon cluster (right)
                        let reserve = if matches!(self.screen, Screen::Reader) { 790.0 } else { 650.0 };
                        (ui.clip_rect().width() - reserve).clamp(150.0, 380.0)
                    };
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.query)
                            .id(egui::Id::NULL.with("top-search"))
                            .hint_text("Search chapters & full text…  Ctrl+K")
                            .desired_width(search_w),
                    );
                    if resp.changed() && !self.query.trim().is_empty() {
                        self.show_sidebar = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        match chip_action {
                            UpdChip::Spinner => { ui.spinner(); ui.label(RichText::new(&chip_label).size(13.0).color(TEXT_DIM)); }
                            UpdChip::Download | UpdChip::Restart => {
                                let b = egui::Button::new(RichText::new(&chip_label).size(13.0).strong().color(Color32::WHITE))
                                    .fill(RED).corner_radius(CornerRadius::same(255));
                                if ui.add(b).on_hover_text(chip_tip.clone()).clicked() { upd_click = true; }
                            }
                            UpdChip::Check => {
                                if ui.button(RichText::new(&chip_label).size(14.0)).on_hover_text(chip_tip.clone()).clicked() { upd_click = true; }
                            }
                        }
                        // ambience icons crowd narrow windows — they also live in Settings ⚙
                        if ui.clip_rect().width() > 880.0 {
                            let mb = if self.music_on {
                                egui::Button::new(RichText::new("\u{1f3b5}").size(14.0).color(Color32::WHITE)).fill(RED).corner_radius(CornerRadius::same(255))
                            } else {
                                egui::Button::new(RichText::new("\u{1f3b5}").size(14.0)).corner_radius(CornerRadius::same(255))
                            };
                            if ui.add(mb).on_hover_text("Calm background music on/off (auto-pauses under narration)").clicked() {
                                self.music_on = !self.music_on;
                                self.persist();
                                self.sync_music();
                                self.toast(if self.music_on { "🎵 Calm ambient music on" } else { "🎵 Music off" });
                            }
                            let sb = if self.sfx_on {
                                egui::Button::new(RichText::new("♪").size(15.0).strong().color(Color32::WHITE)).fill(RED).corner_radius(CornerRadius::same(255))
                            } else {
                                egui::Button::new(RichText::new("♪").size(15.0)).corner_radius(CornerRadius::same(255))
                            };
                            if ui.add(sb).on_hover_text("Soft click sounds on/off").clicked() {
                                self.sfx_on = !self.sfx_on;
                                self.persist();
                                if self.sfx_on { self.sfx("chime"); }
                            }
                        }
                        if ui.clip_rect().width() > 880.0 {
let lb = if self.liquid {
                                egui::Button::new(RichText::new("\u{1f30a}").size(14.0).color(Color32::WHITE)).fill(RED).corner_radius(CornerRadius::same(255))
                            } else {
                                egui::Button::new(RichText::new("\u{1f30a}").size(14.0)).corner_radius(CornerRadius::same(255))
                            };
                            if ui.add(lb).on_hover_text("Living liquid background on/off").clicked() {
                                self.liquid = !self.liquid;
                                self.persist();
                            }
                        }
                        if ui.button(RichText::new("?").size(15.0).strong()).on_hover_text("Keyboard shortcuts (?)").clicked() {
                            self.show_help = !self.show_help;
                        }
                        {
                            let in_settings = matches!(self.screen, Screen::Settings);
                            let sb = if in_settings {
                                egui::Button::new(RichText::new("⚙").size(15.0).color(ON_EMBER)).fill(self.accent_c()).corner_radius(CornerRadius::same(255))
                            } else {
                                egui::Button::new(RichText::new("⚙").size(15.0)).corner_radius(CornerRadius::same(255))
                            };
                            if ui.add(sb).on_hover_text("Settings & theme preferences (Ctrl+,)").clicked() {
                                if in_settings { self.close_settings(); } else { self.open_settings(); }
                            }
                        }
                        if ui.button(RichText::new("⛶").size(15.0)).on_hover_text("Focus mode — fullscreen, text only (F11)").clicked() {
                            let c = ui.ctx().clone();
                            self.toggle_zen(&c);
                        }
                        let theme_glyph = if self.dark { "☀" } else { "☾" };
                        let next_theme = if self.theme == Theme::WarmPaper { Theme::EditorialDark } else { Theme::WarmPaper };
                        if ui.button(RichText::new(theme_glyph).size(15.0))
                            .on_hover_text(format!("Theme: {} — click for {} (more in Settings ⚙)", self.theme.label(), next_theme.label()))
                            .clicked()
                        {
                            let c = ctx.clone();
                            self.set_theme(next_theme, &c);
                        }
                        if matches!(self.screen, Screen::Reader) {
                            let star = if self.is_bookmarked() { "★" } else { "☆" };
                            if ui.button(RichText::new(star).size(16.0)).on_hover_text("Bookmark this page (Ctrl+D)").clicked() {
                                self.toggle_bookmark();
                            }
                            let play_lbl = if self.playing { "❚❚ Pause" } else { "▶ Play" };
                            if ui
                                .button(RichText::new(play_lbl).size(14.0).strong())
                                .on_hover_text("Word-focus play (Space)")
                                .clicked()
                            {
                                self.toggle_play();
                            }
                        }
                        // Nav pills (RTL: added first = rightmost). Read, then Library to its left.
                        {
                            let read_active = matches!(self.screen, Screen::Reader);
                            let pill_accent = self.accent_c();
                            let pill_dark = self.dark;
                            let pill_dim = self.dim_c();
                            let pill = |ui: &mut egui::Ui, lbl: &str, active: bool| {
                                let b = if active {
                                    egui::Button::new(RichText::new(lbl).size(13.0).strong().color(if pill_dark { RED_SOFT } else { EMBER_L }))
                                        .fill(if pill_dark { SURFACE_HIGH } else { SURFACE_L })
                                        .stroke(Stroke::new(1.0, pill_accent.gamma_multiply(0.5)))
                                        .corner_radius(CornerRadius::same(255))
                                } else {
                                    egui::Button::new(RichText::new(lbl).size(13.0).color(pill_dim)).fill(Color32::TRANSPARENT).corner_radius(CornerRadius::same(255))
                                };
                                ui.add(b).clicked()
                            };
                            if pill(ui, "▶ Read", read_active) {
                                if matches!(self.screen, Screen::Reader) {
                                    // already reading
                                } else if self.page.is_some() {
                                    self.screen = Screen::Reader;
                                } else if let Some((p, t, _)) = self.continue_info() {
                                    self.open_path(p, &t);
                                }
                            }
                            let lib_active = matches!(self.screen, Screen::Home);
                            if pill(ui, "⌂ Library", lib_active) {
                                self.screen = Screen::Home;
                                self.playing = false;
                            }
                        }
                    });
                });
            });

        }
        if upd_click { self.on_update_chip(); }

        // toast (auto-dismissing pill above the player bar)
        let toast_msg = match &self.toast {
            Some((m, at)) if at.elapsed() < Duration::from_secs(4) => Some(m.clone()),
            Some(_) => { self.toast = None; None }
            None => None,
        };
        if let Some(msg) = toast_msg {
            egui::Area::new(egui::Id::NULL.with("toast"))
                .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, -64.0))
                .order(egui::Order::Foreground)
                .show(&ctx, |ui| {
                    Frame::new()
                        // Glass belongs on floating controls like this toast — never behind body text.
                        .fill(glass_fill(self.dark, 205))
                        .stroke(Stroke::new(1.0, self.accent_c().gamma_multiply(0.35)))
                        .corner_radius(CornerRadius::same(255))
                        .inner_margin(egui::Margin::symmetric(14, 7))
                        .show(ui, |ui| { ui.label(RichText::new(msg).size(13.0)); });
                });
        }

        if self.show_sidebar && !self.zen {
            // sidebar narrows with the window so the content column keeps room
            let total_w = ui.clip_rect().width();
            let side_w = if total_w < 620.0 { 200.0 } else if total_w < 800.0 { 240.0 } else { 280.0 };
            egui::Panel::left("sidebar")
                .resizable(false)
                .exact_size(side_w)
                .frame(Frame::new().fill(self.lowest_c()).stroke(Stroke::new(1.0, OUTLINE_VAR.gamma_multiply(0.4))))
                .show(ui, |ui| self.sidebar(ui));
        }

        if matches!(self.screen, Screen::Reader) && !self.zen {
            egui::Panel::bottom("player")
                .frame(Frame::new().fill(self.bg_c()))
                .show(ui, |ui| self.player_bar(ui));
        }

        egui::CentralPanel::default()
            .frame(Frame::new().fill(self.bg_c()))
            .show(ui, |ui| {
                let tnow = ui.ctx().input(|i| i.time);
                glass_glow(ui.painter(), ui.max_rect(), tnow, self.dark, self.liquid && !self.reduce_motion, if self.zen { 0.55 } else { 1.0 });
                match self.screen {
                    Screen::Home => self.home(ui),
                    Screen::Reader => self.reader(ui),
                    Screen::Settings => self.settings(ui),
                }
            });

        if self.show_help {
            egui::Window::new("⌨ Keyboard shortcuts")
                .open(&mut self.show_help)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ui.ctx(), |ui| {
                    ui.set_max_width(430.0);
                    let rows: &[(&str, &str)] = &[
                        ("Space", "Play / pause the moving focus word (on Home: continue reading)"),
                        ("← →", "Move focus word · with Shift: 10 words"),
                        ("↑ ↓", "Previous / next paragraph"),
                        ("[ ]", "Previous / next chapter"),
                        ("Click word / scroll", "Jump the focus to that word / line"),
                        ("V", "Voice on/off — Ryan ♂ or Lily ♀ AI narrator"),
                        ("F", "Dim everything but the focus block"),
                        ("F11", "Zen fullscreen — only the text"),
                        ("+ −", "Font size"),
                        ("/  or  Ctrl+K", "Search chapters & full text"),
                        ("Ctrl+,  or  ⚙", "Settings — theme, highlight, typography, voice, library"),
                        ("Reduce motion", "Settings toggle — stops liquid drift + focus pulse"),
                        ("Ctrl+D", "Bookmark this page"),
                        ("?", "This help"),
                        ("Esc", "Close help · pause · exit zen/settings · back to library"),
                    ];
                    egui::Grid::new("help-grid").num_columns(2).spacing([14.0, 5.0]).show(ui, |ui| {
                        for (k, desc) in rows {
                            ui.label(RichText::new(*k).strong().size(13.5).color(RED_SOFT));
                            ui.label(RichText::new(*desc).size(13.5));
                            ui.end_row();
                        }
                    });
                    ui.add_space(6.0);
                    ui.label(RichText::new("Player bar: transport · speed · voice picker · Voice · focus · A−/A+ · chapters. Everything works fully offline.")
                        .size(12.0).color(TEXT_DIM));
                });
        }

        // remember position when leaving a page / periodically while reading
        if let Some(p) = &self.page {
            let path = p.path.clone();
            if self.saved_pos.get(&path) != Some(&self.focus) {
                self.saved_pos.insert(path, self.focus);
                if self.frames % 180 == 0 { self.persist(); }
            }
        }
    }
}

fn write_bmp(path: &str, img: &egui::ColorImage) {
    let (w, h) = (img.width() as u32, img.height() as u32);
    let row = ((w * 3 + 3) / 4) * 4;
    let data_size = row * h;
    let mut v: Vec<u8> = Vec::with_capacity(54 + data_size as usize);
    v.extend_from_slice(b"BM");
    v.extend_from_slice(&(54 + data_size).to_le_bytes());
    v.extend_from_slice(&[0u8; 4]);
    v.extend_from_slice(&54u32.to_le_bytes());
    v.extend_from_slice(&40u32.to_le_bytes());
    v.extend_from_slice(&(w as i32).to_le_bytes());
    v.extend_from_slice(&(h as i32).to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&24u16.to_le_bytes());
    v.extend_from_slice(&[0u8; 24]);
    for y in (0..h).rev() {
        for x in 0..w {
            let c = img.pixels[(y as usize) * (w as usize) + x as usize];
            v.extend_from_slice(&[c.b(), c.g(), c.r()]);
        }
        v.resize(v.len() + (row - w * 3) as usize, 0);
    }
    let _ = std::fs::write(path, v);
}

fn print_help() {
    println!("RustBook {} — complete offline Rust library, in Rust", env!("CARGO_PKG_VERSION"));
    println!();
    println!("USAGE:");
    println!("  rust-book [OPTIONS] [PAGE.html]");
    println!();
    println!("OPTIONS:");
    println!("  -h, --help       Show this help");
    println!("  -V, --version    Show version");
    println!("  --update         Download and install the latest release, then exit");
    println!();
    println!("ARGS:");
    println!("  PAGE.html        Open this HTML page at startup (e.g. a chapter file)");
    println!();
    println!("ENV:");
    println!("  RUSTBOOK_HOME    Override the data directory (default: install share dir / checkout)");
    println!("  RUSTBOOK_OPEN    Open this page at startup (same as positional arg)");
    println!("  RUSTBOOK_SCREEN  library|reader|settings — screen to show at startup");
    println!("  RUSTBOOK_NO_UPDATE_CHECK  Disable the background update check at startup");
    println!("  RUSTBOOK_UPDATE_API       Release-API URL used by the updater (mirror/testing)");
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut positional: Option<PathBuf> = None;
    for a in &args {
        match a.as_str() {
            "-h" | "--help" => { print_help(); return Ok(()); }
            "-V" | "--version" => { println!("rust-book {}", env!("CARGO_PKG_VERSION")); return Ok(()); }
            "--update" => {
                match cli_update() {
                    Ok(()) => return Ok(()),
                    Err(e) => { eprintln!("rust-book: update failed: {e}"); return Ok(()); }
                }
            }
            s if s.starts_with('-') => eprintln!("rust-book: unknown option {s} (try --help)"),
            s => positional = Some(PathBuf::from(s)),
        }
    }
    let mut opts = eframe::NativeOptions::default();
    opts.viewport = egui::ViewportBuilder::default()
        .with_inner_size([1360.0, 880.0])
        .with_min_inner_size([600.0, 480.0])
        .with_title("RustBook — offline Rust library");
    // resume last page if we have one
    let mut app_state = load_state();
    let last = app_state.last_path.take();
    eframe::run_native(
        "RustBook",
        opts,
        Box::new(move |cc| {
            let mut app = App::new(cc);
            if std::env::var_os("RUSTBOOK_NO_UPDATE_CHECK").is_none() {
                app.start_update_check(false);
            }
            if let Some(p) = &positional {
                app.open_path(p.clone(), "");
            } else if let Ok(p) = std::env::var("RUSTBOOK_OPEN") {
                app.open_path(PathBuf::from(p), "");
            } else if let Some(p) = last {
                if p.exists() {
                    app.open_path(p, "");
                }
            }
            if std::env::var_os("RUSTBOOK_AUTOPLAY").is_some() {
                app.toggle_play();
            }
            match std::env::var("RUSTBOOK_SCREEN").ok().as_deref() {
                Some("settings") => app.open_settings(),
                Some("library") | Some("home") => { app.screen = Screen::Home; app.playing = false; }
                _ => {}
            }
            let _ = &mut app_state;
            Ok(Box::new(app))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_root_joins_library() {
        let got = resolve_book_root(std::path::Path::new("/data"), std::path::Path::new("html/book"));
        assert_eq!(got, PathBuf::from("/data/library/html/book"));
    }

    #[test]
    fn stale_absolute_root_rebases() {
        // temp build workspace from fetch-data clone mode (does not exist)
        let raw = "/home/x/.cache/rust-book/tmp.ABC/repo/library/html/nomicon";
        let got = resolve_book_root(std::path::Path::new("/home/x/.local/share/rust-book"), std::path::Path::new(raw));
        assert_eq!(got, PathBuf::from("/home/x/.local/share/rust-book/library/html/nomicon"));
    }

    #[test]
    fn version_compare() {
        assert!(is_newer_version("v1.0.5", "1.0.4"));
        assert!(is_newer_version("2.0.0", "1.9.9"));
        assert!(!is_newer_version("v1.0.4", "1.0.4"));
        assert!(!is_newer_version("1.0.3", "1.0.4"));
        assert!(is_newer_version("v1.1", "1.0.9"));
    }

    #[test]
    fn json_extract() {
        let s = r#"{"tag_name":"v1.2.3","assets":[{"browser_download_url":"https://x/a.zip"},{"browser_download_url":"https://x/rust-book-v1-linux-x86_64.tar.gz"}]}"#;
        assert_eq!(json_string_after(s, "tag_name").unwrap(), "v1.2.3");
        let urls = json_strings_after(s, "browser_download_url");
        assert_eq!(urls.len(), 2);
        assert!(urls[1].contains("linux-x86_64"));
    }

    #[test]
    fn stitch_theme_keys_roundtrip() {
        for t in [Theme::EditorialDark, Theme::Obsidian, Theme::WarmPaper] {
            assert_eq!(Theme::from_key(t.key()), Some(t));
        }
        assert_eq!(Theme::from_key("bogus"), None);
        assert!(Theme::EditorialDark.is_dark() && Theme::Obsidian.is_dark());
        assert!(!Theme::WarmPaper.is_dark());
        // Editorial Dark token spot-checks (design_system.md)
        assert_eq!(Theme::EditorialDark.bg(), Color32::from_rgb(20, 18, 25));
        assert_eq!(Theme::EditorialDark.accent(), Color32::from_rgb(243, 97, 73));
        assert_eq!(Theme::Obsidian.accent(), AMBER);
        assert_eq!(Theme::WarmPaper.accent(), EMBER_L);
    }

    #[test]
    fn stitch_highlight_measure_keys() {
        for h in [Highlight::Pill, Highlight::Underline, Highlight::Tint] {
            assert_eq!(Highlight::from_key(h.key()), Some(h));
        }
        assert_eq!(Highlight::from_key("glow"), None);
        assert_eq!(Measure::from_key("narrow"), Some(Measure::Narrow));
        assert!(Measure::Wide.width() > Measure::Narrow.width());
    }

    #[test]
    fn stitch_book_categories() {
        assert_eq!(book_category("The Nomicon", "book").0, "Unsafe & FFI");
        assert_eq!(book_category("Edition Guide", "book").1, AMBER);
        assert_eq!(book_category("The Embedded Rust Book", "book").0, "Embedded");
        assert_eq!(book_category("The Cargo Book", "rustdoc").1, CYAN);
        assert_eq!(book_category("std — Standard Library API", "rustdoc").0, "rustdoc");
        assert_eq!(book_category("The Rust Programming Language", "book").1, EMBER);
        assert_eq!(book_category("The Rust Reference", "book").0, "Specification");
    }

    #[test]
    fn responsive_grid_breakpoints() {
        // padding tiers
        assert_eq!(page_padding(400.0), 12.0);
        assert_eq!(page_padding(700.0), 24.0);
        assert_eq!(page_padding(1200.0), 32.0);
        // columns: 252px minimum card + gap, capped at 3
        assert_eq!(grid_cols(260.0, 12.0), 1.0);
        assert_eq!(grid_cols(520.0, 16.0), 2.0); // (520+16)/(252+16) = 2.0
        assert_eq!(grid_cols(626.0, 16.0), 2.0);
        assert_eq!(grid_cols(820.0, 16.0), 3.0);
        assert_eq!(grid_cols(1120.0, 20.0), 3.0); // capped, cards just get wider
        assert_eq!(grid_cols(3000.0, 20.0), 3.0);
    }

    #[test]
    fn absolute_missing_without_html_kept() {
        let raw = "/nonexistent/somewhere/book";
        let got = resolve_book_root(std::path::Path::new("/data"), std::path::Path::new(raw));
        assert_eq!(got, PathBuf::from(raw));
    }
}
