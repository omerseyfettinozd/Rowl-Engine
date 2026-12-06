/* Projeler: çoklu proje, şablonlar, tarayıcıda kalıcı kayıt, içe ve dışa aktarma.
   Genel koleksiyon bütün projelerde ortaktır; her proje yalnız kendi varlıklarını taşır. */
const STORE_KEY = 'rowl-proto-v3';
const PROJ = { cur: null, order: [], p: {}, meta: {}, genel: { assets: [], folders: [] } };
const THEME0 = { box: 'serit', pos: 'alt', w: 86, boxBg: '#080C16', boxOp: 82, radius: 10, font: 'Literata', size: 3.9, text: '#E9E3CF', name: '#F3D98A', nameStyle: 'ust', narrItalic: true, choice: 'orta', choiceBg: '#080C16', choiceOp: 80, choiceFg: '#E9E3CF', frame: null, slice: 30 };
const SET0 = { aspect: '16:9', w: 1920, h: 1080, speed: 1, autoDelay: 1.8, slots: 12, langs: ['Türkçe'], rollback: true, skipSeen: true, endText: 'Son' };
const ASPECTS = { '16:9': [1920, 1080], '4:3': [1440, 1080], '21:9': [2560, 1080], '1:1': [1080, 1080], '9:16': [1080, 1920], '3:4': [1080, 1440] };

function blankProject(name) {
  const sid = nid('s');
  return { project: { name }, chapters: [{ id: nid('c'), name: 'Bölüm 1', scenes: [sid] }], start: sid, characters: {}, vars: [],
    scenes: { [sid]: { title: 'Başlangıç', x: 80, y: 120, blocks: [{ id: nid('b'), t: 'narr', text: '' }] } },
    folders: { proje: [], genel: [] }, assets: [], theme: { ...THEME0 }, settings: { ...SET0, langs: ['Türkçe'] } };
}
const TPL = {
  bos: ['Boş hikâye', 'Tek bir boş sahne. Her şeyi sen kurarsın.'],
  gorsel: ['Görsel roman', 'Bir karakter, bir konuşma ve bir seçimle başlar.'],
  yazi: ['Yazı oyunu', 'Karakter resmi yok; tam ekran metin ve seçimler.'],
  dikey: ['Dikey telefon', 'Ekran 9:16. Telefonda tek elle oynanır.'],
};
function tplMake(k, p) {
  const s = p.scenes[p.start];
  if (k === 'gorsel' || k === 'dikey') {
    const cid = nid('c'); p.characters[cid] = { name: 'Karakter 1', role: '', exprs: [], anims: [] };
    const sA = nid('s'), sB = nid('s');
    s.blocks = [{ id: nid('b'), t: 'narr', text: 'Hikâye burada başlıyor.' }, { id: nid('b'), t: 'line', who: cid, face: '', pos: 'orta', text: 'Merhaba. Benimle gelir misin?' },
      { id: nid('b'), t: 'choice', options: [{ text: 'Gelirim', to: sA }, { text: 'Önce düşüneyim', to: sB }] }];
    p.scenes[sA] = { title: 'Yola çıkış', x: 440, y: 40, blocks: [{ id: nid('b'), t: 'narr', text: '' }] };
    p.scenes[sB] = { title: 'Bekleyiş', x: 440, y: 300, blocks: [{ id: nid('b'), t: 'narr', text: '' }] };
    p.chapters[0].scenes.push(sA, sB);
  }
  if (k === 'yazi') { Object.assign(p.theme, { box: 'tam', choice: 'alt', size: 3.6 }); s.blocks = [{ id: nid('b'), t: 'narr', text: 'Gözlerini açtığında oda karanlıktı.' }, { id: nid('b'), t: 'choice', options: [{ text: 'Işığı ara', to: null }, { text: 'Bekle', to: null }] }]; }
  if (k === 'dikey') Object.assign(p.settings, { aspect: '9:16', w: 1080, h: 1920 });
  return p;
}
function migrate(p) {
  p.project ||= { name: 'Adsız proje' }; p.theme = { ...THEME0, ...(p.theme || {}) }; p.settings = { ...SET0, ...(p.settings || {}) };
  p.folders ||= { proje: [], genel: [] }; p.folders.proje ||= []; p.assets ||= []; p.vars ||= []; p.characters ||= {}; p.chapters ||= [];
  p.vars.forEach(v => { v.type ||= typeof v.v === 'boolean' ? 'mantik' : typeof v.v === 'number' ? 'sayi' : 'metin'; });
  Object.values(p.scenes).forEach(s => s.blocks.forEach(b => { if (b.t === 'choice') b.options.forEach(o => { if (o.set && !o.ops) { o.ops = Object.entries(o.set).map(([k, v]) => typeof v === 'boolean' ? `${k} = ${v ? 'doğru' : 'yanlış'}` : `${k} += ${v}`).join('\n'); delete o.set; } }); }));
  Object.values(p.characters).forEach(c => { c.exprs ||= []; c.anims ||= []; });
  return p;
}
const stripP = p => ({ ...p, assets: p.assets.filter(a => a.scope !== 'genel'), folders: { ...p.folders, genel: [] } });
function syncGenel() { if (!S) return; PROJ.genel.assets = S.assets.filter(a => a.scope === 'genel'); PROJ.genel.folders = S.folders.genel || []; }

