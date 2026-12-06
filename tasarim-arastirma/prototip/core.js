/* Rowl prototip çekirdeği: durum, geri al, yönlendirme, ortak katmanlar. */
let S = null; // açık proje (proje.js kurar)
const U = { view: 'projeler', scene: 's1', sel: { k: 'block', id: 'b3' }, left: 'sahneler', zoom: 1, pan: { x: 40, y: 70 }, open: { c1: true, c2: false }, dirty: false };
const V = {}; // görünüm çiziciler
const A = {}; // eylemler
const $ = (q, r = document) => r.querySelector(q);
const $$ = (q, r = document) => [...r.querySelectorAll(q)];
const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const ic = (n, s = 16, c = 'currentColor', w = 1.5) => n === 'play'
  ? `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="${c}" aria-hidden="true"><path d="M5 3.2v9.6a.6.6 0 00.9.5l7.6-4.8a.6.6 0 000-1L5.9 2.7a.6.6 0 00-.9.5z"/></svg>`
  : n === 'pause' ? `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="${c}" aria-hidden="true"><rect x="4" y="3" width="2.8" height="10" rx="1"/><rect x="9.2" y="3" width="2.8" height="10" rx="1"/></svg>`
  : `<svg width="${s}" height="${s}" viewBox="0 0 16 16" fill="none" stroke="${c}" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICONS[n] || ''}</svg>`;
const KIND = { narr: ['book', 'Anlatım'], line: ['talk', 'Konuşma'], choice: ['choice', 'Seçim'], input: ['edit', 'Oyuncu yazsın'], jump: ['jump', 'Sahneye git'], if: ['cond', 'Koşul'], elif: ['cond', 'Değilse eğer'], else: ['cond', 'Değilse'], end: ['cond', 'Koşul sonu'], wait: ['wait', 'Bekle'], set: ['var', 'Değişken değiştir'], script: ['code', 'Betik'], bg: ['image', 'Arka planı değiştir'], show: ['person', 'Karakter girsin'], hide: ['person', 'Karakter çıksın'], fx: ['fx', 'Efekt'], sound: ['music', 'Ses ya da müzik'], note: ['note', 'Not'] };
const POS = { sol: 'Sol', orta: 'Orta', sag: 'Sağ', serbest: 'Serbest' };
const POSX = { sol: 26, orta: 50, sag: 74 };
let uid = 0; const nid = p => p + (++uid).toString(36) + Math.random().toString(36).slice(2, 6);
const posX = (b, def = 50) => b?.pos === 'serbest' ? (b.x ?? 50) : POSX[b?.pos] ?? def;
const selectH = (opts, val, on, attr = '') => `<select class="field" ${attr} onchange="${on}">${opts.map(([v, n]) => `<option value="${esc(v)}" ${String(val ?? '') === String(v) ? 'selected' : ''}>${esc(n)}</option>`).join('')}</select>`;

/* geri al / yinele */
const H = { past: [], fut: [] };
function snap() { return JSON.stringify(S); }
function mut(label, fn) { H.past.push(snap()); if (H.past.length > 80) H.past.shift(); H.fut = []; fn(); U.dirty = true; savedSoon(); render(); }
function restore(j) { const o = JSON.parse(j); for (const k of Object.keys(S)) delete S[k]; Object.assign(S, o); persist(); }
A.undo = () => { if (!H.past.length) return; H.fut.push(snap()); restore(H.past.pop()); render(); toast('Geri alındı'); };
A.redo = () => { if (!H.fut.length) return; H.past.push(snap()); restore(H.fut.pop()); render(); };
let saveT; function savedSoon() { persist(); clearTimeout(saveT); saveT = setTimeout(() => { U.dirty = false; const e = $('#saved'); if (e) e.textContent = U.saveErr ? 'Yalnız bu sekmede' : 'Kaydedildi'; }, 900); }

