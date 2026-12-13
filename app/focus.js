/* RustBook Focus Reader — word-by-word moving focus, reading dim, follow-scroll.
   Loaded into every offline page (built books + rustup docs). No network. */
(function () {
  if (window.__rustFocus) return;
  window.__rustFocus = true;
  const LS = 'rustfocus:v1';
  let S = { wpm: 185, font: 19, focus: true, follow: true, dark: null };
  try { Object.assign(S, JSON.parse(localStorage.getItem(LS) || '{}')); } catch (e) {}
  const save = () => { try { localStorage.setItem(LS, JSON.stringify(S)); } catch (e) {} };
  const $ = (s, r) => (r || document).querySelector(s);

  /* ---------- typography ---------- */
  function applyFont() { document.documentElement.style.fontSize = S.font + 'px'; const v = $('#rf-font'); if (v) v.textContent = 'A' + S.font; }
  function applyTheme() {
    const dark = S.dark !== null ? S.dark : matchMedia('(prefers-color-scheme: dark)').matches;
    document.body.classList.toggle('rf-dark', dark);
  }
  window.RustFocusAPI = {
    setDark: (d) => { S.dark = d; save(); applyTheme(); },
    setFont: (px) => { S.font = Math.min(28, Math.max(14, px)); save(); applyFont(); },
    font: () => S.font,
    play: () => togglePlay(true),
    pause: () => togglePlay(false),
    toggleFocus: () => setFocus(!S.focus),
    isPlaying: () => playing,
  };

  /* ---------- word wrapping (lazy, only readable blocks) ---------- */
  let words = [], blocks = [], wrapped = false;
  const SKIP = 'script,style,noscript,nav,header,footer,aside,.sidebar,.nav,.menu,.header,.footer,#sidebar,#nav,.playground,.tools,.toolbar,button,input,textarea,select,svg';
  function readableRoots() {
    // mdBook main, rustdoc main, generic article/main, else body minus chrome
    const sels = ['main', 'article', '.content', '#content', '.main-content', '.docblock', 'body'];
    for (const s of sels) { const el = $(s); if (el && el.innerText && el.innerText.trim().length > 80) return [el]; }
    return [document.body];
  }
  function wrap() {
    if (wrapped) return; wrapped = true;
    const blockSel = 'p,li,h1,h2,h3,h4,h5,h6,blockquote,td,th,dt,dd,caption,pre';
    const seen = new Set();
    document.querySelectorAll(blockSel).forEach((b) => {
      if (b.closest(SKIP)) return;
      let rootBlock = b;
      // skip blocks nested inside another captured block (walk text nodes of leaf-ish blocks)
      if (b.parentElement && b.parentElement.closest(blockSel) && !['LI'].includes(b.parentElement.tagName)) return;
      const walker = document.createTreeWalker(b, NodeFilter.SHOW_TEXT, {
        acceptNode(n) {
          if (!n.nodeValue.trim()) return NodeFilter.FILTER_REJECT;
          const p = n.parentElement;
          if (!p || p.closest(SKIP) || p.closest('script,style')) return NodeFilter.FILTER_REJECT;
          return NodeFilter.FILTER_ACCEPT;
        }
      });
      const bw = [];
      let node;
      const texts = [];
      while ((node = walker.nextNode())) texts.push(node);
      texts.forEach((t) => {
        if (seen.has(t)) return; seen.add(t);
        const frag = document.createDocumentFragment();
        t.nodeValue.split(/(\s+)/).forEach((part) => {
          if (!part) return;
          if (/^\s+$/.test(part)) frag.appendChild(document.createTextNode(part));
          else {
            const sp = document.createElement('span');
            sp.className = 'rf-w'; sp.textContent = part;
            frag.appendChild(sp); bw.push(sp);
          }
        });
        t.parentNode.replaceChild(frag, t);
      });
      if (bw.length) { b.classList.add('rf-block'); blocks.push({ el: b, words: bw }); bw.forEach(w => words.push(w)); }
    });
    // sort words in document order
    words.sort((a, b) => {
      const r = a.compareDocumentPosition(b);
      return (r & Node.DOCUMENT_POSITION_FOLLOWING) ? -1 : 1;
    });
  }

  /* ---------- focus / play engine ---------- */
  let idx = -1, playing = false, timer = null;
  const posKey = 'rustfocus:pos:' + location.pathname;
  function wordAt(i) { return words[Math.max(0, Math.min(words.length - 1, i))]; }
  function setIdx(i, scroll) {
    wrap();
    if (!words.length) return;
    idx = Math.max(0, Math.min(words.length - 1, i));
    document.querySelectorAll('.rf-w.rf-now').forEach(e => e.classList.remove('rf-now'));
    const w = words[idx];
    w.classList.add('rf-now');
    const blk = w.closest('.rf-block');
    blocks.forEach(b => b.el.classList.toggle('rf-active', b.el === blk));
    if (scroll !== false && S.follow) followWord(w);
    const pr = $('#rf-prog'); if (pr) pr.style.width = ((idx + 1) / words.length * 100).toFixed(1) + '%';
    const lb = $('#rf-label'); if (lb) lb.textContent = (idx + 1) + ' / ' + words.length;
    try { localStorage.setItem(posKey, String(idx)); } catch (e) {}
  }
  function followWord(w) {
    // Keep the now-reading word locked at ~38% viewport height: eyes never hunt.
    const r = w.getBoundingClientRect();
    const target = window.scrollY + r.top + r.height / 2 - innerHeight * 0.38;
    window.scrollTo({ top: Math.max(0, target), behavior: 'smooth' });
  }
  function tick() {
    if (idx >= words.length - 1) { togglePlay(false); return; }
    const w = words[idx] ? words[idx].textContent : '';
    const end = /[.!?…]$/.test(w), comma = /[,;:]$/.test(w);
    setIdx(idx + 1);
    const base = 60000 / S.wpm;
    timer = setTimeout(tick, base * (end ? 1.9 : comma ? 1.35 : 1));
  }
  function togglePlay(force) {
    wrap();
    if (!words.length) return;
    playing = force === undefined ? !playing : force;
    document.body.classList.toggle('rf-playing', playing);
    const b = $('#rf-play'); if (b) b.textContent = playing ? '❚❚ Pause' : '▶ Read';
    clearTimeout(timer);
    if (playing) { if (idx < 0) idx = nearestIdx(); tick(); }
  }
  function nearestIdx() { // first word at/below focus line
    wrap(); const y = innerHeight * 0.38;
    for (let i = 0; i < words.length; i++) { const r = words[i].getBoundingClientRect(); if (r.bottom >= y) return i; }
    return 0;
  }
  function setFocus(on) {
    S.focus = on; save();
    document.body.classList.toggle('rf-focusmode', on);
    if (on && idx < 0) setIdx(nearestIdx(), false);
  }
  function paraJump(dir) {
    wrap(); if (idx < 0) idx = nearestIdx();
    const blk = words[idx].closest('.rf-block');
    const bi = blocks.findIndex(b => b.el === blk);
    const nb = blocks[Math.max(0, Math.min(blocks.length - 1, bi + dir))];
    if (nb) setIdx(words.indexOf(nb.words[0]));
  }

  /* ---------- toolbar UI ---------- */
  function toolbar() {
    if ($('#rf-bar')) return;
    const bar = document.createElement('div'); bar.id = 'rf-bar';
    bar.innerHTML =
      '<button id="rf-play" title="Play / pause word focus (Space)">▶ Read</button>' +
      '<button id="rf-prev" title="Previous word (←)">‹</button><button id="rf-next" title="Next word (→)">›</button>' +
      '<button id="rf-pp" title="Previous paragraph (↑)">↑ §</button><button id="rf-np" title="Next paragraph (↓)">↓ §</button>' +
      '<label class="rf-sp">⚡ <input id="rf-wpm" type="range" min="60" max="420" step="5"> <b id="rf-wpmv"></b></label>' +
      '<button id="rf-fminus" title="Smaller text">A−</button><b id="rf-font"></b><button id="rf-fplus" title="Larger text">A+</button>' +
      '<button id="rf-focus" title="Focus mode: dim everything but now-reading word (F)">◎ Focus</button>' +
      '<button id="rf-top" title="Top of page (Home)">⌂</button><span id="rf-label"></span>';
    document.body.appendChild(bar);
    const prog = document.createElement('div'); prog.id = 'rf-progwrap'; prog.innerHTML = '<div id="rf-prog"></div>';
    document.body.appendChild(prog);
    const wpm = $('#rf-wpm'); wpm.value = S.wpm;
    const upd = () => { $('#rf-wpmv').textContent = S.wpm + ' wpm'; };
    wpm.addEventListener('input', () => { S.wpm = +wpm.value; save(); upd(); });
    upd(); applyFont();
    $('#rf-play').onclick = () => togglePlay();
    $('#rf-prev').onclick = () => { togglePlay(false); setIdx(idx - 1); };
    $('#rf-next').onclick = () => { togglePlay(false); setIdx(idx + 1); };
    $('#rf-pp').onclick = () => paraJump(-1);
    $('#rf-np').onclick = () => paraJump(1);
    $('#rf-fminus').onclick = () => window.RustFocusAPI.setFont(S.font - 1);
    $('#rf-fplus').onclick = () => window.RustFocusAPI.setFont(S.font + 1);
    $('#rf-focus').onclick = () => setFocus(!S.focus);
    $('#rf-top').onclick = () => { togglePlay(false); window.scrollTo({ top: 0, behavior: 'smooth' }); };
    // click any word -> it becomes the now-reading word
    document.addEventListener('click', (e) => {
      const w = e.target.closest && e.target.closest('.rf-w');
      if (w) { wrap(); setIdx(words.indexOf(w), false); }
    });
    // scroll progress (when not playing)
    addEventListener('scroll', () => {
      if (playing) return;
      const h = document.documentElement;
      const p = h.scrollTop / Math.max(1, h.scrollHeight - h.clientHeight);
      const pr = $('#rf-prog'); if (pr) pr.style.width = (p * 100).toFixed(1) + '%';
    }, { passive: true });
  }

  document.addEventListener('keydown', (e) => {
    if (/INPUT|TEXTAREA|SELECT/.test(document.activeElement.tagName) && e.key !== 'Escape') return;
    const k = e.key;
    if (k === ' ') { e.preventDefault(); togglePlay(); }
    else if (k === 'ArrowRight') { togglePlay(false); setIdx((idx < 0 ? nearestIdx() : idx) + 1); }
    else if (k === 'ArrowLeft') { togglePlay(false); setIdx((idx < 0 ? nearestIdx() : idx) - 1); }
    else if (k === 'ArrowDown' && e.altKey) { e.preventDefault(); paraJump(1); }
    else if (k === 'ArrowUp' && e.altKey) { e.preventDefault(); paraJump(-1); }
    else if (k === 'f' || k === 'F') setFocus(!S.focus);
    else if (k === '+' || k === '=') window.RustFocusAPI.setFont(S.font + 1);
    else if (k === '-') window.RustFocusAPI.setFont(S.font - 1);
    else if (k === 'Home') { togglePlay(false); window.scrollTo({ top: 0, behavior: 'smooth' }); }
    else if (k === 'Escape') { togglePlay(false); setFocus(false); }
  });

  function init() {
    applyTheme(); toolbar(); applyFont();
    if (S.focus) setFocus(true);
    try { const p = localStorage.getItem(posKey); if (p !== null && +p > 0) setIdx(+p, false); } catch (e) {}
  }
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init); else init();
})();