/* kalıcı kayıt */
let persistT, storeWarned = false;
function persist() { clearTimeout(persistT); persistT = setTimeout(persistNow, 350); }
function persistNow() {
  if (!S) return; syncGenel();
  if (PROJ.cur && !S.__ghost) { PROJ.p[PROJ.cur] = S; PROJ.meta[PROJ.cur] = { ...(PROJ.meta[PROJ.cur] || {}), t: Date.now() }; }
  const out = { v: 3, cur: PROJ.cur, order: PROJ.order, meta: PROJ.meta, genel: PROJ.genel, p: {} };
  PROJ.order.forEach(id => { const p = PROJ.p[id]; if (p) out.p[id] = stripP(p); });
  try { localStorage.setItem(STORE_KEY, JSON.stringify(out)); U.saveErr = false; }
  catch (e) { U.saveErr = true; if (!storeWarned) { storeWarned = true; toast('Tarayıcı deposu doldu. Değişiklikler bu sekmede duruyor; büyük resimleri küçült ya da projeyi dışa aktar.'); } }
}
function attachProj(id) {
  if (S) { syncGenel(); if (!S.__ghost) S.assets = S.assets.filter(a => a.scope !== 'genel'); }
  const p = id && PROJ.p[id];
  S = p ? migrate(p) : Object.assign(blankProject(''), { __ghost: true });
  S.assets = S.assets.filter(a => a.scope !== 'genel').concat(PROJ.genel.assets); S.folders.genel = PROJ.genel.folders;
  PROJ.cur = p ? id : null; H.past = []; H.fut = []; regFonts();
  U.scene = S.start; const fb = S.scenes[S.start]?.blocks[0]; U.sel = fb ? { k: 'block', id: fb.id } : { k: 'scene', id: S.start };
  U.obj = null; U.objScene = null; U.char = Object.keys(S.characters)[0] || null; U.expr = null; U.clip = null; U.asset = null; U.animOwner = null;
  U.open = Object.fromEntries(S.chapters.map(c => [c.id, true])); if (typeof OY !== 'undefined') { OY.stop?.(); OY.st = null; }
}
function boot() {
  let d = null; try { d = JSON.parse(localStorage.getItem(STORE_KEY) || 'null'); } catch (e) { }
  if (d && d.v === 3 && d.p) Object.assign(PROJ, { cur: d.cur, order: (d.order || []).filter(id => d.p[id]), p: d.p, meta: d.meta || {}, genel: d.genel || PROJ.genel });
  else {
    const seed = JSON.parse(JSON.stringify(SEED));
    PROJ.genel = { assets: seed.assets.filter(a => a.scope === 'genel'), folders: seed.folders.genel };
    seed.assets = seed.assets.filter(a => a.scope !== 'genel'); seed.folders.genel = [];
    PROJ.p.fener = seed; PROJ.order = ['fener']; PROJ.meta.fener = { t: Date.now() - 36e5 }; PROJ.cur = 'fener';
  }
  attachProj(PROJ.cur && PROJ.p[PROJ.cur] ? PROJ.cur : PROJ.order[0]);
  if (S.scenes.s1 && S.scenes.s1.blocks.some(b => b.id === 'b3')) U.sel = { k: 'block', id: 'b3' };
}
function openProject(id) { if (id !== PROJ.cur || S.__ghost) attachProj(id); PROJ.meta[id] = { ...(PROJ.meta[id] || {}), t: Date.now() }; persist(); go('yaz'); }
function addProject(p, open = true) { const id = nid('p'); PROJ.p[id] = migrate(p); PROJ.order.unshift(id); PROJ.meta[id] = { t: Date.now() }; if (open) openProject(id); else persist(); return id; }
function uniqName(n) { const names = new Set(PROJ.order.map(id => PROJ.p[id]?.project.name)); if (!names.has(n)) return n; let i = 2; while (names.has(`${n} ${i}`)) i++; return `${n} ${i}`; }
const projOf = id => id === PROJ.cur ? S : PROJ.p[id];