/* yardımcılar */
const scene = (id = U.scene) => S.scenes[id];
/* arka plan: yüklenen resim, varlık, yerleşik çizim ya da düz renk; hiçbiri yoksa boş zemin */
function bgOf(s, P = S) {
  if (!s) return { color: '#17181C' };
  if (s.bgUrl) return { url: s.bgUrl };
  if (s.bgAsset) { const a = P.assets.find(x => x.id === s.bgAsset); if (a) return a.url ? { url: a.url, name: a.name } : { art: a.art, name: a.name }; }
  if (s.bg && ART_RAW['scene_' + s.bg]) return { art: s.bg };
  return { color: s.bgColor || '#17181C', none: !s.bgColor };
}
function bgArt(d) {
  if (d.url) return `<img src="${d.url}" alt="" style="position:absolute;inset:0;width:100%;height:100%;object-fit:cover">`;
  if (d.art) return ART.scene(d.art);
  return `<div style="position:absolute;inset:0;background:${d.color}"></div>`;
}
const sceneArt = (s, P) => bgArt(bgOf(s, P));
const BGN = { cliff: 'Fener, gece', cliff_dry: 'Gece gökyüzü', town: 'Kasaba, akşam', hills: 'Vadi, sis', cliff_keeper: 'Fener' };
function bgName(s) { const d = bgOf(s); return d.name || (d.art ? BGN[d.art] || d.art : d.url ? 'Yüklenen resim' : d.none ? 'Arka plan yok' : 'Düz renk'); }
const blockById = id => { for (const [sid, sc] of Object.entries(S.scenes)) { const b = sc.blocks.find(x => x.id === id); if (b) return [b, sid]; } return [null, null]; };
function reach() { const seen = new Set([S.start]); const st = [S.start]; while (st.length) { const s = S.scenes[st.pop()]; if (!s) continue; for (const b of s.blocks) { const tos = b.t === 'choice' ? b.options.map(o => o.to) : b.t === 'jump' ? [b.to] : []; for (const t of tos) if (t && !seen.has(t) && S.scenes[t]) { seen.add(t); st.push(t); } } } return seen; }
function edges() { const out = []; for (const [sid, s] of Object.entries(S.scenes)) s.blocks.forEach(b => { if (b.t === 'choice') b.options.forEach((o, i) => o.to && out.push({ from: sid, to: o.to, i, n: b.options.length, label: o.text })); if (b.t === 'jump' && b.to) out.push({ from: sid, to: b.to, i: -1 }); }); return out; }
function lastLine(sid) { const bl = scene(sid).blocks.filter(b => b.t === 'line'); return bl[bl.length - 1]; }
function curLine() { if (U.sel.k === 'block') { const [b] = blockById(U.sel.id); if (b && b.t === 'line') return b; } return lastLine(U.scene); }

/* ifadeler: karakter başına yazar tanımlı, sınırsız */
const MOUTH = { agiz1: '<path d="M10.3 12.9c.6 1.2 2.8 1.2 3.4 0z" fill="#3A2A24" stroke="#4A3A32" stroke-width="1"/>', agiz2: '<ellipse cx="12" cy="13.7" rx="1.8" ry="1.45" fill="#3A2A24" stroke="#4A3A32" stroke-width="1"/>' };
const SRC_TR = { ifade: 'Seçili ifade', kirp: 'Gözler kapalı', agiz1: 'Ağız yarı açık', agiz2: 'Ağız açık' };
function exprOf(cid, eid) { const c = S.characters[cid]; return c?.exprs.find(e => e.id === eid) || c?.exprs[0]; }
const exprName = (cid, eid) => exprOf(cid, eid)?.name || 'İfade yok';
function exprArt(cid, eid, v = '', opt = {}) {
  const e = exprOf(cid, eid);
  if (v && v.startsWith('ifade:')) return exprArt(cid, v.slice(6), '', opt);
  if (v && v.startsWith('url:')) return `<img src="${v.slice(4)}" alt="" style="width:100%;display:block">`;
  if (!e) return `<div style="width:100%;aspect-ratio:200/250;display:flex;align-items:center;justify-content:center;color:var(--t4)">${ic('person', 28)}</div>`;
  if (e.url) return `<img src="${e.url}" alt="" style="width:100%;display:block">`;
  let s = ART.bust(e.art, { blink: v === 'kirp', bg: opt.bg });
  if (MOUTH[v]) s = s.replace(/<path d="[^"]*" stroke="#4A3A32" stroke-width="1.3"\/>/, MOUTH[v]);
  return s;
}
/* animasyon klibi: kare izi resmi seçer, değer izleri ana kareler arasında yumuşak geçer */
function animEval(clip, fr) {
  const o = { src: '', scale: 100, rot: 0, dx: 0, dy: 0, op: 100 };
  for (const tr of clip.tracks) {
    if (tr.off) continue;
    const ks = [...tr.keys].sort((a, b) => a.f - b.f); if (!ks.length) continue;
    if (tr.t === 'kare') { let k = ks[0]; for (const x of ks) if (x.f <= fr) k = x; o.src = k.src; continue; }
    if (tr.t === 'ses') continue;
    let a = ks[0], b = ks[ks.length - 1];
    for (let i = 0; i < ks.length - 1; i++) if (ks[i].f <= fr && ks[i + 1].f >= fr) { a = ks[i]; b = ks[i + 1]; break; }
    let v = a.v; if (b.f > a.f && fr >= a.f && fr <= b.f) { const t = (fr - a.f) / (b.f - a.f); const e = t * t * (3 - 2 * t); v = a.v + (b.v - a.v) * e; } else if (fr > b.f) v = b.v;
    ({ olcek: () => o.scale = v, donus: () => o.rot = v, konumx: () => o.dx = v, konumy: () => o.dy = v, saydam: () => o.op = v })[tr.t]?.();
  }
  return o;
}
const WHEN = { bosta: 'Boştayken hep', konusurken: 'Konuşurken', rastgele: 'Rastgele aralıkla', elle: 'Satırdan çağrılınca', giris: 'Sahneye girerken' };
const TRACK = { kare: ['image', 'Kare dizisi'], olcek: ['fit', 'Ölçek'], donus: ['undo', 'Döndürme'], konumx: ['back', 'Konum X'], konumy: ['down', 'Konum Y'], saydam: ['eye', 'Saydamlık'], ses: ['sound', 'Ses olayı'] };

