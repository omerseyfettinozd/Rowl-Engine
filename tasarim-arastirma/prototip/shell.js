/* Editör kabuğu: üst çubuk, sol liste, sağ önizleme + denetçi, başlangıç ekranı, komut paleti. */
function topbar(mode) {
  const seg = ['yaz', 'akis', 'sahne'].map((m, i) => `<button class="${mode === m ? 'on' : ''}" data-a="mode" data-m="${m}" data-tip="${['Yaz', 'Akış', 'Sahne'][i]}|${i + 1}">${['Yaz', 'Akış', 'Sahne'][i]}</button>`).join('');
  return `<header class="top">
    <div class="l"><button class="proj" data-a="projMenu">${esc(S.project.name)}${ic('down', 12, 'var(--t3)')}</button><span class="vr hide-sm"></span>
      <button class="ib hide-sm" data-a="undo" data-tip="Geri al|Ctrl Z" ${H.past.length ? '' : 'disabled'}>${ic('undo', 15)}</button>
      <button class="ib hide-sm" data-a="redo" data-tip="Yinele|Ctrl Shift Z" ${H.fut.length ? '' : 'disabled'} style="transform:scaleX(-1)">${ic('undo', 15)}</button></div>
    <div class="c seg" role="tablist" aria-label="Kip">${seg}</div>
    <div class="r"><span class="saved" id="saved">${U.dirty ? 'Kaydediliyor' : 'Kaydedildi'}</span>
      <button class="ib hide-sm" data-a="palette" data-tip="Her şeyi bul|Ctrl K">${ic('search', 15)}</button>
      <button class="b pri" data-a="play" data-tip="Bu sahneden oyna|P">${ic('play', 12)}<span class="hide-sm">Oyna</span></button>
      <button class="ib" data-a="moreMenu" aria-label="Diğer">${ic('more', 16)}</button></div>
  </header>`;
}
A.mode = el => go(el.dataset.m);
A.play = () => { U.back = U.view; OY.reset(U.scene); go('onizleme'); };
A.palette = () => openPalette();
A.projMenu = el => menu(el, [{ head: S.project.name }, { label: 'Projeler', icon: 'folder', run: () => go('projeler') }, { label: 'Varlıklar', icon: 'grid', run: A.openAssets }, { label: 'Karakterler', icon: 'person', run: () => { U.back = U.view; go('karakter'); } }, '-', { label: 'Proje ayarları', icon: 'settings', disabled: true }]);
A.moreMenu = el => menu(el, [{ label: 'Her şeyi bul', icon: 'search', k: 'Ctrl K', run: openPalette }, { label: 'Varlık kitaplığı', icon: 'grid', run: () => A.openAssets() }, { label: 'Karakterler', icon: 'person', run: () => { U.back = U.view; go('karakter'); } }, '-', { label: document.documentElement.dataset.theme === 'light' ? 'Koyu temaya geç' : 'Açık temaya geç', icon: 'eye', run: A.theme }, { label: 'Kısayollar', icon: 'grid', run: showKeys }]);
function showKeys() { confirmDlg({ title: 'Kısayollar', body: '1, 2, 3: kipler. P: oyna. Ctrl K: her şeyi bul. Ctrl Z / Ctrl Shift Z: geri al, yinele. Yaz kipinde boş satıra / yaz: blok ekle. Akış kipinde sürükle: kaydır, tekerlek: yakınlaştır. Önizlemede boşluk ya da tıklama: ilerle. Esc: geri dön.', ok: 'Anladım' }); }

