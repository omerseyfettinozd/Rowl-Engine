/* Sahne kipi: sahnedeki nesneler (hiyerarşi), bileşenler ve sahnede doğrudan düzenleme. */
const COMP = { resim: ['image', 'Resim'], karakter: ['person', 'Karakter'], metin: ['book', 'Metin'], ses: ['sound', 'Ses'], animasyon: ['speed', 'Animasyon'], tikla: ['choice', 'Tıklanınca'], kutu: ['talk', 'Konuşma kutusu'] };
U.leftS = 'nesneler'; U.obj = null; U.objOpen = {};
function stageLine() { const l = curLine(); return l && blockById(l.id)[1] === U.scene ? l : lastLine(U.scene); }
const objIcon = o => o.comps.length ? COMP[o.comps[0].t][0] : 'grid';
const isEmptyObj = o => !o.comps.some(c => ['resim', 'karakter', 'metin', 'kutu'].includes(c.t));
function depth(o) { let d = 0, p = o; while (p.parent) { d++; p = objById(p.parent); if (!p) break; } return d; }
function treeOrder() { const out = []; const walk = pid => ensureObjs(U.scene).filter(o => (o.parent || null) === pid).forEach(o => { out.push(o); if (U.objOpen[o.id] !== false) walk(o.id); }); walk(null); return out; }
const EYE_OFF = `<svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><path d="M2 8s2.2-4 6-4 6 4 6 4-2.2 4-6 4-6-4-6-4z"/><path d="M3 13L13 3"/></svg>`;

/* hiyerarşi */
function objTree() {
  const rows = treeOrder().map(o => {
    const kids = kidsOf(o.id).length, d = depth(o), hid = hiddenUp(o);
    return `<div class="orow ${U.obj === o.id ? 'on' : ''}" draggable="true" data-o="${o.id}" style="padding-left:${6 + d * 16}px">
      <button class="car" data-a="objFold" data-o="${o.id}" ${kids ? '' : 'style="visibility:hidden"'} aria-label="Aç kapa">${ic(U.objOpen[o.id] === false ? 'chev' : 'down', 11, 'var(--t3)')}</button>
      <span class="oic" style="${hid ? 'opacity:.4' : ''}">${ic(kids && isEmptyObj(o) ? 'folder' : objIcon(o), 13, 'var(--t3)')}</span>
      <span class="onm" data-o="${o.id}" style="${hid ? 'color:var(--t4)' : ''}">${esc(o.name)}</span>
      ${o.lock ? `<span class="olk" data-tip="Kilitli: sahnede kaymaz">${ic('lock', 12, 'var(--t3)')}</span>` : ''}
      <button class="oeye ${o.hidden ? 'off' : ''}" data-a="objEye" data-o="${o.id}" aria-label="${o.hidden ? 'Göster' : 'Gizle'}">${o.hidden ? EYE_OFF : ic('eye', 13)}</button>
      <button class="omore" data-a="objMenu" data-o="${o.id}" aria-label="Diğer">${ic('more', 13)}</button></div>`;
  }).join('');
  return `<div class="otree" id="otree">${rows || '<div class="cap" style="padding:16px">Sahnede nesne yok. Aşağıdan ekle.</div>'}</div>`;
}

