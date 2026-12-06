/* Yaz kipi: sahneyi metin olarak yazmak. */
function blockHtml(b) {
  const on = U.sel.k === 'block' && U.sel.id === b.id ? 'on' : '';
  if (b.t === 'narr') return `<div class="blk narr ${on}" data-a="selBlock" data-b="${b.id}"><div class="tx" contenteditable="true" spellcheck="false" data-keep="t${b.id}" data-ph="Anlatım yaz" oninput="editText('${b.id}',this)">${esc(b.text)}</div></div>`;
  if (b.t === 'line') { const c = S.characters[b.who]; return `<div class="blk ${on}" data-a="selBlock" data-b="${b.id}"><div class="who">${esc(c?.name || 'Anlatıcı')}<span class="f">${esc(exprName(b.who, b.face))}${b.anim ? ', ' + esc(S.characters[b.who]?.anims.find(a => a.id === b.anim)?.name || '') : ''}</span></div><div class="tx" contenteditable="true" spellcheck="false" data-keep="t${b.id}" data-ph="Ne söylüyor?" oninput="editText('${b.id}',this)">${esc(b.text)}</div></div>`; }
  if (b.t === 'choice') return `<div class="blk ${on}" data-a="selBlock" data-b="${b.id}"><div class="chlab">${ic('choice', 13)}Oyuncu seçer</div><div class="chs">${b.options.map((o, i) => `<div class="ch"><div class="tx" contenteditable="true" spellcheck="false" data-keep="o${b.id}_${i}" data-ph="Seçenek" oninput="editOpt('${b.id}',${i},this)">${esc(o.text)}</div><button class="to ${S.scenes[o.to] ? '' : 'none'}" data-a="pickTarget" data-b="${b.id}" data-i="${i}" data-tip="Nereye gider">${S.scenes[o.to] ? esc(S.scenes[o.to].title) : 'Bağlanmadı'}</button></div>`).join('')}<div class="ch"><button class="b ghost" style="color:var(--t2);padding-left:0" data-a="addOpt" data-b="${b.id}">${ic('plus', 13)}Seçenek ekle</button></div></div></div>`;
  if (b.t === 'jump') return `<div class="blk ${on}" data-a="selBlock" data-b="${b.id}"><div class="chlab">${ic('jump', 13)}Sahneye git<button class="to" style="margin-left:6px" data-a="pickJump" data-b="${b.id}">${esc(S.scenes[b.to]?.title || 'Seç')}</button></div></div>`;
  return '';
}
function editText(id, el) { const [b] = blockById(id); if (!b) return; if (!el._h) { H.past.push(snap()); H.fut = []; el._h = 1; } b.text = el.textContent; U.dirty = true; $('#saved') && ($('#saved').textContent = 'Kaydediliyor'); savedSoon(); const pv = $('.pvbox'); if (pv && curLine()?.id === id) pv.innerHTML = `<b>${esc(S.characters[b.who]?.name || '')}</b><br>${esc(b.text)}`; }
function editOpt(id, i, el) { const [b] = blockById(id); if (!el._h) { H.past.push(snap()); H.fut = []; el._h = 1; } b.options[i].text = el.textContent; savedSoon(); }
A.selBlock = (el, e) => { const id = el.dataset.b; if (U.sel.id === id) return; U.sel = { k: 'block', id }; const keep = e.target.closest('[data-keep]'); $$('.blk.on').forEach(x => x.classList.remove('on')); el.classList.add('on'); $('.right').outerHTML; refreshRight(); if (keep) keep.focus(); };
function refreshRight() { const r = $('.right'); if (!r) return; const tmp = document.createElement('div'); tmp.innerHTML = `<div class="right">${previewCard()}<section class="isl" style="flex:1;min-height:0;display:flex;flex-direction:column">${inspector()}</section></div>`; r.replaceWith(tmp.firstChild); }
A.pickTarget = (el, e) => { e.stopPropagation(); const [b] = blockById(el.dataset.b); const i = +el.dataset.i; menu(el, [{ head: 'Nereye gider' }, ...Object.entries(S.scenes).map(([id, s]) => ({ label: s.title, icon: 'image', run: () => mut('Hedef', () => { b.options[i].to = id; }) })), '-', { label: 'Yeni sahne oluştur', icon: 'plus', run: () => { const id = nid('s'); mut('Yeni sahne', () => { S.scenes[id] = { title: b.options[i].text.slice(0, 28) || 'Yeni sahne', bg: 'cliff', x: 600, y: 520, blocks: [{ id: nid('b'), t: 'narr', text: '' }] }; S.chapters[0].scenes.push(id); b.options[i].to = id; }); } }]); };
A.pickJump = (el, e) => { e.stopPropagation(); const [b] = blockById(el.dataset.b); menu(el, Object.entries(S.scenes).map(([id, s]) => ({ label: s.title, icon: 'image', run: () => mut('Hedef', () => { b.to = id; }) }))); };
A.addOpt = (el, e) => { e.stopPropagation(); const [b] = blockById(el.dataset.b); mut('Seçenek', () => b.options.push({ text: '', to: null })); };
A.goScene = el => { U.scene = el.dataset.s; const l = lastLine(U.scene); U.sel = l ? { k: 'block', id: l.id } : { k: 'scene', id: U.scene }; render(); };

