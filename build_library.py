#!/usr/bin/env python3
"""Build the complete offline Rust library:
 1. Cloned mdBook sources (library/src-books/*) -> library/html/<book>/ via mdbook
 2. Injects the Focus Reader (app/focus.css + app/focus.js) into every built page
 3. Indexes the locally installed rustup docs (std/core/cargo/reference/...)
 4. Writes library/index.json consumed by the GTK app + full-text search index
Run:  python3 build_library.py [--skip-mdbook]
"""
import argparse, html as htmlmod, json, os, re, shutil, subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
SRC = ROOT / "library/src-books"
OUT = ROOT / "library/html"
APP = ROOT / "app"
SYSROOT_HTML = Path(subprocess.check_output(
    ["rustc", "--print", "sysroot"], text=True).strip()) / "share/doc/rust/html"

BOOK_META = {
    "book":           ("The Rust Programming Language", "The book — ownership, borrowing, lifetimes, traits, iterators."),
    "rust-by-example":("Rust by Example", "200+ runnable mini-examples, one concept per page."),
    "reference":      ("The Rust Reference", "Precise language specification."),
    "nomicon":        ("The Nomicon", "Unsafe Rust: UB, transmutation, FFI internals."),
    "edition-guide":  ("Edition Guide", "2024 / 2021 / 2018 edition migrations & features."),
    "embedded-book":  ("The Embedded Rust Book", "No_std, interrupts, concurrency on microcontrollers."),
}
# rustup offline docs: dir -> (title, blurb). Entry page is <dir>/index.html
RUSTDOC_META = {
    "book":           ("The Rust Programming Language (rustup)", "Offline copy shipped with rustc."),
    "rust-by-example":("Rust by Example (rustup)", "Offline copy shipped with rustc."),
    "reference":      ("The Rust Reference (rustup)", ""),
    "nomicon":        ("The Nomicon (rustup)", ""),
    "edition-guide":  ("Edition Guide (rustup)", ""),
    "embedded-book":  ("Embedded Rust Book (rustup)", ""),
    "cargo":          ("The Cargo Book", "Build tool: manifests, features, workspaces, publishing."),
    "rustc":          ("The rustc Book", "Compiler flags, targets, pass-through options."),
    "std":            ("std — Standard Library API", "Every type, trait & function in std. Use page search (Ctrl+K in app)."),
    "core":           ("core — Core Library API", "no_std fundamentals."),
    "alloc":          ("alloc — Allocator API", "Box, Vec, String & friends."),
    "proc_macro":     ("proc_macro API", "Procedural macro support types."),
    "error_codes":    ("Error Code Index", "Every E0xxx compiler error explained."),
    "unstable-book":  ("The Unstable Book", "Rustc features not yet stable."),
    "style-guide":    ("Rust Style Guide", ""),
    "clippy":         ("Clippy Lints", "Lint reference."),
    "rustdoc":        ("The rustdoc Book", "Documentation tool guide."),
}

def mdbook_build():
    OUT.mkdir(parents=True, exist_ok=True)
    for name in BOOK_META:
        src = SRC / name
        if not (src / "book.toml").exists():
            # some repos keep book config at root book.toml or src/ only
            if not (src / "src").exists():
                print(f"  skip {name}: no mdbook source"); continue
        dest = OUT / name
        print(f"  mdbook {name} -> {dest.relative_to(ROOT)}")
        r = subprocess.run(["mdbook", "build", str(src), "-d", str(dest)],
                           capture_output=True, text=True)
        if r.returncode != 0:
            print(f"    WARN mdbook failed:\n{(r.stderr or r.stdout)[-800:]}")

def inject_focus():
    css, js = APP / "focus.css", APP / "focus.js"
    n = 0
    for f in OUT.rglob("*.html"):
        depth = len(f.relative_to(OUT.parent).parts) - 2  # parts below book root
        root = OUT / f.relative_to(OUT).parts[0]
        rel = f.relative_to(root)
        prefix = "../" * max(0, len(rel.parts) - 1)
        shutil.copy2(css, root / "rustfocus.css"); shutil.copy2(js, root / "rustfocus.js")
        t = f.read_text(errors="ignore")
        if "rustfocus.css" in t: continue
        tag = (f'<link rel="stylesheet" href="{prefix}rustfocus.css">'
               f'<script src="{prefix}rustfocus.js"></script></body>')
        t2, c = re.subn(r"</body>\s*</html>\s*$", tag + "</html>", t) if "</body>" in t else (t, 0)
        if c == 0: t2 = t + tag
        f.write_text(t2); n += 1
    print(f"  injected focus assets into {n} pages")