function addObj(preset, extra = {}) {
  const objs = ensureObjs(U.scene); const sel = U.obj && objById(U.obj);
  const parent = sel && isEmptyObj(sel) && !sel.comps.length ? sel.id : sel?.parent;
  const base = { id: nid('o'), x: 50, y: 50, w: 30, comps: [] };
  const P = {
    bos: { name: 'Boş nesne', w: 20 },
    resim: { name: 'Resim', w: 36, comps: [{ t: 'resim', asset: null }] },
    metin: { name: 'Metin', y: 20, w: 50, comps: [{ t: 'metin', text: 'Yeni metin', size: 5 }] },
    ses: { name: 'Ses', w: 10, comps: [{ t: 'ses', asset: null, loop: true, vol: 80 }] },
    karakter: { name: S.characters[extra.char]?.name || 'Karakter', y: 100, w: 30, comps: [{ t: 'karakter', char: extra.char }] },
    kutu: { name: 'Konuşma kutusu', y: 84, w: 92, comps: [{ t: 'kutu' }] },
  }[preset];
  const o = { ...base, ...P }; if (parent) o.parent = parent;
  mut('Nesne ekle', () => { const at = sel ? objs.indexOf(sel) + 1 + descOf(sel.id).length : objs.length; objs.splice(at, 0, o); if (parent) U.objOpen[parent] = true; U.obj = o.id; });
  toast(`${o.name} eklendi${parent ? ', ' + objById(parent).name + ' içine' : ''}`);
}
function addMenu(anchor) {
  const chars = Object.entries(S.characters);
  menu(anchor, [{ head: 'Sahneye ekle' }, { label: 'Boş nesne', icon: 'grid', run: () => addObj('bos') }, { label: 'Resim', icon: 'image', run: () => addObj('resim') }, ...chars.map(([id, c]) => ({ label: 'Karakter: ' + c.name, icon: 'person', run: () => addObj('karakter', { char: id }) })), { label: 'Metin', icon: 'book', run: () => addObj('metin') }, { label: 'Ses', icon: 'sound', run: () => addObj('ses') }, ...(ensureObjs(U.scene).some(o => o.comps.some(c => c.t === 'kutu')) ? [] : [{ label: 'Konuşma kutusu', icon: 'talk', run: () => addObj('kutu') }])]);
}
A.objAdd = el => addMenu(el);
A.objFold = (el, e) => { e.stopPropagation(); U.objOpen[el.dataset.o] = U.objOpen[el.dataset.o] === false; render(); };
A.objEye = (el, e) => { e.stopPropagation(); const o = objById(el.dataset.o); mut('Görünürlük', () => { o.hidden = !o.hidden; }); };
function delObj(id) {
  const o = objById(id); const n = descOf(id).length; const before = snap();
  mut('Nesne sil', () => { const gone = new Set([id, ...descOf(id).map(x => x.id)]); scene().objs = ensureObjs(U.scene).filter(x => !gone.has(x.id)); U.obj = null; });
  toast(n ? `${o.name} ve içindeki ${n} nesne silindi` : `${o.name} silindi`, () => { restore(before); U.obj = id; render(); });
}
function dupObj(id) {
  const objs = ensureObjs(U.scene); const o = objById(id); const fam = [o, ...descOf(id)]; const map = {};
  const copies = fam.map(x => { const c = JSON.parse(JSON.stringify(x)); map[x.id] = c.id = nid('o'); return c; });
  copies.forEach(c => { if (map[c.parent]) c.parent = map[c.parent]; }); copies[0].name = o.name + ' kopya'; copies[0].x = Math.min(95, o.x + 3);
  const last = fam.reduce((m, x) => Math.max(m, objs.indexOf(x)), 0);
  mut('Çoğalt', () => { objs.splice(last + 1, 0, ...copies); U.obj = copies[0].id; });
}
function wrapObj(id) {
  const objs = ensureObjs(U.scene); const o = objById(id); const g = { id: nid('o'), name: 'Grup', x: o.x, y: o.y, w: 20, comps: [] }; if (o.parent) g.parent = o.parent;
  mut('Grupla', () => { objs.splice(objs.indexOf(o), 0, g); o.parent = g.id; U.objOpen[g.id] = true; U.obj = g.id; });
}
function renameObj(id) { const n = $(`.orow[data-o="${id}"] .onm`); const o = objById(id); if (n) renameInline(n, o.name, v => mut('Ad', () => { o.name = v; })); }
A.objMenu = (el, e) => {
  e?.stopPropagation(); const o = objById(el.dataset.o); if (U.obj !== o.id) { U.obj = o.id; render(); el = $(`.orow[data-o="${o.id}"] .omore`) || el; }
  menu(el, [{ label: 'Yeniden adlandır', icon: 'edit', k: 'Çift tık', run: () => renameObj(o.id) },
    { label: 'Çoğalt', icon: 'plus', k: 'Ctrl D', run: () => dupObj(o.id) }, { label: 'Boş nesneye koy', icon: 'folder', run: () => wrapObj(o.id) },
    ...(o.parent ? [{ label: 'Dışarı çıkar', icon: 'back', run: () => mut('Dışarı', () => { const p = objById(o.parent)?.parent; if (p) o.parent = p; else delete o.parent; }) }] : []),
    { label: o.lock ? 'Kilidi aç' : 'Kilitle', icon: 'lock', run: () => mut('Kilit', () => { o.lock = !o.lock; }) }, '-',
    { label: 'Sil', icon: 'close', k: 'Delete', danger: true, disabled: o.comps.some(c => c.bg), run: () => delObj(o.id) }]);
};
function bindTree() {
  const t = $('#otree'); if (!t) return; let drag = null;
  t.addEventListener('dblclick', e => { const n = e.target.closest('.onm'); if (n) renameObj(n.dataset.o); });
  t.addEventListener('contextmenu', e => { const r = e.target.closest('.orow'); if (!r) return; e.preventDefault(); A.objMenu(r.querySelector('.omore'), e); });
  t.addEventListener('click', e => { const r = e.target.closest('.orow'); if (r && !e.target.closest('button') && e.detail < 2 && U.obj !== r.dataset.o) { U.obj = r.dataset.o; render(); } });
  t.addEventListener('dragstart', e => { const r = e.target.closest('.orow'); drag = r?.dataset.o; e.dataTransfer.effectAllowed = 'move'; e.dataTransfer.setData('text/plain', drag || ''); });
  t.addEventListener('dragover', e => { const r = e.target.closest('.orow'); if (!r || !drag) return; e.preventDefault(); $$('.orow.dt,.orow.di', t).forEach(x => x.classList.remove('dt', 'di')); const o = objById(r.dataset.o); const b = r.getBoundingClientRect(); const into = isEmptyObj(o) && !o.comps.some(c => c.bg) && e.clientY > b.top + b.height * .28 && e.clientY < b.bottom - b.height * .28; r.classList.add(into ? 'di' : 'dt'); });
  t.addEventListener('dragend', () => { drag = null; $$('.orow.dt,.orow.di', t).forEach(x => x.classList.remove('dt', 'di')); });
  t.addEventListener('drop', e => {
    const r = e.target.closest('.orow'); if (!r || !drag) return; e.preventDefault(); const into = r.classList.contains('di'); const tid = r.dataset.o; if (tid === drag || descOf(drag).some(x => x.id === tid)) { render(); return; }
    const objs = ensureObjs(U.scene); const o = objById(drag), tg = objById(tid); const fam = [o, ...descOf(drag)];
    mut('Taşı', () => { const arr = objs.filter(x => !fam.includes(x)); const at = arr.indexOf(tg) + (into ? 1 + descOf(tid).length : 0); arr.splice(at, 0, ...fam); scene().objs = arr; if (into) { o.parent = tid; U.objOpen[tid] = true; } else if (tg.parent) o.parent = tg.parent; else delete o.parent; U.obj = o.id; });
    toast(into ? `${o.name}, ${tg.name} içine taşındı` : `${o.name} taşındı`); drag = null;
  });
}