const SLASH = [['line', 'Konuşma', 'talk', 'Enter'], ['narr', 'Anlatım', 'book'], ['choice', 'Seçim', 'choice'], ['jump', 'Sahneye git', 'jump'], '-', ['bg', 'Arka plan', 'image'], ['music', 'Müzik', 'music']];
function addBlock(t, text = '') {
  const s = scene(); const prev = [...s.blocks].reverse().find(b => b.t === 'line');
  let b;
  if (t === 'line') b = { id: nid('b'), t, who: prev?.who || 'nuri', face: prev?.face || S.characters[prev?.who || 'nuri']?.exprs[0]?.id || '', pos: prev?.pos || 'orta', text };
  else if (t === 'narr') b = { id: nid('b'), t, text };
  else if (t === 'choice') b = { id: nid('b'), t, options: [{ text: '', to: null }, { text: '', to: null }] };
  else if (t === 'jump') b = { id: nid('b'), t, to: null };
  else { toast(t === 'bg' ? 'Arka planı sağdaki sahne ayarlarından seç' : 'Müziği sağdaki sahne ayarlarından seç'); U.sel = { k: 'scene', id: U.scene }; render(); return; }
  const last = s.blocks[s.blocks.length - 1]; const at = last && last.t === 'choice' ? s.blocks.length - 1 : s.blocks.length;
  mut('Blok', () => { s.blocks.splice(at, 0, b); U.sel = { k: 'block', id: b.id }; });
  const e = $(`[data-keep="t${b.id}"]`) || $(`[data-keep="o${b.id}_0"]`); if (e) e.focus();
}
function nlKey(e, inp) {
  if (e.key === '/' && !inp.value) { e.preventDefault(); menu(inp, SLASH.map(x => x === '-' ? '-' : { label: x[1], icon: x[2], k: x[3], run: () => addBlock(x[0]) }), { hot: 0, onEsc: () => inp.focus() }); }
  else if (e.key === 'Enter' && inp.value.trim()) { e.preventDefault(); const v = inp.value; inp.value = ''; addBlock('line', v); setTimeout(() => $('#nl')?.focus()); }
}
function titleEdit(el) { if (!el._h) { H.past.push(snap()); el._h = 1; } scene().title = el.textContent; savedSoon(); }