/* sahne nesneleri: her nesne ad + konum + bileşenler; boş nesne başka nesneleri taşır */
function ensureObjs(sid) {
  const s = S.scenes[sid]; if (s.objs) return s.objs;
  const who = [...new Set(s.blocks.filter(b => b.t === 'line').map(b => b.who))];
  s.objs = [{ id: nid('o'), name: 'Arka plan', x: 50, y: 50, w: 100, lock: true, comps: [{ t: 'resim', bg: true }] },
    ...who.map(c => ({ id: nid('o'), name: S.characters[c]?.name || c, x: 50, y: 100, w: 30, comps: [{ t: 'karakter', char: c }] })),
    { id: nid('o'), name: 'Konuşma kutusu', x: 50, y: 84, w: 92, lock: true, comps: [{ t: 'kutu' }] }];
  return s.objs;
}
const objById = (id, sid = U.scene) => ensureObjs(sid).find(o => o.id === id);
const kidsOf = (id, sid = U.scene) => ensureObjs(sid).filter(o => o.parent === id);
function descOf(id, sid = U.scene) { const out = []; const st = [id]; while (st.length) { const p = st.pop(); kidsOf(p, sid).forEach(k => { out.push(k); st.push(k.id); }); } return out; }
function hiddenUp(o, sid = U.scene) { let p = o; while (p) { if (p.hidden) return true; p = p.parent && objById(p.parent, sid); } return false; }

/* yüzen katman yerleşimi */
function placeFl(m, anchor, opt = {}) {
  const r = anchor.getBoundingClientRect(); let x = opt.x ?? r.left, y = opt.y ?? r.bottom + 6;
  const mw = m.offsetWidth, mh = m.offsetHeight;
  if (x + mw > innerWidth - 8) x = innerWidth - mw - 8; if (y + mh > innerHeight - 8) y = Math.max(8, (opt.y ?? r.top) - mh - 6);
  m.style.left = Math.max(8, x) + 'px'; m.style.top = y + 'px';
}
function popover(anchor, html, setup, opt = {}) {
  closeMenu();
  const m = document.createElement('div'); m.className = 'fl menu'; m.id = 'menu'; m.style.padding = '8px'; if (opt.w) m.style.width = opt.w + 'px';
  m.innerHTML = html; document.body.append(m); placeFl(m, anchor, opt);
  m._key = e => { if (e.key === 'Escape') { e.preventDefault(); closeMenu(); } };
  document.addEventListener('keydown', m._key, true);
  setTimeout(() => document.addEventListener('pointerdown', closeOutside, true));
  setup && setup(m); return m;
}
/* yerinde ad değiştirme (prompt yok) */
function renameInline(el, cur, done) {
  const inp = document.createElement('input'); inp.className = 'field'; inp.value = cur; inp.style.height = '26px'; inp.style.width = '100%';
  el.replaceWith(inp); inp.focus(); inp.select();
  let fin = false; const end = ok => { if (fin) return; fin = true; const v = inp.value.trim(); if (ok && v && v !== cur) done(v); else render(); };
  inp.onkeydown = e => { e.stopPropagation(); if (e.key === 'Enter') end(true); if (e.key === 'Escape') end(false); };
  inp.onblur = () => end(true); inp.onclick = e => e.stopPropagation();
}