/* sahnede çizim */
function objBox(o, l) {
  const chr = o.comps.find(c => c.t === 'karakter'), res = o.comps.find(c => c.t === 'resim'), met = o.comps.find(c => c.t === 'metin'), kut = o.comps.find(c => c.t === 'kutu');
  const tf = `rotate(${o.rot || 0}deg)`; const op = (o.op ?? 100) / 100;
  if (res?.bg) return `<div class="ob bgob" data-o="${o.id}" style="opacity:${op}">${sceneArt(scene())}</div>`;
  if (chr) {
    const speaking = l && l.t === 'line' && l.who === chr.char; const x = speaking && l.pos ? POSX[l.pos] : o.x;
    const ex = speaking ? l.face : (chr.expr || S.characters[chr.char]?.exprs[0]?.id);
    return `<div class="ob" data-o="${o.id}" style="left:${x}%;top:${o.y}%;width:${o.w}%;transform:translate(-50%,-100%) ${tf};opacity:${op};${!speaking && l?.t === 'line' ? 'filter:brightness(.45) saturate(.6)' : ''}">${animHtml(chr.char, ex, { elle: speaking ? l.anim : '' })}</div>`;
  }
  const box = inner => `<div class="ob" data-o="${o.id}" style="left:${o.x}%;top:${o.y}%;width:${o.w}%;transform:translate(-50%,-50%) ${tf};opacity:${op}">${inner}</div>`;
  if (res) { const a = S.assets.find(x => x.id === res.asset); return box(a ? `<div style="position:relative;aspect-ratio:16/9;border-radius:4px;overflow:hidden">${a.url ? `<img src="${a.url}" alt="" style="width:100%;height:100%;object-fit:cover">` : ART.scene(a.art)}</div>` : `<div class="phbox">${ic('image', 18)}<span>Resim seç</span></div>`); }
  if (met) return box(`<div style="font-family:Literata,Georgia,serif;font-size:${met.size}cqh;line-height:1.2;color:#E9E4D0;text-align:center;text-shadow:0 2px 12px rgba(0,0,0,.6)">${esc(met.text)}</div>`);
  if (kut) { const ch = l && l.t === 'line' ? S.characters[l.who] : null; return box(`<div class="dlgin">${ch ? `<b>${esc(ch.name)}</b>` : ''}${esc(l ? l.text : '')}</div>`); }
  return U.obj === o.id ? `<div class="ob gizmo" data-o="${o.id}" style="left:${o.x}%;top:${o.y}%">${ic(o.comps.some(c => c.t === 'ses') ? 'sound' : 'grid', 14)}</div>` : '';
}
const SELBOX = '<div class="selbox" id="selbox"><i></i><i></i><i></i><i></i></div>';
function stageObjs(l) { return ensureObjs(U.scene).filter(o => !hiddenUp(o)).map(o => objBox(o, l)).join(''); }
function obRect(el) { const r = (el.querySelector('.anim .an') || el).getBoundingClientRect(); const top = el.querySelector('.anim') ? r.top + r.height * .16 : r.top; return { left: r.left, right: r.right, top, bottom: r.bottom }; }
function selBoxPlace() {
  const st = $('#stage'), sb = $('#selbox'); if (!st || !sb) return; const el = U.obj && $(`#stage .ob[data-o="${U.obj}"]`);
  if (!el || el.classList.contains('bgob')) { sb.style.display = 'none'; placeTbar(); return; }
  const sr = st.getBoundingClientRect(), r = obRect(el); const lk = objById(U.obj)?.lock;
  Object.assign(sb.style, { display: '', left: r.left - sr.left + 'px', top: r.top - sr.top + 'px', width: r.right - r.left + 'px', height: r.bottom - r.top + 'px' }); sb.classList.toggle('lk', !!lk);
  placeTbar();
}
function tbarHtml(l, o) {
  const chr = o?.comps.find(c => c.t === 'karakter'); if (!chr || !l || l.t !== 'line' || l.who !== chr.char) return '';
  return `<div class="fl tbar" id="tbar" role="toolbar" aria-label="Bu satırda">
    ${Object.entries(POS).map(([k, v]) => `<button class="${l.pos === k ? 'on' : ''}" data-a="stPos" data-p="${k}">${v}</button>`).join('')}<span class="sep"></span>
    <button data-a="stFace" style="display:inline-flex;align-items:center;gap:6px"><span style="width:18px;height:22px;overflow:hidden;border-radius:3px;background:var(--can)">${exprArt(l.who, l.face)}</span>${esc(exprName(l.who, l.face))}${ic('down', 11, 'var(--t3)')}</button></div>`;
}
function placeTbar() {
  const t = $('#tbar'), c = $('#selbox'), w = $('.stagewrap'); if (!t) return; if (!c || !w || c.style.display === 'none') { t.style.visibility = 'hidden'; return; }
  t.style.visibility = ''; const cr = c.getBoundingClientRect(), wr = w.getBoundingClientRect();
  let x = cr.left - wr.left + cr.width / 2 - t.offsetWidth / 2; x = Math.max(8, Math.min(x, wr.width - t.offsetWidth - 8));
  let y = cr.top - wr.top - t.offsetHeight - 12; if (y < 8) y = cr.top - wr.top + 10;
  t.style.left = x + 'px'; t.style.top = y + 'px';
}
function redrawStage() { const st = $('#stage'); if (st) { st.innerHTML = stageObjs(stageLine()) + SELBOX; selBoxPlace(); } }

