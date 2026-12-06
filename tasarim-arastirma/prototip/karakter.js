/* Karakter: sınırsız ifade (gruplu, aranır, toplu yüklenir) ve animasyon klipleri. */
U.char = U.char || 'nuri'; U.ctab = 'ifadeler'; U.expr = null; U.eq = ''; U.eg = ''; U.cTalk = false;
const ch = () => S.characters[U.char] || S.characters.nuri;
function usesOf(cid, eid) { let n = 0; Object.values(S.scenes).forEach(s => s.blocks.forEach(b => { if (b.t === 'line' && b.who === cid && b.face === eid) n++; })); return n; }
function exprInsp(c) {
  const e = c.exprs.find(x => x.id === U.expr); if (!e) return `<div class="insp"><h3>İfade seç</h3><p class="cap" style="margin:0;line-height:17px">Bir ifadeye tıkla. İstediğin kadar ifade ekleyebilir, gruplara ayırabilirsin.</p></div>`;
  const groups = [...new Set(c.exprs.map(x => x.group).filter(Boolean))]; const n = usesOf(U.char, e.id);
  return `<div class="insp"><div style="aspect-ratio:200/250;max-height:180px;align-self:center;border-radius:8px;overflow:hidden;background:var(--can)">${exprArt(U.char, e.id)}</div>
    <label><span class="lab">Ad</span><input class="field" value="${esc(e.name)}" onchange="exSet('name',this.value)"></label>
    <label><span class="lab">Grup</span><input class="field" list="grps" value="${esc(e.group || '')}" placeholder="Grupsuz" onchange="exSet('group',this.value)"><datalist id="grps">${groups.map(g => `<option value="${esc(g)}">`).join('')}</datalist></label>
    <div><span class="lab">Resim</span><div style="display:flex;gap:8px"><button class="b sec" data-a="exImg">${ic('image', 13)}Resmi değiştir</button></div><div class="cap" style="margin-top:6px">PNG, saydam zeminli. Katmanlı dosya da olabilir.</div></div>
    <div class="cap">${n ? `${n} satırda kullanılıyor` : 'Henüz hiçbir satırda kullanılmıyor'}</div>
    <div style="margin-top:auto;display:flex;gap:8px"><button class="b sec" data-a="exDup">Çoğalt</button><button class="b sec" data-a="exDel" style="color:var(--err)">Sil</button></div></div>`;
}
function animList(c) {
  return `<div style="flex:1;overflow:auto;padding:4px 12px 12px">${c.anims.map(a => `<div class="cliprow ${U.clip === a.id ? 'on' : ''}" data-a="clipSel" data-k="${a.id}">
    <span style="width:34px;height:34px;border-radius:7px;background:var(--can);display:flex;align-items:center;justify-content:center;color:var(--t3);flex:none">${ic(a.tracks[0] ? TRACK[a.tracks[0].t][0] : 'speed', 15)}</span>
    <span style="flex:1;min-width:0"><span style="display:block;font-weight:500">${esc(a.name)}</span><span class="cap">${esc(WHEN[a.when])}${a.when === 'rastgele' ? `, ${a.min} ila ${a.max} sn` : ''}, ${a.tracks.length} iz, ${a.len} kare, ${a.fps} fps${a.loop ? ', döngü' : ''}</span></span>
    <button class="sw ${a.off ? '' : 'on'}" role="switch" aria-checked="${!a.off}" aria-label="Açık" data-a="clipOn" data-k="${a.id}"></button>
    <button class="b sec" data-a="clipEdit" data-k="${a.id}">${ic('edit', 13)}Düzenle</button></div>`).join('') || '<div class="cap" style="padding:20px 4px">Henüz animasyon yok.</div>'}</div>`;
}
V.karakter = app => {
  const c = ch(); if (!c.exprs.some(e => e.id === U.expr)) U.expr = c.exprs[0]?.id || null;
  const list = `<aside class="isl left"><div style="padding:8px;flex:1;overflow:auto">${Object.entries(S.characters).map(([id, x]) => `<button class="row ${U.char === id ? 'on' : ''}" style="padding-left:8px;min-height:44px" data-a="caPick" data-c="${id}"><span style="width:28px;height:28px;border-radius:14px;overflow:hidden;background:var(--rai);flex:none;display:flex;align-items:center;justify-content:center;color:var(--t3)">${x.exprs.length ? exprArt(id, x.exprs[0].id, '', { bg: true }) : ic('person', 14)}</span><span style="display:flex;flex-direction:column;flex:1"><span>${esc(x.name)}</span><span class="cap" style="${x.exprs.length ? '' : 'color:var(--warn)'}">${x.exprs.length ? `${x.exprs.length} ifade, ${x.anims.length} animasyon` : 'İfade yok'}</span></span></button>`).join('')}</div>
    <div class="leftfoot"><button class="b sec" style="width:100%" data-a="caNew">${ic('plus', 13)}Yeni karakter</button></div></aside>`;
  const q = U.eq.toLocaleLowerCase('tr'); const groups = [...new Set(c.exprs.map(e => e.group || 'Grupsuz'))];
  const shown = c.exprs.filter(e => (!q || e.name.toLocaleLowerCase('tr').includes(q)) && (!U.eg || (e.group || 'Grupsuz') === U.eg));
  const preview = `<div class="cstage" style="flex:none;height:min(42vh,360px)">${c.exprs.length ? `<div style="position:absolute;left:50%;bottom:0;height:96%;aspect-ratio:200/250;transform:translateX(-50%)">${animHtml(U.char, U.expr, { talk: U.cTalk })}</div>` : `<div style="position:absolute;inset:0;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:8px;color:var(--t2)">${ic('person', 30)}<div style="font-weight:500;color:var(--t1)">${esc(c.name)} için ifade yok</div><div class="cap">Resimleri buraya sürükle ya da aşağıdan ekle. Her resim bir ifade olur.</div></div>`}
    <div style="position:absolute;left:12px;top:10px;display:flex;gap:6px"><span class="cap">Canlı önizleme</span></div>
    ${c.exprs.length ? `<div class="seg" style="position:absolute;right:10px;top:8px"><button class="${U.cTalk ? '' : 'on'}" data-a="caTalk" data-v="0">Boşta</button><button class="${U.cTalk ? 'on' : ''}" data-a="caTalk" data-v="1">Konuşurken</button></div>` : ''}</div>`;
  const exprTab = `<div class="etools"><div class="search" style="margin:0;width:200px">${ic('search', 13)}<input placeholder="İfade ara" value="${esc(U.eq)}" data-keep="eq" oninput="U.eq=this.value;render()" aria-label="İfade ara"></div>
      <div class="chipsx">${['', ...groups].map(g => `<button class="chip ${U.eg === g ? 'on' : ''}" data-a="caGrp" data-g="${esc(g)}">${g ? esc(g) : 'Tümü'}<span class="num" style="opacity:.6">${g ? c.exprs.filter(e => (e.group || 'Grupsuz') === g).length : c.exprs.length}</span></button>`).join('')}</div>
      <button class="b pri" data-a="exAdd" style="margin-left:auto">${ic('plus', 13)}İfade ekle</button></div>
    <div class="egrid" id="egrid">${shown.map(e => `<button class="ecard ${U.expr === e.id ? 'on' : ''}" data-a="exSel" data-e="${e.id}"><div class="im" style="aspect-ratio:200/250;background:var(--can)">${exprArt(U.char, e.id)}</div><span style="white-space:nowrap;overflow:hidden;text-overflow:ellipsis;font-weight:${U.expr === e.id ? 500 : 400}">${esc(e.name)}</span></button>`).join('')}${c.exprs.length && !shown.length ? '<div class="cap" style="grid-column:1/-1;padding:16px 0">Eşleşen ifade yok</div>' : ''}</div>`;
  const animTab = `<div class="etools"><span class="cap" style="line-height:17px;max-width:520px">Her klip ne zaman oynayacağını kendisi bilir. Konuşma, göz kırpma, nefes ya da kendi yaptığın herhangi bir hareket.</span><button class="b pri" data-a="clipNew" style="margin-left:auto">${ic('plus', 13)}Yeni animasyon</button></div>${animList(c)}`;
  const mid = `<div class="canvtop"><div class="crumb">${ic('person', 14)}<b>${esc(c.name)}</b><span class="cap">${esc(c.role || '')}</span></div><div class="seg"><button class="${U.ctab === 'ifadeler' ? 'on' : ''}" data-a="caTab" data-t="ifadeler">İfadeler <span class="num" style="opacity:.6">${c.exprs.length}</span></button><button class="${U.ctab === 'anim' ? 'on' : ''}" data-a="caTab" data-t="anim">Animasyonlar <span class="num" style="opacity:.6">${c.anims.length}</span></button></div></div>
    <div style="flex:1;min-height:0;display:flex;flex-direction:column;gap:12px;padding:12px 12px 0" id="cmid">${preview}<div style="flex:1;min-height:0;display:flex;flex-direction:column">${U.ctab === 'ifadeler' ? exprTab : animTab}</div></div>
    <div class="drop" id="drop">Bırak, her resim bir ifade olsun</div><input type="file" id="exfile" accept="image/*" multiple hidden onchange="exFiles(this.files)"><input type="file" id="exone" accept="image/*" hidden onchange="exReplace(this.files)">`;
  const insp = U.ctab === 'ifadeler' ? exprInsp(c) : clipInsp(c);
  app.innerHTML = `<header class="top"><div class="l"><button class="b ghost" data-a="caExit">${ic('back', 14)}<span>${esc(S.project.name)}</span></button></div><div class="c" style="font-weight:500">Karakterler</div><div class="r"><button class="ib" data-a="moreMenu" aria-label="Diğer">${ic('more', 16)}</button></div></header>
    <div class="work">${list}<main class="isl mid" id="cmain">${mid}</main><div class="right"><section class="isl" style="flex:1;min-height:0;display:flex;flex-direction:column">${insp}</section></div></div>`;
  const m = $('#cmain'); let dc = 0;
  m.addEventListener('dragenter', e => { if (U.ctab !== 'ifadeler') return; e.preventDefault(); dc++; $('#drop').classList.add('on'); });
  m.addEventListener('dragover', e => e.preventDefault());
  m.addEventListener('dragleave', () => { if (--dc <= 0) { dc = 0; $('#drop').classList.remove('on'); } });
  m.addEventListener('drop', e => { e.preventDefault(); dc = 0; $('#drop').classList.remove('on'); if (U.ctab === 'ifadeler') exFiles(e.dataTransfer.files); });
  $('#egrid')?.addEventListener('dblclick', e => { const b = e.target.closest('.ecard'); if (!b) return; const x = c.exprs.find(y => y.id === b.dataset.e); renameInline(b.querySelector('span'), x.name, v => mut('Ad', () => { x.name = v; })); });
};
function clipInsp(c) {
  const a = c.anims.find(x => x.id === U.clip) || c.anims[0]; if (!a) return `<div class="insp"><h3>Animasyon yok</h3><p class="cap" style="margin:0">Yeni animasyon oluştur.</p></div>`; U.clip = a.id;
  return `<div class="insp"><div><h3>${esc(a.name)}</h3><div class="cap" style="margin-top:2px">${a.tracks.length} iz, ${(a.len / a.fps).toFixed(1).replace('.', ',')} sn</div></div>
    <label><span class="lab">Ne zaman oynar</span><select class="field" onchange="clipSet('when',this.value)">${Object.entries(WHEN).map(([k, v]) => `<option value="${k}" ${a.when === k ? 'selected' : ''}>${v}</option>`).join('')}</select></label>
    ${a.when === 'elle' ? '<div class="cap" style="margin-top:-8px;line-height:17px">Yaz kipinde bir satırın denetçisinden seçilince oynar.</div>' : ''}
    <div><span class="lab">İzler</span>${a.tracks.map(t => `<div class="row" style="padding-left:8px;cursor:default">${ic(TRACK[t.t][0], 13, 'var(--t3)')}<span style="flex:1">${esc(t.name)}</span><span class="cap num">${t.keys.length} ana kare</span></div>`).join('')}</div>
    <button class="b pri" data-a="clipEdit" data-k="${a.id}" style="margin-top:auto">${ic('edit', 13)}Zaman çizelgesinde aç</button></div>`;
}
function exSet(k, v) { const e = ch().exprs.find(x => x.id === U.expr); mut('İfade', () => { e[k] = v.trim(); }); }
function exFiles(files) {
  const fs = [...files].filter(f => f.type.startsWith('image/')); if (!fs.length) { toast('Yalnız resim dosyaları ifade olabilir'); return; }
  const c = ch(); let last;
  mut('İfade ekle', () => { fs.forEach(f => { const e = { id: nid('e'), name: f.name.replace(/\.[^.]+$/, '').replace(/[-_]+/g, ' '), url: URL.createObjectURL(f), group: U.eg && U.eg !== 'Grupsuz' ? U.eg : 'Yeni' }; c.exprs.push(e); last = e; }); c.missing = false; U.expr = last.id; });
  toast(fs.length === 1 ? `${last.name} ifadesi eklendi` : `${fs.length} ifade eklendi`);
}
function exReplace(files) { const f = files[0]; if (!f) return; const e = ch().exprs.find(x => x.id === U.expr); mut('Resim', () => { e.url = URL.createObjectURL(f); }); }
A.exAdd = el => menu(el, [{ label: 'Resimlerden ekle', icon: 'image', k: 'Çoklu seçim', run: () => $('#exfile').click() }, { label: 'Seçili ifadeyi çoğalt', icon: 'plus', disabled: !U.expr, run: A.exDup }]);
A.exImg = () => $('#exone').click();
A.exSel = el => { U.expr = el.dataset.e; render(); };
A.exDup = () => { const c = ch(); const e = c.exprs.find(x => x.id === U.expr); const n = { ...e, id: nid('e'), name: e.name + ' 2' }; mut('Çoğalt', () => { c.exprs.splice(c.exprs.indexOf(e) + 1, 0, n); U.expr = n.id; }); };
A.exDel = async () => { const c = ch(); const e = c.exprs.find(x => x.id === U.expr); const n = usesOf(U.char, e.id);
  if (n && !(await confirmDlg({ title: `${e.name} silinsin mi?`, body: `${n} satır bu ifadeyi kullanıyor; o satırlar ilk ifadeye döner. Ctrl Z ile geri alabilirsin.`, ok: 'Sil', danger: true }))) return;
  const before = snap(); mut('İfade sil', () => { c.exprs = c.exprs.filter(x => x !== e); U.expr = c.exprs[0]?.id; }); toast(`${e.name} silindi`, () => { restore(before); U.expr = e.id; render(); }); };