function leftPanel(mode) {
  if (mode === 'sahne') return `<aside class="isl left"><div class="seg tabs2"><button class="${U.leftS === 'nesneler' ? 'on' : ''}" data-a="leftTabS" data-t="nesneler">Nesneler</button><button class="${U.leftS === 'sahneler' ? 'on' : ''}" data-a="leftTabS" data-t="sahneler">Sahneler</button></div>${U.leftS === 'nesneler' ? `<div class="cap" style="padding:2px 14px 6px">${esc(scene().title)} sahnesinde</div>${objTree()}<div class="leftfoot"><button class="b sec" style="width:100%" data-a="objAdd">${ic('plus', 13)}Nesne ekle</button></div>` : leftPanel('').replace(/^<aside class="isl left">[\s\S]*?<\/div>/, '').replace(/<\/aside>$/, '')}</aside>`;
  const r = reach();
  const tab = `<div class="seg tabs2"><button class="${U.left === 'sahneler' ? 'on' : ''}" data-a="leftTab" data-t="sahneler">Sahneler</button><button class="${U.left === 'karakterler' ? 'on' : ''}" data-a="leftTab" data-t="karakterler">Karakterler</button></div>`;
  let body;
  if (U.left === 'sahneler') {
    body = S.chapters.map(c => `<button class="grp" data-a="toggleCh" data-c="${c.id}">${ic(U.open[c.id] ? 'down' : 'chev', 12, 'var(--t3)')}${esc(c.name)}<span class="n num">${c.scenes.length}</span></button>` +
      (U.open[c.id] ? c.scenes.filter(s => S.scenes[s]).map(sid => { const s = S.scenes[sid]; const lost = !r.has(sid); return `<button class="row ${U.scene === sid ? 'on' : ''}" data-a="pickScene" data-s="${sid}" data-tip="${lost ? 'Hiçbir yol buraya gelmiyor' : ''}">${ic('image', 13, 'var(--t3)')}<span style="flex:1">${esc(s.title)}</span>${sid === S.start ? `<span data-tip="Başlangıç" style="color:var(--acc)">${ic('flag', 12)}</span>` : ''}${lost ? `<span class="warn">${ic('warn', 12)}</span>` : ''}</button>`; }).join('') : '')).join('');
  } else {
    body = Object.entries(S.characters).map(([id, c]) => `<button class="row" style="padding-left:8px;min-height:44px" data-a="openChar" data-c="${id}"><span style="width:28px;height:28px;border-radius:14px;overflow:hidden;background:var(--rai);display:flex;align-items:center;justify-content:center;color:var(--t3)">${c.missing ? ic('person', 14) : exprArt(id, c.exprs[0]?.id, '', { bg: true })}</span><span style="display:flex;flex-direction:column;flex:1"><span>${esc(c.name)}</span><span class="sub ${c.missing ? 'warn' : ''}">${c.missing ? '1 dosya eksik' : esc(c.role)}</span></span></button>`).join('');
  }
  return `<aside class="isl left">${tab}<div class="search">${ic('search', 13)}<input placeholder="Sahne ya da karakter ara" data-a="noop" oninput="filterTree(this.value)" aria-label="Ara"><span class="kbd">Ctrl K</span></div><div class="tree" id="tree">${body}</div><div class="leftfoot"><button class="b sec" style="width:100%" data-a="newScene">${ic('plus', 13)}Yeni sahne</button></div></aside>`;
}
function filterTree(q) { q = q.toLocaleLowerCase('tr'); $$('#tree .row').forEach(r => r.style.display = r.textContent.toLocaleLowerCase('tr').includes(q) ? '' : 'none'); }
A.leftTab = el => { U.left = el.dataset.t; render(); };
A.toggleCh = el => { U.open[el.dataset.c] = !U.open[el.dataset.c]; render(); };
A.pickScene = el => { U.scene = el.dataset.s; const l = lastLine(U.scene); U.sel = l ? { k: 'block', id: l.id } : { k: 'scene', id: U.scene }; render(); };
A.openChar = el => { U.char = el.dataset.c; U.back = U.view; go('karakter'); };
A.newScene = () => { const id = nid('s'); mut('Yeni sahne', () => { S.scenes[id] = { title: 'Yeni sahne', bg: 'cliff', x: 200 + Math.random() * 300, y: 500, blocks: [{ id: nid('b'), t: 'narr', text: '' }] }; S.chapters[0].scenes.push(id); U.scene = id; U.sel = { k: 'scene', id }; }); toast('Yeni sahne eklendi. Bir seçimden buraya bağla.'); };