/* bildirim */
function toast(msg, undo) {
  let box = $('.toasts'); if (!box) { box = document.createElement('div'); box.className = 'toasts'; document.body.append(box); }
  const t = document.createElement('div'); t.className = 'toast'; t.setAttribute('role', 'status');
  t.innerHTML = `<span>${esc(msg)}</span>${undo ? '<button>Geri al</button>' : ''}<button aria-label="Kapat" style="width:28px;padding:0;color:inherit;opacity:.6">${ic('close', 12)}</button>`;
  const bs = t.querySelectorAll('button'); if (undo) bs[0].onclick = () => { undo(); t.remove(); };
  bs[bs.length - 1].onclick = () => t.remove();
  box.append(t); if (box.children.length > 2) box.firstChild.remove();
  let left = undo ? 8000 : 4000, t0 = Date.now(), tm; const go = () => tm = setTimeout(() => t.remove(), left);
  t.onmouseenter = () => { clearTimeout(tm); left -= Date.now() - t0; }; t.onmouseleave = () => { t0 = Date.now(); go(); }; go();
}

/* onay penceresi */
function confirmDlg({ title, body, ok = 'Tamam', danger }) {
  return new Promise(res => {
    const w = document.createElement('div'); w.className = 'scrim';
    w.innerHTML = `<div class="fl dlgw" role="alertdialog" aria-labelledby="dt"><div id="dt" style="font-size:15px;line-height:22px;font-weight:600">${esc(title)}</div><p style="margin:6px 0 0;color:var(--t2);line-height:20px;white-space:pre-line">${esc(body)}</p><div style="margin-top:20px;display:flex;justify-content:flex-end;gap:8px"><button class="b sec" data-x="0">Vazgeç</button><button class="b ${danger ? 'danger' : 'pri'}" data-x="1">${esc(ok)}</button></div></div>`;
    const close = v => { w.remove(); document.removeEventListener('keydown', k); res(v); };
    const k = e => { if (e.key === 'Escape') close(false); };
    w.onclick = e => { if (e.target === w) close(false); const x = e.target.closest('[data-x]'); if (x) close(x.dataset.x === '1'); };
    document.addEventListener('keydown', k); document.body.append(w); w.querySelector('[data-x="0"]').focus();
  });
}

/* açılır menü */
function menu(anchor, items, opt = {}) {
  closeMenu();
  const m = document.createElement('div'); m.className = 'fl menu'; m.setAttribute('role', 'menu'); m.id = 'menu';
  m.innerHTML = items.map((it, i) => it === '-' ? '<div class="msep"></div>' : it.head ? `<div class="mhead">${esc(it.head)}</div>` :
    `<button class="mi ${it.danger ? 'dan' : ''} ${i === (opt.hot ?? -1) ? 'hot' : ''}" role="menuitem" data-i="${i}" ${it.disabled ? 'disabled style="opacity:.45"' : ''}>${it.icon ? ic(it.icon, 14) : ''}<span>${esc(it.label)}</span>${it.k ? `<span class="k">${esc(it.k)}</span>` : ''}</button>`).join('');
  document.body.append(m);
  placeFl(m, anchor, opt);
  m.onclick = e => { const b = e.target.closest('[data-i]'); if (!b || b.disabled) return; const it = items[+b.dataset.i]; closeMenu(); it.run && it.run(); };
  const btns = () => $$('.mi:not([disabled])', m); let hi = opt.hot ?? -1;
  m._key = e => { const bs = btns(); if (!bs.length) return; if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); hi = (bs.indexOf($('.mi.hot', m)) + (e.key === 'ArrowDown' ? 1 : -1) + bs.length) % bs.length; bs.forEach((b, j) => b.classList.toggle('hot', j === hi)); } if (e.key === 'Enter') { const h = $('.mi.hot', m); if (h) { e.preventDefault(); h.click(); } } if (e.key === 'Escape') { closeMenu(); opt.onEsc && opt.onEsc(); } };
  document.addEventListener('keydown', m._key, true);
  setTimeout(() => document.addEventListener('pointerdown', closeOutside, true));
  return m;
}
function closeOutside(e) { const m = $('#menu'); if (m && !m.contains(e.target)) closeMenu(); }
function closeMenu() { const m = $('#menu'); if (m) { document.removeEventListener('keydown', m._key, true); m.remove(); } document.removeEventListener('pointerdown', closeOutside, true); }

