/* Önizleme: oyunu editörün içinde oynatmak. */
const RM = matchMedia('(prefers-reduced-motion: reduce)');
const OY = {
  st: null, hist: [], typing: null, shown: 0, auto: false, speed: 1, phone: innerWidth < 760, chg: new Set(), autoT: null,
  reset(sid) {
    this.stop();
    this.st = { sid: sid || S.start, bi: -1, vars: Object.fromEntries(S.vars.map(v => [v.id, v.v])), path: [sid || S.start], last: null, choice: null, ended: false };
    this.hist = []; this.chg = new Set(); this.next(true);
  },
  stop() { clearInterval(this.typing); this.typing = null; clearTimeout(this.autoT); },
  blocks() { return S.scenes[this.st.sid]?.blocks || []; },
  cur() { return this.blocks()[this.st.bi]; },
  next(first) {
    if (!this.st || this.st.ended) return;
    if (this.typing) { this.finishType(); return; }
    if (this.st.choice) return;
    if (!first) this.hist.push(JSON.stringify(this.st));
    this.chg = first ? this.chg : new Set();
    this.step();
  },
  step() {
    const st = this.st; st.bi++;
    const b = this.cur();
    if (!b) { st.ended = true; this.draw(); return; }
    if (b.t === 'narr' || b.t === 'line') { st.last = b.id; st.choice = null; this.draw(true); return; }
    if (b.t === 'choice') { st.choice = b.id; this.draw(); return; }
    if (b.t === 'jump') { if (b.to && S.scenes[b.to]) { this.enter(b.to); } else { st.ended = true; this.draw(); } return; }
    this.step();
  },
  enter(sid) { const st = this.st; st.sid = sid; st.bi = -1; st.choice = null; st.path.push(sid); this.step(); },
  pick(i) {
    const st = this.st; const [b] = blockById(st.choice); const o = b?.options[i]; if (!o) return;
    this.hist.push(JSON.stringify(st)); this.chg = new Set();
    if (o.set) for (const [k, v] of Object.entries(o.set)) { st.vars[k] = typeof v === 'boolean' ? v : (st.vars[k] || 0) + v; this.chg.add(k); }
    st.choice = null;
    if (o.to && S.scenes[o.to]) this.enter(o.to); else { st.ended = true; st.unlinked = o.text; this.draw(); }
  },
  back() { if (!this.hist.length) return; this.stop(); this.st = JSON.parse(this.hist.pop()); this.chg = new Set(); this.draw(); },
  skip() { this.stop(); let n = 0; while (!this.st.choice && !this.st.ended && n++ < 200) { this.hist.push(JSON.stringify(this.st)); this.step(); } this.finishType(); },
  finishType() { clearInterval(this.typing); this.typing = null; $('#game .anim')?.removeAttribute('data-talk'); const p = $('#say p'); const b = this.st.last && blockById(this.st.last)[0]; if (p && b) p.textContent = b.text; const h = $('#hint'); if (h) h.style.visibility = ''; this.queueAuto(); },
  queueAuto() { clearTimeout(this.autoT); if (this.auto && !this.st.choice && !this.st.ended && U.view === 'onizleme') this.autoT = setTimeout(() => this.next(), 1800 / this.speed); },
  type(text) {
    const p = $('#say p'); if (!p) return;
    if (RM.matches || this.speed >= 4) { p.textContent = text; $('#game .anim')?.removeAttribute('data-talk'); this.queueAuto(); return; }
    let i = 0; p.textContent = ''; const h = $('#hint'); if (h) h.style.visibility = 'hidden';
    this.typing = setInterval(() => { i += 2; p.textContent = text.slice(0, i); if (i >= text.length) this.finishType(); }, 30 / this.speed);
  },
  draw(animate) {
    this.stop();
    const g = $('#game'); if (!g) return;
    const st = this.st; const s = S.scenes[st.sid]; const lb = st.last && blockById(st.last)[0];
    const showChr = lb && lb.t === 'line' && blockById(lb.id)[1] === st.sid ? lb : [...this.blocks().slice(0, st.bi + 1)].reverse().find(b => b.t === 'line');
    const ch = showChr && S.characters[showChr.who];
    const chb = st.choice && blockById(st.choice)[0];
    const speaking = lb && blockById(lb.id)[1] === st.sid ? lb : null;
    const bgArt = this.phone ? sceneArt(s).replace('viewBox="0 0 1600 900"', 'viewBox="170 0 440 900"') : sceneArt(s);
    g.innerHTML = `${bgArt}
      ${showChr ? `<div style="position:absolute;bottom:0;left:${this.phone ? 50 : POSX[showChr.pos]}%;width:${this.phone ? 78 : (showChr.size || 30)}%;transform:translateX(-50%);transition:left .3s cubic-bezier(.16,1,.3,1);${showChr !== speaking ? 'filter:brightness(.5)' : showChr.dim ? 'filter:brightness(.45) saturate(.6)' : ''}">${animHtml(showChr.who, showChr.face, { talk: showChr === speaking && animate, elle: showChr === speaking ? showChr.anim : '' })}</div>` : ''}
      <div class="scrim"></div>
      ${speaking && !chb ? `<div class="say ${speaking.t === 'narr' ? 'narr' : ''}" id="say">${speaking.t === 'line' ? `<b>${esc(ch?.name || '')}</b>` : ''}<p>${esc(speaking.text)}</p></div>${this.phone ? '' : '<div class="hint" id="hint">Tıkla ya da boşluk</div>'}` : ''}
      ${chb ? `<div class="opts" role="group" aria-label="Seçimler">${chb.options.map((o, i) => `<button class="opt" data-a="oyPick" data-i="${i}"><span class="hide-sm" style="opacity:.5;margin-right:12px;font-family:Inter;font-size:12px">${i + 1}</span>${esc(o.text || 'Seçenek')}</button>`).join('')}</div>` : ''}
      <div class="hud"><button data-a="oyBack" aria-label="Bir adım geri" data-tip="Bir adım geri|←" ${this.hist.length ? '' : 'disabled style="opacity:.35"'}>${ic('rewind', 15)}</button><button data-a="oyLog" aria-label="Geçmiş" data-tip="Ne konuşuldu">${ic('book', 15)}</button></div>
      ${st.ended ? `<div class="end"><div>${st.unlinked ? 'Bu seçim bir yere bağlanmamış' : 'Hikâye burada bitiyor'}</div><div style="font-family:Inter;font-size:13px;color:#A8A290;max-width:420px;text-align:center;line-height:19px">${st.unlinked ? `“${esc(st.unlinked)}” seçeneğinin hedefi yok. Yaz kipinde seçeneğin yanındaki düğmeden bir sahne seç.` : 'Bu sahneden giden yol yok. Oyuncu burada son ekranı görür.'}</div><div style="display:flex;gap:8px;margin-top:6px"><button class="b sec" data-a="oyRestart">${ic('rewind', 13)}Baştan oyna</button><button class="b pri" data-a="oyEdit">${ic('edit', 13)}Burayı düzenle</button></div></div>` : ''}`;
    if (animate && speaking) this.type(speaking.text); else this.queueAuto();
    this.side();
    const pb = $('#oyAuto'); if (pb) pb.innerHTML = ic(this.auto ? 'pause' : 'play', 14);
  },
  side() {
    const r = $('#oyside'); if (!r) return; const st = this.st; const s = S.scenes[st.sid];
    const n = this.blocks().filter(b => b.t === 'line' || b.t === 'narr'); const cb = this.cur(); const idx = n.indexOf(cb) + 1;
    r.innerHTML = `<div class="insp">
      <div><span class="lab">Şu an</span><div style="font-weight:600;font-size:15px">${esc(s.title)}</div><div class="cap num" style="margin-top:2px">${st.ended ? 'Son' : st.choice ? 'Oyuncu seçiyor' : `Satır ${idx} / ${n.length}`}</div>
        <button class="b sec" style="margin-top:10px" data-a="oyEdit" ${st.ended && !st.last ? 'disabled' : ''}>${ic('edit', 13)}Bu satırı düzenle</button></div>
      <div><span class="lab">Değişkenler</span>${S.vars.map(v => { const val = st.vars[v.id]; const c = this.chg.has(v.id); return `<div class="var ${c ? 'chg' : ''}">${ic('var', 13, 'var(--t3)')}<span style="flex:1">${esc(v.name)}</span>${c ? '<span class="cap" style="color:var(--acc-t)">az önce değişti</span>' : ''}<span class="num" style="min-width:34px;text-align:right;font-weight:500">${typeof val === 'boolean' ? (val ? 'Evet' : 'Hayır') : val}</span></div>`; }).join('')}</div>
      <div><span class="lab">Geçilen yol</span><div style="display:flex;flex-direction:column;gap:10px">${st.path.map((id, i) => `<div class="step ${i === st.path.length - 1 ? 'on' : ''}"><span class="n num">${i + 1}</span><span style="line-height:20px">${esc(S.scenes[id]?.title)}</span></div>`).join('')}</div></div>
    </div>`;
  },
};
V.onizleme = app => {
  if (!OY.st) OY.reset(U.scene);
  app.innerHTML = `<header class="top"><div class="l"><button class="b ghost" data-a="oyExit" style="gap:6px">${ic('back', 14)}<span>Düzenlemeye dön</span></button><span class="cap hide-sm" style="margin-left:6px">Esc</span></div>
    <div class="c seg" role="tablist" aria-label="Ekran"><button class="${OY.phone ? '' : 'on'}" data-a="oyPhone" data-v="0">${ic('desktop', 13)}Geniş</button><button class="${OY.phone ? 'on' : ''}" data-a="oyPhone" data-v="1">${ic('phone', 13)}Telefon</button></div>
    <div class="r"><span class="cap hide-sm">Önizleme kaydedilmez</span><button class="b sec" data-a="oyRestart">${ic('rewind', 13)}<span class="hide-sm">Baştan oyna</span></button></div></header>
    <div class="work"><div class="play"><div class="game ${OY.phone ? 'phone' : ''}" id="game" data-a="oyNext" tabindex="0" aria-label="Oyun ekranı"></div>
      <div class="transport"><button class="playbtn" id="oyAuto" data-a="oyAuto" data-tip="Kendiliğinden ilerle" aria-label="Kendiliğinden ilerle">${ic(OY.auto ? 'pause' : 'play', 14)}</button>
        <div class="seg">${[[1, '1×'], [2, '2×'], [4, 'Anında']].map(([v, n]) => `<button class="${OY.speed === v ? 'on' : ''}" data-a="oySpeed" data-v="${v}">${n}</button>`).join('')}</div>
        <button class="b sec" data-a="oySkip" data-tip="Sonraki seçime kadar geç">${ic('speed', 13)}Seçime atla</button><span style="flex:1"></span>
        <span class="cap hide-sm">Boşluk: ilerle. 1, 2: seç. Sol ok: geri</span></div></div>
      <div class="right"><section class="isl" id="oyside" style="flex:1;min-height:0;display:flex;flex-direction:column"></section></div></div>`;
  OY.draw(true);
};
A.oyNext = (el, e) => { if (e.target.closest('button')) return; OY.next(); };
A.oyPick = (el, e) => { e.stopPropagation(); OY.pick(+el.dataset.i); };
A.oyBack = (el, e) => { e.stopPropagation(); OY.back(); };
A.oyRestart = (el, e) => { e?.stopPropagation(); OY.reset(S.start); };
A.oySkip = () => OY.skip();
A.oyAuto = () => { OY.auto = !OY.auto; $('#oyAuto').innerHTML = ic(OY.auto ? 'pause' : 'play', 14); OY.auto ? (!OY.typing && OY.queueAuto()) : clearTimeout(OY.autoT); };
A.oySpeed = el => { OY.speed = +el.dataset.v; $$('[data-a=oySpeed]').forEach(b => b.classList.toggle('on', b === el)); if (OY.typing) OY.finishType(); };
A.oyPhone = el => { OY.phone = el.dataset.v === '1'; OY.stop(); render(); };
A.oyExit = () => { OY.stop(); go(U.back && U.back !== 'onizleme' ? U.back : 'yaz'); };
A.oyEdit = (el, e) => { e?.stopPropagation(); const st = OY.st; OY.stop(); U.scene = st.sid; const id = st.choice || st.last; if (id && blockById(id)[1] === st.sid) U.sel = { k: 'block', id }; else U.sel = { k: 'scene', id: st.sid }; go('yaz'); };
A.oyLog = (el, e) => {
  e.stopPropagation(); const seen = [];
  OY.hist.concat(JSON.stringify(OY.st)).forEach(j => { const s = JSON.parse(j); if (s.last && !seen.includes(s.last)) seen.push(s.last); });
  const body = seen.slice(-6).map(id => { const [b] = blockById(id); return b ? (b.t === 'line' ? S.characters[b.who]?.name + ': ' : '') + b.text : ''; }).join('\n\n');
  confirmDlg({ title: 'Ne konuşuldu', body: body || 'Henüz bir şey yok.', ok: 'Kapat' });
};
document.addEventListener('keydown', e => {
  if (U.view !== 'onizleme' || $('.scrim') || $('#menu') || e.target.closest('input,textarea,select')) return;
  if (e.key === ' ' || e.key === 'Enter') { if (e.target.closest('button') && e.key === 'Enter') return; e.preventDefault(); OY.next(); }
  else if (/^[1-9]$/.test(e.key) && OY.st?.choice) OY.pick(+e.key - 1);
  else if (e.key === 'ArrowLeft' || e.key === 'Backspace') { e.preventDefault(); OY.back(); }
  else if (e.key === 'ArrowRight') OY.next();
});