function inspector() {
  if (U.sel.k === 'block') {
    const [b] = blockById(U.sel.id);
    if (b && b.t === 'line') {
      const chars = Object.entries(S.characters);
      return `<div class="insp"><h3>Bu satır</h3>
        <label><span class="lab">Konuşan</span><select class="field" onchange="setLine('who',this.value)">${chars.map(([id, c]) => `<option value="${id}" ${b.who === id ? 'selected' : ''}>${esc(c.name)}</option>`).join('')}</select></label>
        <div><span class="lab">Yüz ifadesi</span><button class="field" data-a="exprPick" style="display:flex;align-items:center;gap:10px;height:52px;padding:0 10px 0 4px;text-align:left"><span style="width:40px;height:46px;overflow:hidden;border-radius:6px;background:var(--can);flex:none">${exprArt(b.who, b.face)}</span><span style="flex:1"><span style="display:block">${esc(exprName(b.who, b.face))}</span><span class="cap">${S.characters[b.who]?.exprs.length || 0} ifade arasından</span></span>${ic('down', 12, 'var(--t3)')}</button></div>
        <label><span class="lab">Bu satırda oynasın</span><select class="field" onchange="setLine('anim',this.value)"><option value="">Yalnız kendiliğinden olanlar</option>${(S.characters[b.who]?.anims || []).filter(a => a.when === 'elle').map(a => `<option value="${a.id}" ${b.anim === a.id ? 'selected' : ''}>${esc(a.name)}</option>`).join('')}</select><span class="cap" style="display:block;margin-top:6px">Göz kırpma, konuşma gibi animasyonlar kendiliğinden oynar. <a href="#karakter" data-a="openCharOf">Animasyonları düzenle</a></span></label>
        <div><span class="lab">Ekrandaki yeri</span><div class="seg" style="display:grid;grid-template-columns:repeat(3,1fr)">${Object.entries(POS).map(([k, v]) => `<button class="${b.pos === k ? 'on' : ''}" data-a="setPos" data-p="${k}">${v}</button>`).join('')}</div></div>
        <details><summary style="cursor:pointer;color:var(--t2);display:flex;align-items:center;gap:6px">${ic('chev', 12)}Ses ve bekleme</summary><div style="padding-top:10px;display:flex;flex-direction:column;gap:10px"><label><span class="lab">Seslendirme</span><select class="field"><option>Yok</option></select></label><label><span class="lab">Satırdan sonra bekle</span><select class="field"><option>Tıklayınca</option><option>1 sn</option><option>2 sn</option></select></label></div></details>
        <div style="margin-top:auto;display:flex;gap:8px"><button class="b sec" data-a="delBlock" style="color:var(--err)">Satırı sil</button></div></div>`;
    }
    if (b) return `<div class="insp"><h3>${KIND[b.t][1]}</h3><p class="cap" style="margin:0;color:var(--t2)">${b.t === 'choice' ? 'Seçeneklerin yanındaki düğmeden nereye gideceğini seç.' : b.t === 'narr' ? 'Anlatım konuşma kutusunda isimsiz görünür.' : 'Oyun bu noktada başka sahneye geçer.'}</p><div style="margin-top:auto"><button class="b sec" data-a="delBlock" style="color:var(--err)">Bloğu sil</button></div></div>`;
  }
  const s = scene();
  return `<div class="insp"><div><h3>${esc(s.title)}</h3><div class="cap" style="margin-top:2px">${esc(S.chapters.find(c => c.scenes.includes(U.scene))?.name || '')} bölümünde, ${s.blocks.length} blok</div></div>
    <div><span class="lab">Arka plan</span><div style="display:grid;grid-template-columns:repeat(3,1fr);gap:6px">${['cliff', 'town', 'hills'].map(k => `<button data-a="setBg" data-k="${k}" style="position:relative;aspect-ratio:16/10;border-radius:6px;overflow:hidden;${s.bg === k ? 'outline:1.5px solid var(--acc);outline-offset:1px' : 'outline:1px solid var(--line);outline-offset:-1px'}">${ART.scene(k)}</button>`).join('')}</div></div>
    <label><span class="lab">Müzik</span><select class="field"><option>${esc(s.music || 'Önceki sahneden devam')}</option><option>Sessizlik</option></select></label>
    <label><span class="lab">Geçiş</span><select class="field"><option>Yumuşak, 1 sn</option><option>Anında</option><option>Karararak</option></select></label>
    <div style="margin-top:auto;display:flex;gap:8px">${U.scene !== S.start ? `<button class="b sec" data-a="setStart">${ic('flag', 13)}Başlangıç yap</button>` : ''}<button class="b sec" data-a="delScene" style="color:var(--err)">Sahneyi sil</button></div></div>`;
}
function setLine(k, v) { const [b] = blockById(U.sel.id); mut('Satır', () => { b[k] = v; if (k === 'who' && !S.characters[v].exprs.some(e => e.id === b.face)) b.face = S.characters[v].exprs[0]?.id || ''; }); }
A.setFace = el => setLine('face', el.dataset.f);
A.setPos = el => setLine('pos', el.dataset.p);
A.setBg = el => mut('Arka plan', () => { scene().bg = el.dataset.k; delete scene().bgUrl; });
A.setStart = () => mut('Başlangıç', () => { S.start = U.scene; });
A.delBlock = () => { const [b, sid] = blockById(U.sel.id); if (!b) return; const before = snap(); mut('Sil', () => { S.scenes[sid].blocks = S.scenes[sid].blocks.filter(x => x !== b); U.sel = { k: 'scene', id: sid }; }); toast('Blok silindi', () => { restore(before); render(); }); };
A.delScene = async () => {
  const id = U.scene, s = scene(); const inc = edges().filter(e => e.to === id && e.from !== id).length;
  if (id === S.start) { toast('Başlangıç sahnesi silinemez. Önce başka bir sahneyi başlangıç yap.'); return; }
  const ok = await confirmDlg({ title: `${s.title} silinsin mi?`, body: inc ? `Bu sahneye giden ${inc} yol boşta kalacak. İstersen Ctrl Z ile geri alabilirsin.` : 'Bu sahneye giden yol yok. İstersen Ctrl Z ile geri alabilirsin.', ok: 'Sahneyi sil', danger: true });
  if (!ok) return; const before = snap();
  mut('Sahne sil', () => { delete S.scenes[id]; S.chapters.forEach(c => c.scenes = c.scenes.filter(x => x !== id)); Object.values(S.scenes).forEach(sc => sc.blocks.forEach(b => { if (b.t === 'choice') b.options.forEach(o => { if (o.to === id) o.to = null; }); if (b.t === 'jump' && b.to === id) b.to = null; })); U.scene = S.start; U.sel = { k: 'scene', id: S.start }; });
  toast(`${s.title} silindi`, () => { restore(before); U.scene = id; render(); });
};