/* dosyalar: resimleri sıkıştırıp veri adresine çevirir, böylece kayıtla birlikte saklanır */
function fileUrl(f, max = 1920) {
  return new Promise((res, rej) => {
    const r = new FileReader(); r.onerror = () => rej(r.error);
    r.onload = () => {
      const url = r.result; if (!f.type.startsWith('image/') || f.type === 'image/svg+xml' || f.type === 'image/gif' || f.size < 300e3) return res(url);
      const im = new Image(); im.onerror = () => res(url);
      im.onload = () => { const k = Math.min(1, max / Math.max(im.width, im.height)); const c = document.createElement('canvas'); c.width = Math.round(im.width * k); c.height = Math.round(im.height * k); c.getContext('2d').drawImage(im, 0, 0, c.width, c.height); res(c.toDataURL('image/webp', .86)); };
      im.src = url;
    };
    r.readAsDataURL(f);
  });
}
const isFont = f => /\.(ttf|otf|woff2?)$/i.test(f.name);
const FREG = new Set();
function regFonts() {
  (S?.assets || []).filter(a => a.kind === 'font' && a.url && a.fam && !FREG.has(a.fam)).forEach(a => {
    FREG.add(a.fam);
    try { const bin = atob(a.url.split(',')[1]); const buf = new Uint8Array(bin.length); for (let i = 0; i < bin.length; i++) buf[i] = bin.charCodeAt(i);
      new FontFace(a.fam, buf.buffer).load().then(f => { document.fonts.add(f); if (['onizleme', 'ayarlar', 'sahne'].includes(U.view)) render(); }).catch(() => toast(`${a.name} yazı tipi okunamadı`)); } catch (e) { }
  });
}
function pickFiles(accept, multiple, cb) { const i = document.createElement('input'); i.type = 'file'; i.accept = accept; i.multiple = !!multiple; i.onchange = () => i.files.length && cb([...i.files]); i.click(); }
async function addFileAssets(files, scope = 'proje', folder = null) {
  const out = [];
  for (const f of files) {
    const url = await fileUrl(f); const kb = f.size / 1024; const img = f.type.startsWith('image/'); const font = isFont(f);
    const a = { id: nid('a'), name: f.name, kind: img ? 'bg' : font ? 'font' : f.type.startsWith('audio/') && f.size > 900e3 ? 'music' : 'sound', url, scope, folder,
      meta: img ? 'Resim' : font ? 'Yazı tipi' : 'Ses', size: (kb > 1024 ? (kb / 1024).toFixed(1).replace('.', ',') + ' MB' : Math.round(kb) + ' KB') + ', ' + (f.name.split('.').pop() || '').toUpperCase(), tags: [] };
    if (font) a.fam = f.name.replace(/\.[^.]+$/, '');
    out.push(a);
  }
  return out;
}
function downloadText(name, text) {
  try { const a = document.createElement('a'); a.href = URL.createObjectURL(new Blob([text], { type: 'application/json' })); a.download = name; document.body.append(a); a.click(); setTimeout(() => { URL.revokeObjectURL(a.href); a.remove(); }, 1500); return true; } catch (e) { return false; }
}
const slugName = n => (n || 'proje').toLocaleLowerCase('tr').replace(/[^a-z0-9çğıöşü]+/g, '-').replace(/^-|-$/g, '') || 'proje';
function exportJson(id) { const p = projOf(id); return JSON.stringify({ rowl: 1, proje: stripP(p) }, null, 1); }
function importFile(f) {
  const r = new FileReader();
  r.onload = () => { try { const d = JSON.parse(r.result); const p = d.proje || d; if (!p.scenes || !p.chapters) throw 0; p.project ||= { name: f.name.replace(/\..*$/, '') }; p.project.name = uniqName(p.project.name); addProject(p); toast(`${p.project.name} açıldı`); } catch (e) { toast('Bu dosya bir Rowl projesi değil. Rowl\'dan dışa aktarılmış .rowl.json dosyasını seç.'); } };
  r.readAsText(f);
}
const ago = t => { const s = (Date.now() - (t || 0)) / 1000; return s < 60 ? 'Az önce' : s < 3600 ? `${Math.floor(s / 60)} dk önce` : s < 86400 ? `${Math.floor(s / 3600)} sa önce` : `${Math.floor(s / 86400)} gün önce`; };