/* denetçi */
function num(k, v, unit, step = 1) { return `<label class="nf"><span>${k}</span><input type="number" step="${step}" value="${Math.round(v * 10) / 10}" data-k="${k}" onchange="objNum(this)"><i>${unit}</i></label>`; }
function compBody(o, c, i, l) {
  const sel = (opts, val, on) => `<select class="field" onchange="${on}">${opts.map(([v, n]) => `<option value="${v}" ${String(val) === String(v) ? 'selected' : ''}>${esc(n)}</option>`).join('')}</select>`;
  const imgs = S.assets.filter(a => a.kind === 'bg'), snds = S.assets.filter(a => a.kind === 'sound' || a.kind === 'music');
  if (c.t === 'resim') return c.bg ? `<span class="lab">Sahnenin arka planı</span>${sel(imgs.map(a => [a.id, a.name + (a.scope === 'genel' ? ' (genel)' : '')]), (imgs.find(a => scene().bgUrl ? a.url === scene().bgUrl : a.art === scene().bg) || {}).id, `compSet(${i},'bgAsset',this.value)`)}` : `<span class="lab">Resim</span>${sel([['', 'Seçilmedi'], ...imgs.map(a => [a.id, a.name])], c.asset || '', `compSet(${i},'asset',this.value)`)}`;
  if (c.t === 'karakter') { const ch = S.characters[c.char]; const speaking = l?.t === 'line' && l.who === c.char; return `<span class="lab">Karakter</span>${sel(Object.entries(S.characters).map(([id, x]) => [id, x.name]), c.char, `compSet(${i},'char',this.value)`)}
    <div class="cap" style="margin-top:8px;line-height:17px">${speaking ? `Bu satırda ifadesi <b style="color:var(--t1);font-weight:500">${esc(exprName(c.char, l.face))}</b>; Yaz kipinden ya da üstteki çubuktan değişir.` : 'Konuşmadığı satırlarda gölgede durur.'}</div>
    <div style="display:flex;justify-content:space-between;align-items:center;margin-top:10px"><span class="cap">${ch?.exprs.length || 0} ifade, ${ch?.anims.length || 0} animasyon</span><button class="b ghost" data-a="openCharC" data-c="${c.char}" style="padding:0 6px">Düzenle</button></div>`; }
  if (c.t === 'metin') return `<span class="lab">Yazı</span><textarea class="field" rows="2" style="height:auto;padding:8px 10px;resize:vertical" oninput="compText(${i},this)">${esc(c.text)}</textarea><label style="display:block;margin-top:10px"><span class="lab" style="display:flex;justify-content:space-between">Büyüklük<span class="num">${c.size}</span></span><input type="range" min="2" max="14" step=".5" value="${c.size}" style="width:100%;accent-color:var(--acc)" onchange="compSet(${i},'size',+this.value)"></label>`;
  if (c.t === 'ses') return `<span class="lab">Ses dosyası</span>${sel([['', 'Seçilmedi'], ...snds.map(a => [a.id, a.name + (a.scope === 'genel' ? ' (genel)' : '')])], c.asset || '', `compSet(${i},'asset',this.value)`)}<div style="display:flex;justify-content:space-between;align-items:center;margin-top:10px"><span>Döngü</span><button class="sw ${c.loop ? 'on' : ''}" role="switch" aria-checked="${!!c.loop}" aria-label="Döngü" onclick="compSet(${i},'loop',${!c.loop})"></button></div><label style="display:block;margin-top:8px"><span class="lab" style="display:flex;justify-content:space-between">Ses düzeyi<span class="num">${c.vol}%</span></span><input type="range" min="0" max="100" value="${c.vol}" style="width:100%;accent-color:var(--acc)" onchange="compSet(${i},'vol',+this.value)"></label>`;
  if (c.t === 'animasyon') { const an = o.anims || []; return `${an.length ? an.map(a => `<div class="row" style="padding-left:8px;cursor:default">${ic('speed', 13, 'var(--t3)')}<span style="flex:1">${esc(a.name)}</span><span class="cap">${esc(WHEN[a.when])}</span></div>`).join('') : '<div class="cap">Bu nesnenin henüz klibi yok.</div>'}<button class="b sec" style="margin-top:8px" data-a="objAnim">${ic('speed', 13)}${an.length ? 'Klipleri düzenle' : 'Klip oluştur'}</button>`; }
  if (c.t === 'tikla') return `<span class="lab">Oyuncu tıklayınca</span>${sel([['sahne', 'Sahneye git'], ['degisken', 'Değişkeni değiştir'], ['anim', 'Animasyon oynat']], c.act || 'sahne', `compSet(${i},'act',this.value)`)}${(c.act || 'sahne') === 'sahne' ? `<div style="margin-top:8px">${sel([['', 'Sahne seç'], ...Object.entries(S.scenes).map(([id, s]) => [id, s.title])], c.to || '', `compSet(${i},'to',this.value)`)}</div>` : ''}`;
  if (c.t === 'kutu') return `<div class="cap" style="line-height:17px">Çerçeve, renk ve yazı tipi projenin oyuncu temasından gelir; kendi çerçeve resmini kullanabilirsin.</div><button class="b sec" style="margin-top:8px" data-a="soon" data-w="Oyuncu teması düzenleyicisi">Temayı düzenle</button>`;
  return '';
}
function sahneInsp(l) {
  const o = U.obj && objById(U.obj);
  if (!o) return `<div class="insp"><div><h3>${esc(scene().title)}</h3><div class="cap" style="margin-top:2px">${ensureObjs(U.scene).length} nesne</div></div><p class="cap" style="margin:0;line-height:17px">Soldan ya da sahneden bir nesne seç. Boş nesne ekleyip içine başka nesneler koyabilir, her nesneye bileşen ekleyerek ne yapacağını belirleyebilirsin.</p><button class="b sec" data-a="objAdd">${ic('plus', 13)}Nesne ekle</button></div>`;
  return `<div class="insp" style="gap:14px"><div style="display:flex;gap:8px;align-items:center"><input class="field" style="flex:1;font-weight:600" value="${esc(o.name)}" aria-label="Nesne adı" onchange="objName(this)"><button class="ib" data-a="objMenu" data-o="${o.id}" aria-label="Diğer">${ic('more', 15)}</button></div>
    ${o.parent ? `<div class="cap" style="margin-top:-6px">İçinde olduğu nesne: <b style="color:var(--t2);font-weight:500">${esc(objById(o.parent)?.name)}</b></div>` : ''}
    ${o.comps.some(c => c.bg) ? '' : `<div><span class="lab">Yer ve boyut</span><div class="nfs">${num('X', o.x, '%', .5)}${num('Y', o.y, '%', .5)}${num('Genişlik', o.w, '%', .5)}${num('Döndürme', o.rot || 0, '°')}${num('Saydamlık', o.op ?? 100, '%')}</div></div>`}
    ${o.comps.map((c, i) => `<section class="comp"><div class="ch2">${ic(COMP[c.t][0], 13, 'var(--t3)')}<span style="flex:1;font-weight:500">${COMP[c.t][1]}</span><button class="ib" style="width:26px;height:26px" data-a="compMenu" data-i="${i}" aria-label="Bileşen seçenekleri">${ic('more', 13)}</button></div><div class="cb">${compBody(o, c, i, l)}</div></section>`).join('')}
    ${!o.comps.length ? `<p class="cap" style="margin:0;line-height:17px">Boş nesne. Oyunda görünmez; soldaki listede içine nesne sürükle ya da bileşen ekle.${kidsOf(o.id).length ? ` İçinde ${kidsOf(o.id).length} nesne var; taşıyınca hepsi birlikte taşınır.` : ''}</p>` : ''}
    <button class="b sec addc" data-a="compAdd">${ic('plus', 13)}Bileşen ekle</button></div>`;
}
function objNum(inp) { const o = objById(U.obj); const k = { X: 'x', Y: 'y', 'Genişlik': 'w', 'Döndürme': 'rot', 'Saydamlık': 'op' }[inp.dataset.k]; const v = +inp.value; const dx = k === 'x' ? v - o.x : 0, dy = k === 'y' ? v - o.y : 0; mut('Değer', () => { o[k] = v; descOf(o.id).forEach(d => { d.x += dx; d.y += dy; }); }); }
function objName(inp) { const o = objById(U.obj); if (inp.value.trim()) mut('Ad', () => { o.name = inp.value.trim(); }); }
function compSet(i, k, v) { const o = objById(U.obj); const c = o.comps[i]; mut('Bileşen', () => { if (k === 'bgAsset') { const a = S.assets.find(x => x.id === v); scene().bg = a.art || scene().bg; if (a.url) scene().bgUrl = a.url; else delete scene().bgUrl; } else c[k] = v; if (k === 'char') o.name = S.characters[v].name; }); }
let ctT; function compText(i, ta) { const o = objById(U.obj); if (!ta._h) { H.past.push(snap()); H.fut = []; ta._h = 1; } o.comps[i].text = ta.value; clearTimeout(ctT); ctT = setTimeout(() => { redrawStage(); savedSoon(); }, 120); }
const COMP_NEW = { resim: { asset: null }, karakter: { char: 'nuri' }, metin: { text: 'Yeni metin', size: 5 }, ses: { asset: null, loop: false, vol: 80 }, animasyon: {}, tikla: { act: 'sahne' }, kutu: {} };
A.compAdd = el => { const o = objById(U.obj); const have = new Set(o.comps.map(c => c.t)); const hasKutu = ensureObjs(U.scene).some(x => x.comps.some(c => c.t === 'kutu'));
  menu(el, [{ head: 'Bileşen ekle' }, ...Object.entries(COMP).filter(([t]) => !(t === 'kutu' && hasKutu)).map(([t, [icn, n]]) => ({ label: n, icon: icn, disabled: have.has(t), run: () => mut('Bileşen', () => { o.comps.push({ t, ...COMP_NEW[t] }); }) }))]); };