A.caGrp = el => { U.eg = el.dataset.g; render(); };
A.caTab = el => { U.ctab = el.dataset.t; render(); };
A.caTalk = el => { U.cTalk = el.dataset.v === '1'; render(); };
A.caPick = el => { U.char = el.dataset.c; U.expr = null; U.clip = null; U.eg = ''; render(); };
A.caNew = () => { const id = nid('c'); mut('Karakter', () => { S.characters[id] = { name: 'Yeni karakter', role: '', exprs: [], anims: [] }; U.char = id; U.ctab = 'ifadeler'; }); toast('Yeni karakter eklendi. Resimlerini sürükleyip bırak.'); };
A.caExit = () => go(U.back && !['karakter', 'onizleme', 'animasyon'].includes(U.back) ? U.back : 'yaz');
A.clipSel = (el, e) => { if (e.target.closest('button')) return; U.clip = el.dataset.k; render(); };
A.clipOn = (el, e) => { e.stopPropagation(); const a = ch().anims.find(x => x.id === el.dataset.k); mut('Aç kapa', () => { a.off = !a.off; }); };
A.clipEdit = (el, e) => { e?.stopPropagation(); U.clip = el.dataset.k; U.animOwner = { k: 'char', id: U.char }; U.animBack = 'karakter'; go('animasyon'); };
function clipSet(k, v) { const a = ch().anims.find(x => x.id === U.clip); mut('Klip', () => { a[k] = v; if (k === 'when' && v === 'rastgele') { a.min ??= 3; a.max ??= 5; } }); }
A.clipNew = el => {
  const c = ch(); const mk = (name, when, fps, len, loop, tracks) => { const a = { id: nid('k'), name, when, fps, len, loop, tracks }; mut('Animasyon', () => { c.anims.push(a); U.clip = a.id; }); U.animOwner = { k: 'char', id: U.char }; U.animBack = 'karakter'; go('animasyon'); };
  menu(el, [{ head: 'Yeni animasyon' }, { label: 'Boş klip', icon: 'plus', run: () => mk('Yeni animasyon', 'elle', 24, 24, false, []) },
    { label: 'Resimlerden kare kare', icon: 'image', k: 'Resimleri seç', run: () => { const i = document.createElement('input'); i.type = 'file'; i.accept = 'image/*'; i.multiple = true; i.onchange = () => { const fs = [...i.files]; if (!fs.length) return; mk('Kare kare', 'elle', 12, fs.length, true, [{ id: nid('t'), t: 'kare', name: 'Kareler', keys: fs.map((f, n) => ({ f: n, src: 'url:' + URL.createObjectURL(f) })) }]); }; i.click(); } },
    { label: 'Konuşma (ağız kareleri)', icon: 'talk', run: () => mk('Konuşma 2', 'konusurken', 10, 6, true, [{ id: nid('t'), t: 'kare', name: 'Ağız', keys: [{ f: 0, src: 'ifade' }, { f: 2, src: 'agiz2' }, { f: 4, src: 'agiz1' }] }]) },
    { label: 'Hareket (ana karelerle)', icon: 'fit', run: () => mk('Hareket', 'elle', 24, 24, false, [{ id: nid('t'), t: 'konumy', name: 'Konum Y', keys: [{ f: 0, v: 0 }, { f: 12, v: -3 }, { f: 24, v: 0 }] }]) }]);
};