/* başlangıç ekranı */
V.projeler = app => {
  U.home ||= 'p';
  const mark = `<svg width="26" height="26" viewBox="0 0 26 26" aria-hidden="true"><rect width="26" height="26" rx="7" fill="var(--t1)"/><circle cx="9" cy="12" r="3.6" fill="var(--win)"/><circle cx="17" cy="12" r="3.6" fill="var(--win)"/><circle cx="9.8" cy="11.4" r="1.1" fill="var(--t1)"/><circle cx="17.8" cy="11.4" r="1.1" fill="var(--t1)"/><path d="M11.6 17.2l1.4 1.6 1.4-1.6z" fill="var(--win)"/></svg>`;
  const card = id => { const p = projOf(id); const s = p.scenes[p.start] || Object.values(p.scenes)[0]; const nc = Object.keys(p.characters).length; const [aw, ah] = (p.settings?.aspect || '16:9').split(':').map(Number);
    return `<div class="pcw"><button class="pcard" data-a="openProj" data-p="${id}"><div class="cv">${sceneArt(s, p.assets ? { assets: p.assets.concat(PROJ.genel.assets) } : S)}${ah > aw ? `<span class="pcbadge">${ic('phone', 12)}Dikey</span>` : ''}</div><div style="display:flex;justify-content:space-between;align-items:baseline;gap:12px;padding:0 2px;width:100%"><div style="min-width:0"><div style="font-weight:600;font-size:15px;line-height:20px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${esc(p.project.name)}</div><div style="margin-top:3px;color:var(--t2)">${Object.keys(p.scenes).length} sahne, ${nc ? nc + ' karakter' : 'karakter yok'}</div></div><span class="cap" style="flex:none">${ago(PROJ.meta[id]?.t)}</span></div></button><button class="ib pcmore" data-a="projCard" data-p="${id}" aria-label="${esc(p.project.name)} için seçenekler">${ic('more', 15)}</button></div>`; };
  const tpl = (k, pic) => `<button class="tpl" data-a="tpl" data-t="${k}"><span class="pic">${pic}</span><span><span style="display:block;font-weight:600;font-size:14px">${TPL[k][0]}</span><span style="display:block;margin-top:3px;color:var(--t2);font-size:12.5px;line-height:17px">${TPL[k][1]}</span></span></button>`;
  const list = [...PROJ.order].sort((a, b) => (PROJ.meta[b]?.t || 0) - (PROJ.meta[a]?.t || 0));
  const main = U.home === 'o' ? `<div><h1>Örnekler</h1><p style="margin:4px 0 0;color:var(--t2);font-size:14px">Bir örneğin kopyasını aç, incele, boz, yeniden kur. Asıl örnek değişmez.</p></div>
      <div class="cards" style="margin-top:28px"><div class="pcw"><button class="pcard" data-a="sample"><div class="cv">${ART.scene('cliff')}</div><div style="padding:0 2px"><div style="font-weight:600;font-size:15px;line-height:20px">Fener Kulesi</div><div style="margin-top:3px;color:var(--t2);line-height:19px">7 sahne, iki karakter. Seçimler, değişkenler, koşullu satırlar, ifadeler ve animasyonlar.</div></div></button></div></div>`
    : `<div style="display:flex;align-items:center;justify-content:space-between;gap:16px;flex-wrap:wrap"><div><h1>Projeler</h1><p style="margin:4px 0 0;color:var(--t2);font-size:14px">Kaldığın yerden devam et ya da yeni bir hikâyeye başla.</p></div>
      <div style="display:flex;gap:8px;align-items:center"><button class="b sec" style="height:32px" data-a="projImport">${ic('folder', 14)}Dosyadan aç</button><button class="b pri" style="height:32px" data-a="tpl" data-t="bos">${ic('plus', 14, 'currentColor', 1.8)}Yeni proje</button></div></div>
      ${list.length ? `<h2 style="margin:32px 0 14px;font-size:15px;font-weight:600">Son açılanlar</h2><div class="cards">${list.map(card).join('')}</div>` : `<div class="empty" style="margin-top:32px"><div style="font-weight:600;font-size:15px">Henüz proje yok</div><div class="cap" style="margin-top:4px">Aşağıdaki şablonlardan biriyle ya da boş bir projeyle başla.</div></div>`}
      <h2 style="margin:32px 0 14px;font-size:15px;font-weight:600">Yeni bir şeyle başla</h2>
      <div class="tpls">${tpl('bos', ic('plus', 20, 'var(--t2)'))}${tpl('gorsel', ic('image', 22, 'var(--acc)'))}${tpl('yazi', ic('book', 22, 'var(--t2)'))}${tpl('dikey', ic('phone', 22, 'var(--t2)'))}</div>
      <p class="cap" style="margin-top:36px">Bu bir tasarım prototipi. Projeler bu tarayıcıda saklanır; başka cihaza taşımak için proje menüsünden dışa aktar.</p>`;
  app.innerHTML = `<div class="home"><aside><div style="display:flex;align-items:center;gap:10px;padding:2px 8px 22px">${mark}<span style="font-weight:600;font-size:16px">Rowl</span></div>
    <button class="nav ${U.home === 'p' ? 'on' : ''}" data-a="home" data-h="p">${ic('folder', 16)}Projeler</button><button class="nav ${U.home === 'o' ? 'on' : ''}" data-a="home" data-h="o">${ic('book', 16)}Örnekler</button><button class="nav" data-a="openAssets">${ic('grid', 16)}Varlık kitaplığı</button>
    <div style="margin-top:auto"><button class="nav" data-a="theme">${ic('eye', 16)}Tema</button></div></aside>
    <main class="isl">${main}</main></div>`;
};
A.home = el => { U.home = el.dataset.h; render(); };
A.openProj = el => openProject(el.dataset.p);
A.tpl = el => { const k = el.dataset.t; const p = tplMake(k, blankProject(uniqName(k === 'bos' ? 'Yeni proje' : TPL[k][0]))); addProject(p); toast(`${p.project.name} oluşturuldu. Adını üstteki proje menüsünden değiştirebilirsin.`); };
A.sample = () => { const seed = JSON.parse(JSON.stringify(SEED)); seed.assets = seed.assets.filter(a => a.scope !== 'genel'); seed.folders.genel = []; seed.project.name = uniqName('Fener Kulesi'); addProject(seed); };
A.projImport = () => pickFiles('.json,application/json', false, fs => importFile(fs[0]));
A.projCard = (el, e) => {
  e.stopPropagation(); const id = el.dataset.p; const p = projOf(id);
  menu(el, [{ label: 'Aç', icon: 'edit', run: () => openProject(id) }, { label: 'Yeniden adlandır', icon: 'edit', run: () => { const t = el.closest('.pcw').querySelector('.pcard div div div'); renameInline(t, p.project.name, v => { p.project.name = v; persist(); render(); }); } },
    { label: 'Çoğalt', icon: 'plus', run: () => { const c = JSON.parse(JSON.stringify(stripP(p))); c.project.name = uniqName(p.project.name + ' kopyası'); addProject(c, false); render(); toast(`${c.project.name} oluşturuldu`); } },
    { label: 'Dışa aktar', icon: 'down', run: () => { downloadText(slugName(p.project.name) + '.rowl.json', exportJson(id)) ? toast('Proje dosyası indirildi') : toast('İndirme bu sayfada engellendi; Proje ayarları, Dışa aktar sekmesinden kopyalayabilirsin'); } }, '-',
    { label: 'Sil', icon: 'close', danger: true, run: async () => {
      if (!(await confirmDlg({ title: `${p.project.name} silinsin mi?`, body: `${Object.keys(p.scenes).length} sahne ve projeye özel varlıklar silinir. Genel koleksiyon kalır.\nBu tarayıcıdan geri getirilemez; önce dışa aktarabilirsin.`, ok: 'Projeyi sil', danger: true }))) return;
      PROJ.order = PROJ.order.filter(x => x !== id); delete PROJ.p[id]; delete PROJ.meta[id]; if (PROJ.cur === id) attachProj(PROJ.order[0]); persist(); render(); toast(`${p.project.name} silindi`); } }]);
};