A.compMenu = el => { const o = objById(U.obj); const i = +el.dataset.i; menu(el, [{ label: 'Yukarı taşı', icon: 'back', disabled: i === 0, run: () => mut('Sıra', () => { const [c] = o.comps.splice(i, 1); o.comps.splice(i - 1, 0, c); }) }, '-', { label: 'Bileşeni kaldır', icon: 'close', danger: true, disabled: !!o.comps[i].bg, run: () => mut('Kaldır', () => { o.comps.splice(i, 1); }) }]); };
A.openCharC = el => { U.char = el.dataset.c; U.back = 'sahne'; go('karakter'); };
A.objAnim = () => { const o = objById(U.obj); U.animOwner = { k: 'obj', sid: U.scene, id: o.id }; U.animBack = 'sahne'; if (!o.anims?.length) { H.past.push(snap()); o.anims = [{ id: nid('k'), name: 'Yeni klip', when: 'elle', fps: 24, len: 24, loop: false, tracks: [{ id: nid('t'), t: 'konumy', name: 'Konum Y', keys: [{ f: 0, v: 0 }, { f: 12, v: -4 }, { f: 24, v: 0 }] }] }]; } U.clip = o.anims[0].id; go('animasyon'); };

V.sahne = app => {
  const l = stageLine(); if (l) U.sel = { k: 'block', id: l.id };
  ensureObjs(U.scene); if (U.obj && !objById(U.obj)) U.obj = null;
  if (!U.obj && U.objScene !== U.scene) { const co = ensureObjs(U.scene).find(o => o.comps.some(c => c.t === 'karakter' && c.char === l?.who)); U.obj = co?.id || null; }
  U.objScene = U.scene;
  const lines = scene().blocks.filter(b => b.t === 'line' || b.t === 'narr');
  const strip = `<div class="lstrip hide-sm">${lines.map((b, i) => `<button data-a="stPick" data-b="${b.id}" class="${l && b.id === l.id ? 'on' : ''}"><span class="th">${sceneArt(scene())}${b.t === 'line' ? `<span style="position:absolute;bottom:0;left:${POSX[b.pos] || 50}%;width:30%;transform:translateX(-50%)">${exprArt(b.who, b.face)}</span>` : ''}</span><span class="cap" style="white-space:nowrap;overflow:hidden;text-overflow:ellipsis"><span class="num">${i + 1}</span> ${esc(b.t === 'line' ? S.characters[b.who]?.name + ': ' + b.text : b.text)}</span></button>`).join('')}</div>`;
  const mid = `<div class="canvtop"><div class="crumb">${ic('image', 14)}<b>${esc(scene().title)}</b><span class="cap">${l ? 'Satır ' + (lines.indexOf(l) + 1) + ' / ' + lines.length : ''}</span></div><div style="display:flex;gap:6px;align-items:center"><span class="cap hide-sm" style="margin-right:6px">Sürükle: taşı. Kenar tutamağı: boyutla. Delete: sil.</span><button class="b sec" data-a="objAdd">${ic('plus', 13)}Nesne</button></div></div>
    <div class="stagewrap" id="sw"><div class="stage" id="stage">${stageObjs(l)}${SELBOX}</div>${tbarHtml(l, U.obj && objById(U.obj))}</div>${strip}`;
  app.innerHTML = shell('sahne', mid, sahneInsp(l));
  bindTree(); bindStage();
  requestAnimationFrame(selBoxPlace); document.fonts?.ready.then(() => U.view === 'sahne' && selBoxPlace());
};
addEventListener('resize', () => { if (U.view === 'sahne') selBoxPlace(); });
let d = null;
function bindStage() {
  const st = $('#stage'); if (!st) return;
  st.addEventListener('pointerdown', e => {
    const h = e.target.closest('.selbox i'); const sr = st.getBoundingClientRect();
    if (h && U.obj) { const o = objById(U.obj); if (o.lock) return; const ix = [...h.parentNode.children].indexOf(h); d = { k: 'size', o, sx: e.clientX, w: o.w, before: snap(), side: ix % 2 ? 1 : -1 }; }
    else {
      const ob = [...$$('#stage .ob')].reverse().find(x => { if (x.classList.contains('bgob')) return false; const r = obRect(x); return e.clientX >= r.left && e.clientX <= r.right && e.clientY >= r.top && e.clientY <= r.bottom; }) || e.target.closest('.ob');
      if (!ob) return; const o = objById(ob.dataset.o);
      if (U.obj !== o.id) { U.obj = o.id; render(); }
      if (o.lock) return; d = { k: 'move', o, sx: e.clientX, sy: e.clientY, x: o.x, y: o.y, kids: descOf(o.id).map(k => [k, k.x, k.y]), before: snap(), moved: false };
    }
    d.sr = sr; $('#stage').setPointerCapture(e.pointerId);
  });
  document.onpointermove = e => {
    if (!d || U.view !== 'sahne') return; const sr = d.sr;
    if (d.k === 'move') { const dx = (e.clientX - d.sx) / sr.width * 100, dy = (e.clientY - d.sy) / sr.height * 100; if (Math.abs(dx) + Math.abs(dy) > .3) d.moved = true; if (!d.moved) return; d.o.x = Math.round((d.x + dx) * 2) / 2; d.o.y = Math.round((d.y + dy) * 2) / 2; d.kids.forEach(([k, x, y]) => { k.x = x + d.o.x - d.x; k.y = y + d.o.y - d.y; }); const l = stageLine(); if (l?.t === 'line' && d.o.comps.some(c => c.t === 'karakter' && c.char === l.who)) l.pos = null; }
    else { d.moved = true; d.o.w = Math.max(4, Math.min(160, Math.round((d.w + d.side * (e.clientX - d.sx) / sr.width * 200) * 2) / 2)); }
    redrawStage();
  };
  document.onpointerup = () => { if (d?.moved) { H.past.push(d.before); H.fut = []; savedSoon(); d = null; render(); } d = null; };
}
document.addEventListener('keydown', e => {
  if (U.view !== 'sahne' || e.target.closest('input,textarea,select,[contenteditable=true]') || $('.scrim') || $('#menu') || !U.obj) return;
  const o = objById(U.obj); if (!o) return;
  if (e.key === 'Delete' || e.key === 'Backspace') { e.preventDefault(); if (o.comps.some(c => c.bg)) toast('Arka plan silinmez; gizleyebilir ya da resmini değiştirebilirsin'); else delObj(o.id); }
  else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'd') { e.preventDefault(); dupObj(o.id); }
  else if (e.key.startsWith('Arrow') && !o.lock) { e.preventDefault(); const s = e.shiftKey ? 5 : .5; const dx = e.key === 'ArrowLeft' ? -s : e.key === 'ArrowRight' ? s : 0, dy = e.key === 'ArrowUp' ? -s : e.key === 'ArrowDown' ? s : 0; mut('Kaydır', () => { o.x += dx; o.y += dy; descOf(o.id).forEach(k => { k.x += dx; k.y += dy; }); }); }
});
const stLine = () => blockById(U.sel.id)[0];
A.stPick = el => { U.sel = { k: 'block', id: el.dataset.b }; render(); };
A.stPos = el => { const l = stLine(); mut('Yer', () => { l.pos = el.dataset.p; }); };
A.stFace = el => { const l = stLine(); exprPop(el, l.who, l.face, id => mut('İfade', () => { l.face = id; })); };
A.leftTabS = el => { U.leftS = el.dataset.t; render(); };
