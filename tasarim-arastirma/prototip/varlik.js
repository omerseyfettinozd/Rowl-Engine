/* Varlık kitaplığı: projenin koleksiyonu + bütün projelerin paylaştığı genel koleksiyon, ikisinde de klasörler. */
const AK = { all: ['grid', 'Tümü'], bg: ['image', 'Arka plan'], char: ['person', 'Karakter'], music: ['music', 'Müzik'], sound: ['sound', 'Ses'], font: ['book', 'Yazı tipi'] };
U.akind = 'all'; U.aq = ''; U.ascope = 'proje'; U.afolder = null; U.asset = U.asset || 'a1';
function wave(seed, w = 170, h = 40, c = 'var(--t3)') { let x = seed * 9301 + 49297, out = ''; for (let i = 0; i < 42; i++) { x = (x * 9301 + 49297) % 233280; const a = 4 + (x / 233280) * (h - 8) * (0.45 + 0.55 * Math.abs(Math.sin(i / (3 + seed % 5) + seed))); out += `<rect x="${i * (w / 42)}" y="${(h - a) / 2}" width="${w / 42 - 1.4}" height="${a}" rx="1"/>`; } return `<svg width="${w}" height="${h}" viewBox="0 0 ${w} ${h}" fill="${c}" aria-hidden="true">${out}</svg>`; }
function athumb(a) {
  if (a.url && a.kind === 'bg') return `<img src="${a.url}" alt="">`;
  if (a.kind === 'bg') return ART.scene(a.art);
  if (a.kind === 'char') { const c = S.characters[a.char]; return !c?.exprs.length ? `<div style="display:flex;flex-direction:column;align-items:center;gap:6px;color:var(--t3)">${ic('person', 26)}<span class="cap">İfade yok</span></div>` : `<div style="height:100%;aspect-ratio:200/250;align-self:flex-end;margin-top:12%">${exprArt(a.char, c.exprs[0].id)}</div>`; }
  if (a.kind === 'music' || a.kind === 'sound') return wave(a.seed || 5);
  if (a.kind === 'font') return `<span style="font-family:${a.name === 'Inter' ? 'Inter' : 'Literata'},serif;font-size:40px;line-height:1">Aa</span>`;
  return '';
}
const usedIn = a => a.kind === 'bg' ? Object.values(S.scenes).filter(s => (a.url ? s.bgUrl === a.url : s.bg === a.art && !s.bgUrl)).map(s => s.title) : a.kind === 'char' ? Object.values(S.scenes).filter(s => s.blocks.some(b => b.who === a.char)).map(s => s.title) : (a.kind === 'music' || a.kind === 'sound') ? Object.values(S.scenes).filter(s => s.music === a.name || (s.objs || []).some(o => o.comps.some(c => c.asset === a.id))).map(s => s.title) : [];
const inProj = () => U.back && !['projeler', ''].includes(U.back);
function aInsp() {
  const a = S.assets.find(x => x.id === U.asset);
  if (!a) return `<div class="insp"><h3>Bir varlık seç</h3><p class="cap" style="margin:0">Ayrıntılarını ve hangi sahnelerde kullanıldığını burada görürsün.</p></div>`;
  const used = usedIn(a); const g = a.scope === 'genel'; const copied = S.assets.some(x => x.from === a.id);
  return `<div class="insp"><div style="position:relative;aspect-ratio:16/10;border-radius:8px;overflow:hidden;background:var(--can);display:flex;align-items:center;justify-content:center;outline:1px solid var(--line);outline-offset:-1px">${athumb(a)}</div>
    <div><h3 style="word-break:break-all">${esc(a.name)}</h3><div class="cap" style="margin-top:2px">${esc(a.meta)}</div></div>
    <div style="display:grid;grid-template-columns:auto 1fr;gap:6px 14px;align-items:center"><span class="cap">Koleksiyon</span><span>${g ? 'Genel, bütün projeler' : esc(S.project.name)}</span><span class="cap">Klasör</span><button class="b ghost" data-a="aMove" style="justify-self:start;padding:0 6px;margin-left:-6px">${ic('folder', 13)}${esc(a.folder || 'Klasörsüz')}${ic('down', 11, 'var(--t3)')}</button>${a.size ? `<span class="cap">Dosya</span><span class="num">${esc(a.size)}</span>` : ''}${a.mobile ? `<span class="cap">Telefonda</span><span class="num">${esc(a.mobile)}, kendiliğinden</span>` : ''}</div>
    ${a.tags ? `<div><span class="lab">Etiketler</span><div style="display:flex;gap:6px;flex-wrap:wrap">${a.tags.map(t => `<span class="chip">${esc(t)}</span>`).join('')}</div></div>` : ''}
    ${g ? '' : `<div><span class="lab">Kullanıldığı yerler</span>${used.length ? used.map(t => `<div class="row" style="padding-left:8px;cursor:default">${ic('image', 13, 'var(--t3)')}${esc(t)}</div>`).join('') : '<div class="cap">Henüz hiçbir sahnede yok</div>'}</div>`}
    <div style="margin-top:auto;display:flex;gap:8px;flex-wrap:wrap">
      ${g ? `<button class="b pri" data-a="aToProj" ${copied ? 'disabled' : ''}>${ic(copied ? 'check' : 'plus', 13)}${copied ? 'Projede var' : esc(S.project.name) + ' projesine ekle'}</button>` : a.kind === 'bg' ? `<button class="b pri" data-a="useBg">${ic('image', 13)}${esc(scene().title)} sahnesinde kullan</button>` : a.kind === 'char' ? `<button class="b pri" data-a="aChar" data-c="${a.char}">${ic('person', 13)}Karakteri aç</button>` : ''}
      ${!g && a.kind !== 'char' ? `<button class="b sec" data-a="aToGen" ${copied ? 'disabled' : ''}>${copied ? 'Genel koleksiyonda' : 'Genel koleksiyona kaydet'}</button>` : ''}
      <button class="b sec" data-a="aDel" style="color:var(--err)">Sil</button></div></div>`;
}
function folderRows(scope) {
  const fs = S.folders[scope]; const cnt = f => S.assets.filter(a => a.scope === scope && (f == null || a.folder === f)).length;
  const row = (f, label, icn) => `<button class="row frow ${U.ascope === scope && U.afolder === f ? 'on' : ''}" style="padding-left:${f == null ? 8 : 24}px" data-a="aFolder" data-s="${scope}" data-f="${f == null ? '' : esc(f)}" data-drop="${scope}|${f == null ? '' : esc(f)}">${ic(icn, 14, 'var(--t3)')}<span class="fnm" style="flex:1">${esc(label)}</span><span class="cap num">${cnt(f)}</span></button>`;
  return row(null, scope === 'proje' ? S.project.name : 'Genel koleksiyon', scope === 'proje' ? 'book' : 'grid') + fs.map(f => row(f, f, 'folder')).join('') + `<button class="row" style="padding-left:24px;color:var(--t3)" data-a="aNewFolder" data-s="${scope}">${ic('plus', 13)}<span>Yeni klasör</span></button>`;
}
V.varliklar = app => {
  const q = U.aq.toLocaleLowerCase('tr');
  const list = S.assets.filter(a => a.scope === U.ascope && (U.afolder == null || a.folder === U.afolder) && (U.akind === 'all' || a.kind === U.akind) && (!q || a.name.toLocaleLowerCase('tr').includes(q) || (a.tags || []).some(t => t.includes(q))));
  if (!list.some(a => a.id === U.asset)) U.asset = list[0]?.id || null;
  const left = `<aside class="isl left"><div style="padding:8px;flex:1;overflow:auto"><div class="mhead" style="padding-left:8px">Bu proje</div>${folderRows('proje')}<div class="mhead" style="padding-left:8px;margin-top:10px">Bütün projeler</div>${folderRows('genel')}</div>
    <div class="leftfoot"><div class="cap" style="padding:2px 4px;line-height:16px">Bir varlığı klasöre sürükleyerek taşı. Genel koleksiyondakiler her projede kullanılabilir.</div></div></aside>`;
  const tile = a => `<button class="at ${U.asset === a.id ? 'on' : ''}" data-a="aPick" data-id="${a.id}" draggable="true"><div class="th">${athumb(a)}${a.kind === 'char' && !S.characters[a.char]?.exprs.length ? `<span class="tag err">${ic('warn', 11)}Resim yok</span>` : a.isNew ? `<span class="tag" style="color:var(--acc-t)">Yeni</span>` : ''}${a.kind === 'char' && S.characters[a.char]?.anims.length ? `<span class="badge">${ic('play', 9)}${S.characters[a.char].anims.length} animasyon</span>` : ''}</div><div style="padding:0 2px"><div style="font-weight:500;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${esc(a.name)}</div><div class="cap" style="margin-top:2px">${esc(a.meta)}</div></div></button>`;
  const title = U.afolder ?? (U.ascope === 'proje' ? S.project.name : 'Genel koleksiyon');
  const mid = `<div class="canvtop" style="height:auto;min-height:52px;flex-wrap:wrap;gap:8px;padding:8px 10px 8px 14px"><div class="crumb">${ic(U.afolder ? 'folder' : U.ascope === 'proje' ? 'book' : 'grid', 14)}<b>${esc(title)}</b><span class="cap num">${list.length} varlık</span></div>
      <div style="display:flex;gap:6px;align-items:center;flex-wrap:wrap"><div class="search" style="margin:0;width:200px">${ic('search', 13)}<input placeholder="Ad ya da etiketle ara" value="${esc(U.aq)}" data-keep="aq" oninput="U.aq=this.value;render()" aria-label="Varlık ara"></div><button class="b pri" data-a="aImport">${ic('plus', 13)}İçe aktar</button></div></div>
    <div class="chipsx" style="padding:10px 14px 0">${Object.entries(AK).map(([k, [i, n]]) => `<button class="chip ${U.akind === k ? 'on' : ''}" data-a="aKind" data-k="${k}">${ic(i, 12)}${n}</button>`).join('')}</div>
    <div style="flex:1;overflow:auto;padding:14px 16px 16px" id="agrid">${list.length ? `<div class="agrid">${list.map(tile).join('')}</div>` : `<div style="height:100%;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:6px;text-align:center"><div style="font-weight:500">${q ? `“${esc(U.aq)}” ile eşleşen varlık yok` : 'Bu klasör boş'}</div><div class="cap">Dosyaları buraya sürükleyip bırak; ${U.afolder ? esc(U.afolder) + ' klasörüne' : 'bu koleksiyona'} eklenir.</div></div>`}</div>
    <div class="drop" id="drop">Bırak, ${esc(title)} içine eklensin</div><input type="file" id="afile" accept="image/*,audio/*" multiple hidden onchange="aFiles(this.files)">`;
  app.innerHTML = `<header class="top"><div class="l"><button class="b ghost" data-a="aExit">${ic('back', 14)}<span>${inProj() ? esc(S.project.name) : 'Projeler'}</span></button></div><div class="c" style="font-weight:500">Varlık kitaplığı</div><div class="r"><button class="ib" data-a="moreMenu" aria-label="Diğer">${ic('more', 16)}</button></div></header>
    <div class="work">${left}<main class="isl mid" id="amid">${mid}</main><div class="right"><section class="isl" style="flex:1;min-height:0;display:flex;flex-direction:column">${aInsp()}</section></div></div>`;
  const m = $('#amid'); let dc = 0;
  m.addEventListener('dragenter', e => { if (!e.dataTransfer.types.includes('Files')) return; e.preventDefault(); dc++; $('#drop').classList.add('on'); });
  m.addEventListener('dragover', e => e.preventDefault());
  m.addEventListener('dragleave', () => { if (--dc <= 0) { dc = 0; $('#drop').classList.remove('on'); } });
  m.addEventListener('drop', e => { e.preventDefault(); dc = 0; $('#drop').classList.remove('on'); if (e.dataTransfer.files.length) aFiles(e.dataTransfer.files); });
  $('#agrid').addEventListener('dragstart', e => { const t = e.target.closest('.at'); if (t) { e.dataTransfer.setData('text/rowl-asset', t.dataset.id); e.dataTransfer.effectAllowed = 'move'; } });
  $$('[data-drop]').forEach(r => { r.addEventListener('dragover', e => { if (e.dataTransfer.types.includes('text/rowl-asset')) { e.preventDefault(); r.classList.add('dropon'); } }); r.addEventListener('dragleave', () => r.classList.remove('dropon'));
    r.addEventListener('drop', e => { const id = e.dataTransfer.getData('text/rowl-asset'); if (!id) return; e.preventDefault(); e.stopPropagation(); const [sc, f] = r.dataset.drop.split('|'); moveAsset(id, sc, f || null); }); });
  $$('.frow').forEach(r => r.addEventListener('dblclick', () => { if (!r.dataset.f) return; const sc = r.dataset.s, old = r.dataset.f; renameInline(r.querySelector('.fnm'), old, v => { if (S.folders[sc].includes(v)) { toast('Bu adda klasör var'); render(); return; } mut('Klasör', () => { S.folders[sc] = S.folders[sc].map(x => x === old ? v : x); S.assets.forEach(a => { if (a.scope === sc && a.folder === old) a.folder = v; }); if (U.afolder === old) U.afolder = v; }); }); }));
};
function moveAsset(id, sc, f) {
  const a = S.assets.find(x => x.id === id); if (!a) return;
  if (a.scope !== sc) { const c = { ...JSON.parse(JSON.stringify(a)), id: nid('a'), scope: sc, folder: f || (sc === 'proje' ? S.folders.proje[0] : S.folders.genel[0]), from: a.id, isNew: true }; mut('Kopyala', () => { S.assets.push(c); }); toast(sc === 'genel' ? `${a.name} genel koleksiyona kopyalandı` : `${a.name} projeye eklendi`); return; }
  mut('Taşı', () => { a.folder = f; }); toast(`${a.name} ${f ? f + ' klasörüne' : 'klasör dışına'} taşındı`);
}
function aFiles(files) {
  const fs = [...files].filter(f => /^(image|audio)\//.test(f.type)); if (!fs.length) { toast('Yalnız resim ve ses dosyaları eklenebilir'); return; }
  const before = snap(); let last;
  fs.forEach(f => { const url = URL.createObjectURL(f); const img = f.type.startsWith('image'); const kb = f.size / 1024; const a = { id: nid('a'), name: f.name, kind: img ? 'bg' : 'sound', url, meta: img ? 'Arka plan' : 'Ses', size: (kb > 1024 ? (kb / 1024).toFixed(1).replace('.', ',') + ' MB' : Math.round(kb) + ' KB') + ', ' + (f.name.split('.').pop() || '').toUpperCase(), seed: f.size % 50, scope: U.ascope, folder: U.afolder ?? (U.ascope === 'proje' ? S.folders.proje[0] : null), isNew: true }; if (img) { const im = new Image(); im.onload = () => { a.meta = `Arka plan, ${im.naturalWidth}×${im.naturalHeight}`; a.mobile = 'WebP, küçültülecek'; if (U.view === 'varliklar') render(); }; im.src = url; } S.assets.unshift(a); last = a; });
  H.past.push(before); H.fut = []; U.asset = last.id; U.akind = 'all'; render(); toast(`${fs.length === 1 ? fs[0].name : fs.length + ' dosya'} ${U.ascope === 'proje' ? S.project.name + ' projesine' : 'genel koleksiyona'} eklendi`);
}
A.aFolder = el => { U.ascope = el.dataset.s; U.afolder = el.dataset.f || null; render(); };
A.aNewFolder = el => { const sc = el.dataset.s; let n = 'Yeni klasör', i = 2; while (S.folders[sc].includes(n)) n = 'Yeni klasör ' + i++; mut('Klasör', () => { S.folders[sc].push(n); U.ascope = sc; U.afolder = n; }); const r = $(`.frow[data-s="${sc}"][data-f="${n}"] .fnm`); if (r) renameInline(r, n, v => mut('Klasör', () => { S.folders[sc] = S.folders[sc].map(x => x === n ? v : x); U.afolder = v; })); };
A.aMove = el => { const a = S.assets.find(x => x.id === U.asset); menu(el, [{ head: 'Klasöre taşı' }, ...S.folders[a.scope].map(f => ({ label: f, icon: f === a.folder ? 'check' : 'folder', run: () => moveAsset(a.id, a.scope, f) })), { label: 'Klasörsüz', icon: a.folder ? '' : 'check', run: () => moveAsset(a.id, a.scope, null) }]); };
A.aToProj = () => moveAsset(U.asset, 'proje', null);
A.aToGen = () => moveAsset(U.asset, 'genel', null);
A.aKind = el => { U.akind = el.dataset.k; render(); };
A.aPick = el => { U.asset = el.dataset.id; render(); };
A.aImport = () => $('#afile').click();
A.aExit = () => go(inProj() && !['varliklar', 'onizleme'].includes(U.back) ? U.back : 'projeler');
A.aChar = el => { U.char = el.dataset.c; U.back = 'varliklar'; go('karakter'); };
A.useBg = () => { const a = S.assets.find(x => x.id === U.asset); mut('Arka plan', () => { if (a.url) scene().bgUrl = a.url; else { scene().bg = a.art; delete scene().bgUrl; } }); toast(`${scene().title} sahnesinin arka planı değişti`); };
A.aDel = async () => { const a = S.assets.find(x => x.id === U.asset); const used = a.scope === 'proje' ? usedIn(a) : []; const ok = await confirmDlg({ title: `${a.name} silinsin mi?`, body: a.scope === 'genel' ? 'Genel koleksiyondan kalkar; projelere eklenmiş kopyalar kalır. Ctrl Z ile geri alabilirsin.' : used.length ? `${used.length} sahnede kullanılıyor; orada boş görünecek. Ctrl Z ile geri alabilirsin.` : 'Hiçbir sahnede kullanılmıyor. Ctrl Z ile geri alabilirsin.', ok: 'Sil', danger: true }); if (!ok) return; const before = snap(); mut('Varlık sil', () => { S.assets = S.assets.filter(x => x !== a); U.asset = null; }); toast(`${a.name} silindi`, () => { restore(before); U.asset = a.id; render(); }); };