function previewCard() {
  const s = scene(); const l = curLine(); const ch = l && S.characters[l.who];
  return `<section class="isl" style="padding:0 8px 8px"><div style="height:40px;display:flex;align-items:center;justify-content:space-between;padding-left:6px"><span style="font-weight:500">Önizleme</span><button class="ib" data-a="play" data-tip="Buradan oyna">${ic('play', 12)}</button></div>
    <div class="pv">${sceneArt(s)}${l ? `<div style="position:absolute;bottom:0;left:${POSX[l.pos] || 50}%;width:26%;transform:translateX(-50%)">${animHtml(l.who, l.face)}</div>` : ''}<div class="pvbox">${l ? `<b>${esc(ch?.name || '')}</b><br>${esc(l.text)}` : esc(s.blocks[0]?.text || '')}</div></div></section>`;
}

function shell(mode, midHtml, inspHtml) {
  return topbar(mode) + `<div class="work">${leftPanel(mode)}<main class="isl mid" id="mid">${midHtml}</main><div class="right">${mode === 'sahne' ? '' : previewCard()}<section class="isl" style="flex:1;min-height:0;display:flex;flex-direction:column">${inspHtml}</section></div></div>${statusbar()}${knav(mode)}`;
}
function statusbar() { const lost = Object.keys(S.scenes).filter(s => !reach().has(s) && S.chapters.some(c => c.scenes.includes(s))); return `<div class="statusbar"><span>${lost.length ? `<span style="color:var(--warn);display:inline-flex;align-items:center;gap:6px">${ic('warn', 12)}${lost.length} sahneye ulaşılamıyor</span> <a href="#akis" style="margin-left:6px">Akışta göster</a>` : `<span style="display:inline-flex;align-items:center;gap:6px">${ic('check', 12, 'var(--ok)')}Sorun yok</span>`}</span><span class="num">${S.chapters.find(c => c.scenes.includes(U.scene))?.name || ''} bölümü, ${Object.keys(S.scenes).length} sahne</span></div>`; }
function knav(mode) { const it = [['yaz', 'Yaz', '<path d="M3 4h10M3 8h10M3 12h6"/>'], ['akis', 'Akış', ICONS.branch], ['sahne', 'Sahne', ICONS.image]]; return `<nav class="knav" aria-label="Kip">${it.map(([m, n, p]) => `<button class="${mode === m ? 'on' : ''}" data-a="mode" data-m="${m}"><span><svg width="20" height="20" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round">${p}</svg></span>${n}</button>`).join('')}</nav>`; }

/* başlangıç */
V.projeler = app => {
  const card = (id, title, meta, when, art) => `<button class="pcard" data-a="openProj" data-p="${id}"><div class="cv">${ART.scene(art)}</div><div style="display:flex;justify-content:space-between;align-items:baseline;gap:12px;padding:0 2px;width:100%"><div><div style="font-weight:600;font-size:15px;line-height:20px">${esc(title)}</div><div style="margin-top:3px;color:var(--t2)">${esc(meta)}</div></div><span class="cap">${esc(when)}</span></div></button>`;
  const tpl = (t, d, pic) => `<button class="tpl" data-a="tpl" data-t="${esc(t)}"><span class="pic">${pic}</span><span><span style="display:block;font-weight:600;font-size:14px">${esc(t)}</span><span style="display:block;margin-top:3px;color:var(--t2);font-size:12.5px;line-height:17px">${esc(d)}</span></span></button>`;
  const mark = `<svg width="26" height="26" viewBox="0 0 26 26" aria-hidden="true"><rect width="26" height="26" rx="7" fill="var(--t1)"/><circle cx="9" cy="12" r="3.6" fill="var(--win)"/><circle cx="17" cy="12" r="3.6" fill="var(--win)"/><circle cx="9.8" cy="11.4" r="1.1" fill="var(--t1)"/><circle cx="17.8" cy="11.4" r="1.1" fill="var(--t1)"/><path d="M11.6 17.2l1.4 1.6 1.4-1.6z" fill="var(--win)"/></svg>`;
  app.innerHTML = `<div class="home"><aside><div style="display:flex;align-items:center;gap:10px;padding:2px 8px 22px">${mark}<span style="font-weight:600;font-size:16px">Rowl</span></div>
    <button class="nav on">${ic('folder', 16)}Projeler</button><button class="nav" data-a="soon" data-w="Örnekler">${ic('book', 16)}Örnekler</button><button class="nav" data-a="openAssets">${ic('grid', 16)}Varlık kitaplığı</button>
    <div style="margin-top:auto"><button class="nav" data-a="theme">${ic('eye', 16)}Tema</button></div></aside>
    <main class="isl"><div style="display:flex;align-items:center;justify-content:space-between;gap:16px;flex-wrap:wrap"><div><h1>Projeler</h1><p style="margin:4px 0 0;color:var(--t2);font-size:14px">Kaldığın yerden devam et ya da yeni bir hikâyeye başla.</p></div>
      <div style="display:flex;gap:8px;align-items:center"><button class="search hide-sm" style="margin:0;width:220px" data-a="palette">${ic('search', 13)}<span style="flex:1;text-align:left">Projelerde ara</span><span class="kbd">Ctrl K</span></button><button class="b pri" style="height:32px" data-a="tpl" data-t="Boş hikâye">${ic('plus', 14, 'currentColor', 1.8)}Yeni proje</button></div></div>
      <h2 style="margin:32px 0 14px;font-size:15px;font-weight:600">Son açılanlar</h2>
      <div class="cards">${card('fener', 'Fener Kulesi', `${Object.keys(S.scenes).length} sahne, 2 karakter`, 'Az önce', 'cliff')}${card('kasaba', 'Kıyı Kasabası', '11 sahne, 5 karakter', 'Dün', 'town')}${card('vadi', 'Sisli Vadi', '2 sahne, taslak', '3 gün önce', 'hills')}</div>
      <h2 style="margin:32px 0 14px;font-size:15px;font-weight:600">Yeni bir şeyle başla</h2>
      <div class="tpls">${tpl('Boş hikâye', 'Yalnız bir başlangıç sahnesi.', ic('plus', 20, 'var(--t2)'))}${tpl('Görsel roman', 'Arka plan, karakter ve konuşma kutusu hazır.', ic('image', 22, 'var(--acc)'))}${tpl('Yazı oyunu', 'Yalnız metin ve seçimler.', ic('choice', 22, 'var(--t2)'))}${tpl('Dikey telefon', 'Ekran telefona göre dikey.', ic('phone', 22, 'var(--t2)'))}</div>
      <p class="cap" style="margin-top:36px">Bu bir tasarım prototipi. Örnek içerik uydurmadır; yaptığın değişiklikler yalnız bu sekmede kalır.</p>
    </main></div>`;
};
A.openProj = el => { if (el.dataset.p !== 'fener') { toast('Prototipte yalnız Fener Kulesi açılır'); return; } go('yaz'); };
A.tpl = el => toast(`"${el.dataset.t}" şablonu prototipte açılmıyor; Fener Kulesi'ni dene`);
A.soon = el => toast(`${el.dataset.w} bu prototipte henüz yok`);
A.openAssets = () => { U.back = U.view; U.ascope = U.view === 'projeler' ? 'genel' : 'proje'; U.afolder = null; go('varliklar'); };

/* komut paleti */
function openPalette() {
  if ($('.scrim')) return; closeMenu();
  const items = [];
  Object.entries(S.scenes).forEach(([id, s]) => items.push({ g: 'Sahneler', icon: 'image', label: s.title, sub: S.chapters.find(c => c.scenes.includes(id))?.name || '', run: () => { U.scene = id; U.sel = { k: 'scene', id }; go(['yaz', 'akis', 'sahne'].includes(U.view) ? U.view : 'yaz'); render(); } }));
  Object.entries(S.characters).forEach(([id, c]) => items.push({ g: 'Karakterler', icon: 'person', label: c.name, sub: c.role, run: () => { U.char = id; U.back = U.view; go('karakter'); } }));
  S.assets.forEach(a => items.push({ g: 'Varlıklar', icon: { bg: 'image', char: 'person', anim: 'speed', music: 'music', sound: 'sound', font: 'book' }[a.kind], label: a.name, sub: a.meta, run: () => { U.asset = a.id; U.ascope = a.scope; U.afolder = null; U.back = U.view; go('varliklar'); } }));
  [['Bu sahneden oyna', 'play', A.play], ['Yeni sahne', 'plus', A.newScene], ['Yaz kipi', 'choice', () => go('yaz')], ['Akış kipi', 'branch', () => go('akis')], ['Sahne kipi', 'image', () => go('sahne')], ['Temayı değiştir', 'eye', A.theme], ['Kısayolları göster', 'grid', showKeys], ['Projelere dön', 'folder', () => go('projeler')]].forEach(([l, i, r]) => items.push({ g: 'Eylemler', icon: i, label: l, sub: '', run: r }));
  const w = document.createElement('div'); w.className = 'scrim';
  w.innerHTML = `<div class="fl pal" role="dialog" aria-label="Her şeyi bul"><div class="in">${ic('search', 16, 'var(--t2)')}<input placeholder="Sahne, karakter, varlık ya da eylem" aria-label="Ara"><span class="kbd">Esc</span></div><div class="list"></div><div class="ft"><span><span class="kbd">↑</span> <span class="kbd">↓</span> gez</span><span><span class="kbd">Enter</span> aç</span></div></div>`;
  document.body.append(w);
  const inp = $('input', w), list = $('.list', w); let hot = 0, shown = [];
  const hl = (t, q) => { if (!q) return esc(t); const i = t.toLocaleLowerCase('tr').indexOf(q); return i < 0 ? esc(t) : esc(t.slice(0, i)) + '<b>' + esc(t.slice(i, i + q.length)) + '</b>' + esc(t.slice(i + q.length)); };
  const draw = () => { const q = inp.value.trim().toLocaleLowerCase('tr'); shown = items.filter(i => !q || i.label.toLocaleLowerCase('tr').includes(q)); hot = Math.min(hot, Math.max(0, shown.length - 1)); let g = ''; list.innerHTML = shown.length ? shown.map((it, i) => (it.g !== g ? `<div class="mhead">${(g = it.g)}</div>` : '') + `<button class="mi ${i === hot ? 'hot' : ''}" data-i="${i}">${ic(it.icon, 14, 'var(--t2)')}<span>${hl(it.label, q)}</span><span class="k">${esc(it.sub)}</span></button>`).join('') : `<div style="padding:28px 12px;text-align:center"><div style="font-weight:500">“${esc(inp.value)}” ile eşleşen bir şey yok</div><div class="cap" style="margin-top:4px">Yazımı kontrol et ya da daha kısa bir sözcük dene.</div></div>`; $('.mi.hot', list)?.scrollIntoView({ block: 'nearest' }); };
  const close = () => { w.remove(); document.removeEventListener('keydown', key, true); };
  const run = i => { const it = shown[i]; close(); it && it.run(); };
  const key = e => { if (e.key === 'Escape') { e.preventDefault(); close(); } else if (e.key === 'ArrowDown') { e.preventDefault(); hot = (hot + 1) % shown.length; draw(); } else if (e.key === 'ArrowUp') { e.preventDefault(); hot = (hot - 1 + shown.length) % shown.length; draw(); } else if (e.key === 'Enter') { e.preventDefault(); run(hot); } };
  document.addEventListener('keydown', key, true); inp.oninput = () => { hot = 0; draw(); };
  w.onclick = e => { if (e.target === w) close(); const b = e.target.closest('[data-i]'); if (b) run(+b.dataset.i); };
  draw(); inp.focus();
}