/* ipucu */
let tipT; document.addEventListener('pointerover', e => {
  const t = e.target.closest('[data-tip]'); clearTimeout(tipT); $('.tip')?.remove(); if (!t || e.pointerType === 'touch') return;
  tipT = setTimeout(() => { const d = document.createElement('div'); d.className = 'tip'; const [a, k] = t.dataset.tip.split('|'); d.innerHTML = esc(a) + (k ? `<span class="kbd">${esc(k)}</span>` : ''); document.body.append(d); const r = t.getBoundingClientRect(); let x = r.left + r.width / 2 - d.offsetWidth / 2; x = Math.max(8, Math.min(x, innerWidth - d.offsetWidth - 8)); d.style.left = x + 'px'; d.style.top = (r.bottom + 8 + d.offsetHeight > innerHeight ? r.top - d.offsetHeight - 8 : r.bottom + 8) + 'px'; }, 300);
});
document.addEventListener('pointerdown', () => { clearTimeout(tipT); $('.tip')?.remove(); });

/* yönlendirme */
const VIEWS = ['projeler', 'yaz', 'akis', 'sahne', 'onizleme', 'varliklar', 'karakter', 'animasyon', 'ayarlar'];
function go(v) { if (location.hash.slice(1) !== v) location.hash = v; else route(); }
function route() { const h = location.hash.slice(1); U.view = VIEWS.includes(h) ? h : 'projeler'; if (S.__ghost && !['projeler', 'varliklar'].includes(U.view)) U.view = 'projeler'; closeMenu(); render(); }
addEventListener('hashchange', route);
function render() {
  const app = $('#app'); const keep = document.activeElement && document.activeElement.dataset.keep;
  (V[U.view] || V.projeler)(app);
  document.title = { projeler: 'Rowl: projeler', onizleme: 'Rowl: önizleme' }[U.view] || 'Rowl: ' + S.project.name;
  if (keep) { const e = $(`[data-keep="${keep}"]`); if (e) { e.focus(); const r = document.createRange(); r.selectNodeContents(e); r.collapse(false); const s = getSelection(); s.removeAllRanges(); s.addRange(r); } }
}

/* eylem dağıtımı */
document.addEventListener('click', e => { const t = e.target.closest('[data-a]'); if (!t) return; const f = A[t.dataset.a]; if (f) { f(t, e); } });

/* kısayollar */
document.addEventListener('keydown', e => {
  const typing = e.target.closest('input,textarea,[contenteditable=true]');
  const mod = e.ctrlKey || e.metaKey;
  if (mod && e.key.toLowerCase() === 'k') { e.preventDefault(); openPalette(); return; }
  if (mod && e.key.toLowerCase() === 'z' && !typing) { e.preventDefault(); e.shiftKey ? A.redo() : A.undo(); return; }
  if (mod && e.key.toLowerCase() === 'y' && !typing) { e.preventDefault(); A.redo(); return; }
  if (typing || $('.scrim') || $('#menu')) return;
  if (['yaz', 'akis', 'sahne'].includes(U.view)) { if (e.key === '1') go('yaz'); if (e.key === '2') go('akis'); if (e.key === '3') go('sahne'); if (e.key === 'F5' || (e.key === 'p' && !mod)) { e.preventDefault(); A.play(); } }
  if (e.key === 'Escape' && ['onizleme', 'varliklar', 'karakter', 'ayarlar'].includes(U.view)) go(U.back && U.back !== U.view ? U.back : 'yaz');
  if (e.key === 'Escape' && U.view === 'animasyon') go(U.animBack || 'karakter');
});

/* tema */
A.theme = () => { const r = document.documentElement; const cur = r.dataset.theme === 'light' ? 'dark' : 'light'; r.dataset.theme = cur; try { localStorage.setItem('rowl-theme', cur); } catch (e) { } toast(cur === 'light' ? 'Açık tema' : 'Koyu tema'); };
try { const t = new URLSearchParams(location.search).get('tema') === 'acik' ? 'light' : localStorage.getItem('rowl-theme'); if (t) document.documentElement.dataset.theme = t; } catch (e) { }