V.yaz = app => {
  const s = scene();
  const mid = `<div class="doc"><div class="docin">
    <h1 contenteditable="true" spellcheck="false" data-keep="title" oninput="titleEdit(this)">${esc(s.title)}</h1>
    <div class="chips"><button class="chip" data-a="selScene">${ic('image', 13)}${{ cliff: 'Fener, gece', town: 'Kasaba, akşam', hills: 'Vadi, sis' }[s.bg]}</button><button class="chip" data-a="selScene">${ic('music', 13)}${esc(s.music || 'Önceki müzik')}</button><button class="chip add" data-a="selScene">${ic('plus', 12)}Atmosfer</button></div>
    ${s.blocks.map(blockHtml).join('')}
    <div class="newline">${ic('plus', 14, 'var(--t4)')}<input id="nl" placeholder="Yazmaya başla ya da / ile ekle" onkeydown="nlKey(event,this)" aria-label="Yeni satır"></div>
  </div></div><button class="fab" data-a="fabYaz" aria-label="Ekle">${ic('plus', 24, 'currentColor', 2)}</button>`;
  app.innerHTML = shell('yaz', mid, inspector());
};
A.selScene = () => { U.sel = { k: 'scene', id: U.scene }; render(); };
A.fabYaz = el => menu(el, SLASH.map(x => x === '-' ? '-' : { label: x[1], icon: x[2], run: () => addBlock(x[0]) }));

function exprGrid(cid, cur, q = '') {
  const c = S.characters[cid]; q = q.toLocaleLowerCase('tr');
  const list = c.exprs.filter(e => !q || e.name.toLocaleLowerCase('tr').includes(q) || (e.group || '').toLocaleLowerCase('tr').includes(q));
  const groups = [...new Set(list.map(e => e.group || 'Diğer'))];
  if (!list.length) return `<div class="cap" style="padding:18px 8px;text-align:center">${c.exprs.length ? 'Eşleşen ifade yok' : 'Bu karakterin henüz ifadesi yok'}</div>`;
  return groups.map(g => `<div class="mhead" style="padding-left:2px">${esc(g)}</div><div style="display:grid;grid-template-columns:repeat(4,64px);gap:6px">${list.filter(e => (e.group || 'Diğer') === g).map(e => `<button class="ecard ${e.id === cur ? 'on' : ''}" style="width:64px;gap:3px" data-x="${e.id}"><div class="im" style="aspect-ratio:200/250;background:var(--can)">${exprArt(cid, e.id)}</div><span class="cap" style="color:${e.id === cur ? 'var(--t1)' : 'var(--t2)'};white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${esc(e.name)}</span></button>`).join('')}</div>`).join('');
}
function exprPop(anchor, cid, cur, pick) {
  popover(anchor, `<div class="search" style="margin:0 0 6px">${ic('search', 13)}<input placeholder="İfade ara" aria-label="İfade ara"></div><div class="eg" style="max-height:320px;overflow:auto;padding:2px"></div><div class="msep"></div><button class="mi" data-new>${ic('plus', 14)}<span>Yeni ifade ekle</span></button>`, m => {
    const g = $('.eg', m), inp = $('input', m); const draw = () => g.innerHTML = exprGrid(cid, cur, inp.value);
    draw(); inp.oninput = draw; inp.focus();
    m.onclick = e => { const b = e.target.closest('[data-x]'); if (b) { closeMenu(); pick(b.dataset.x); } if (e.target.closest('[data-new]')) { closeMenu(); U.char = cid; U.back = U.view; go('karakter'); } };
  }, { w: 312 });
}
A.exprPick = el => { const [b] = blockById(U.sel.id); exprPop(el, b.who, b.face, id => setLine('face', id)); };
A.openCharOf = (el, e) => { e.preventDefault(); const [b] = blockById(U.sel.id); U.char = b?.who || 'nuri'; U.back = U.view; go('karakter'); };