def chapters_from_summary(book_id, html_root):
    """Best source: the book's own SUMMARY.md (titles + reading order)."""
    for cand in [SRC / book_id / "src" / "SUMMARY.md", SRC / book_id / "SUMMARY.md"]:
        if not cand.exists(): continue
        out, seen = [], set()
        for line in cand.read_text(errors="ignore").splitlines():
            m = re.match(r'^(\s*)[-*]?\s*\[([^\]]+)\]\(([^)]+\.md)(?:#[^)]*)?\)', line)
            if not m: continue
            indent, title, md = len(m.group(1)), m.group(2).strip(), m.group(3)
            p = md[:-3] + ".html"
            if p.endswith("README.html"): p = p[:-len("README.html")] + "index.html"
            if p in seen or not (html_root / p).exists(): continue
            seen.add(p)
            out.append({"title": ("  " * (indent // 2)) + title, "path": p})
        if out: return out
    return []

def summary_chapters(book_id, html_root):
    """Parse sidebar chapter links from the book's first page (mdBook nav)."""
    chapters, seen = [], set()
    first = html_root / "index.html"
    if not first.exists():
        cands = sorted(html_root.glob("*.html"));  first = cands[0] if cands else None
    if not first: return chapters
    t = first.read_text(errors="ignore")
    for m in re.finditer(r'<a[^>]+href="([^"]+\.html)(?:#[^"]*)?"[^>]*>(.*?)</a>', t, re.S):
        href, title = m.group(1), re.sub(r"<[^>]+>", "", m.group(2)).strip()
        title = htmlmod.unescape(title)
        if not title or href.startswith("http") or title.lower() in ("next", "previous"): continue
        # only sidebar/toC chapter links: heuristic = appears before main content heading area
        if href in seen: continue
        if not (html_root / href).exists(): continue
        seen.add(href); chapters.append({"title": title[:90], "path": href})
    return chapters[:400]

def strip_text(t):
    t = re.sub(r"<(script|style)[\s\S]*?</\1>", " ", t)
    t = re.sub(r"<[^>]+>", " ", t)
    return re.sub(r"\s+", " ", htmlmod.unescape(t)).strip()

def build_index():
    books = []
    for name, (title, blurb) in BOOK_META.items():
        html_root = OUT / name
        if not html_root.exists(): continue
        books.append({"id": name, "title": title, "blurb": blurb, "kind": "book",
                      "root": str(html_root.relative_to(ROOT / "library")), "entry": "index.html",
                      "chapters": chapters_from_summary(name, html_root) or summary_chapters(name, html_root)})
        print(f"  {title}: {len(books[-1]['chapters'])} chapters")
    if SYSROOT_HTML.exists():
        for name, (title, blurb) in RUSTDOC_META.items():
            d = SYSROOT_HTML / name
            if not d.exists(): continue
            books.append({"id": "rustdoc-" + name, "title": title, "blurb": blurb, "kind": "rustdoc",
                          "root": str(d), "entry": "index.html",
                          "chapters": chapters_from_summary(name, d) or summary_chapters(name, d) if name not in ("std", "core", "alloc") else
                                      [{"title": title, "path": "index.html"}]})
    # full-text index over the 6 converted books only (rustdoc has its own search.index)
    texts = {}
    for b in books:
        if b["kind"] != "book": continue
        root = Path(b["root"])
        for f in root.rglob("*.html"):
            try: texts[str(f.relative_to(root))] = strip_text(f.read_text(errors="ignore"))[:60000]
            except Exception: pass
        # key by book id for app lookup
    idx = {"generated_from": str(SYSROOT_HTML), "books": books, "texts_note": "per-book texts joined in app"}
    (ROOT / "library").mkdir(exist_ok=True)
    (ROOT / "library/index.json").write_text(json.dumps(idx, indent=1, ensure_ascii=False))
    (ROOT / "library/texts.json").write_text(json.dumps({b["id"]: {k: v for k, v in texts.items()
        if (Path(b["root"]) / k).exists()} for b in books if b["kind"] == "book"}, ensure_ascii=False))
    size = sum(f.stat().st_size for f in OUT.rglob("*") if f.is_file()) if OUT.exists() else 0
    print(f"index.json: {len(books)} books, texts for search, built HTML = {size/1e6:.1f} MB")
    print(f"rustup docs root: {SYSROOT_HTML} (linked live, always matches your rustc)")

if __name__ == "__main__":
    ap = argparse.ArgumentParser(); ap.add_argument("--skip-mdbook", action="store_true"); a = ap.parse_args()
    if not a.skip_mdbook: mdbook_build()
    OUT.mkdir(parents=True, exist_ok=True)
    inject_focus(); build_index()
    print("Done. Launch: ./rust-book")
