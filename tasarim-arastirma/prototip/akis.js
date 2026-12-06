/* Akış kipi: sahneler arası yollar; sürükle, kaydır, yakınlaştır. */
const NODE_W = 250;
function nodeH(sid) { const s = S.scenes[sid]; const ch = s.blocks.find(b => b.t === 'choice'); return 74 + (ch ? ch.options.length * 36 : 0) + 30; }
function portY(sid, i) { const s = S.scenes[sid]; const ch = s.blocks.find(b => b.t === 'choice'); if (i < 0 || !ch) return 18; return 74 + i * 36 + 18; }
function nodeHtml(sid) {
  const s = S.scenes[sid]; const r = reach(); const lost = !r.has(sid); const on = U.scene === sid;
  const ch = s.blocks.find(b => b.t === 'choice'); const jp = s.blocks.find(b => b.t === 'jump');
  const first = s.blocks.find(b => b.t === 'line' || b.t === 'narr');
  const lines = s.blocks.filter(b => b.t === 'line' || b.t === 'narr').length;
  return `<div class="node ${on ? 'on' : ''} ${lost ? 'lost' : ''}" data-n="${sid}" style="left:${s.x}px;top:${s.y}px">
    ${sid === S.start ? `<div class="start">${ic('flag', 11)}Başlangıç</div>` : ''}
    <div class="in"></div>
    <div class="hd"><div class="nk">${lost ? `<span style="color:var(--warn);display:inline-flex;align-items:center;gap:5px">${ic('warn', 12)}Hiçbir yol gelmiyor</span>` : `${ic('image', 12)}${esc(S.chapters.find(c => c.scenes.includes(sid))?.name || '')}`}</div><div class="tt">${esc(s.title)}</div><div class="bd">${esc(first?.text || 'Boş sahne')}</div></div>
    ${ch ? ch.options.map((o, i) => `<div class="opt">${ic('choice', 12, 'var(--t3)')}<span style="margin-left:7px;flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${esc(o.text || 'Seçenek')}</span><span class="port ${o.to ? 'on' : ''}" ${o.to ? '' : 'data-tip="Bağlanmadı"'}></span></div>`).join('') : ''}
    <div class="ft"><span class="num">${lines} satır</span>${jp ? `<span style="display:inline-flex;align-items:center;gap:5px">${ic('jump', 12)}${esc(S.scenes[jp.to]?.title || 'Seçilmedi')}</span>` : ch ? `<span>${ch.options.length} seçenek</span>` : `<span>Son</span>`}</div>
    ${jp ? `<span class="port ${jp.to ? 'on' : ''}" style="top:auto;bottom:10px"></span>` : ''}
  </div>`;
}
function portXY(sid, i) {
  const s = S.scenes[sid]; const el = document.querySelector(`.node[data-n="${sid}"]`);
  if (!el) return [s.x + NODE_W, s.y + (i < 0 ? nodeH(sid) - 15 : portY(sid, i))];
  if (i < 0) { const p = el.querySelector(':scope > .port'); return [s.x + el.offsetWidth, s.y + (p ? p.offsetTop + 5 : el.offsetHeight - 15)]; }
  const o = el.querySelectorAll('.opt')[i]; return [s.x + el.offsetWidth, s.y + (o ? o.offsetTop + o.offsetHeight / 2 : portY(sid, i))];
}
function inXY(sid) { const s = S.scenes[sid]; const el = document.querySelector(`.node[data-n="${sid}"] .in`); return [s.x, s.y + (el ? el.offsetTop + 5 : 21)]; }
function wiresSvg() {
  return edges().filter(e => S.scenes[e.from] && S.scenes[e.to]).map(e => {
    const [x1, y1] = portXY(e.from, e.i), [x2, y2] = inXY(e.to);
    const dx = Math.max(60, Math.abs(x2 - x1) * 0.5), back = x2 < x1 + 20;
    const d = back ? `M${x1} ${y1}C${x1 + 80} ${y1} ${x2 - 80} ${y2} ${x2} ${y2}` : `M${x1} ${y1}C${x1 + dx} ${y1} ${x2 - dx} ${y2} ${x2} ${y2}`;
    const hot = e.from === U.scene || e.to === U.scene;
    return `<path d="${d}" stroke="${hot ? 'var(--acc)' : 'var(--t4)'}" stroke-width="${hot ? 1.8 : 1.4}" fill="none" ${e.i < 0 ? 'stroke-dasharray="5 4"' : ''}/><circle cx="${x2}" cy="${y2}" r="2.5" fill="${hot ? 'var(--acc)' : 'var(--t4)'}"/>`;
  }).join('');
}
function akisInsp() {
  const s = scene(); const inc = edges().filter(e => e.to === U.scene), out = edges().filter(e => e.from === U.scene);
  const lost = !reach().has(U.scene);
  const li = (e, dir) => { const id = dir ? e.to : e.from; return `<button class="row" style="padding-left:8px" data-a="pickNode" data-s="${id}">${ic(dir ? 'jump' : 'back', 13, 'var(--t3)')}<span style="flex:1">${esc(S.scenes[id]?.title)}</span>${e.label ? `<span class="cap" style="max-width:120px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${esc(e.label)}</span>` : ''}</button>`; };
  return `<div class="insp"><div><h3>${esc(s.title)}</h3><div class="cap" style="margin-top:2px">${s.blocks.length} blok</div></div>
    ${lost ? `<div style="padding:10px 12px;border-radius:8px;background:var(--warn-soft);color:var(--warn);display:flex;gap:8px;line-height:18px">${ic('warn', 14)}<span>Oyuncu bu sahneye hiç gelmez. Bir seçimin hedefini buraya bağla ya da sil.</span></div>` : ''}
    <div><span class="lab">Buraya gelen yollar</span>${inc.length ? inc.map(e => li(e, 0)).join('') : `<div class="cap">${U.scene === S.start ? 'Oyun bu sahneyle başlar.' : 'Yok'}</div>`}</div>
    <div><span class="lab">Buradan giden yollar</span>${out.length ? out.map(e => li(e, 1)).join('') : '<div class="cap">Yok. Hikâye burada biter.</div>'}</div>
    <div style="margin-top:auto;display:flex;gap:8px;flex-wrap:wrap"><button class="b sec" data-a="openYaz">${ic('edit', 13)}Yaz kipinde aç</button><button class="b sec" data-a="delScene" style="color:var(--err)">Sil</button></div></div>`;
}
V.akis = app => {
  const ids = S.chapters.flatMap(c => c.scenes).filter(id => S.scenes[id]);
  const mid = `<div class="canvtop"><div class="crumb">${ic('branch', 14)}<b>${esc(S.project.name)}</b><span class="cap">${ids.length} sahne, ${edges().length} yol</span></div><span class="cap hide-sm" style="margin-left:auto;margin-right:12px">Sürükle: kaydır. Tekerlek: yakınlaştır. Çift tıkla: yaz.</span><div style="display:flex;gap:6px"><button class="b sec" data-a="newScene">${ic('plus', 13)}Sahne</button><button class="ib" data-a="fitView" data-tip="Hepsini sığdır">${ic('fit', 15)}</button></div></div>
    <div class="canvas" id="cv"><div class="world" id="world" style="transform:translate(${U.pan.x}px,${U.pan.y}px) scale(${U.zoom})"><svg class="wires" id="wires" width="1" height="1">${wiresSvg()}</svg>${ids.map(nodeHtml).join('')}</div>
    <div class="zoom"><button class="ib" data-a="zoomBy" data-d="-1" aria-label="Uzaklaş">−</button><span class="num" style="width:44px;text-align:center;font-size:12px;color:var(--t2)">${Math.round(U.zoom * 100)}%</span><button class="ib" data-a="zoomBy" data-d="1" aria-label="Yakınlaş">${ic('plus', 13)}</button></div></div>`;
  app.innerHTML = shell('akis', mid, akisInsp());
  $('#wires').innerHTML = wiresSvg();
  document.fonts?.ready.then(() => { const w = $('#wires'); if (w && U.view === 'akis') w.innerHTML = wiresSvg(); });
  bindCanvas();
  if (!U.fitted) { U.fitted = true; A.homeView(); }
};
function applyView() { const w = $('#world'); if (w) w.style.transform = `translate(${U.pan.x}px,${U.pan.y}px) scale(${U.zoom})`; const z = $('.zoom .num'); if (z) z.textContent = Math.round(U.zoom * 100) + '%'; }
function bindCanvas() {
  const cv = $('#cv'); if (!cv) return;
  let drag = null;
  cv.addEventListener('pointerdown', e => {
    if (e.button !== 0 || e.target.closest('.zoom,button')) return;
    const n = e.target.closest('.node');
    if (n) {
      const sid = n.dataset.n; const s = S.scenes[sid];
      if (U.scene !== sid) { U.scene = sid; U.sel = { k: 'scene', id: sid }; $$('.node.on').forEach(x => x.classList.remove('on')); n.classList.add('on'); $('#wires').innerHTML = wiresSvg(); refreshAkisRight(); }
      drag = { kind: 'node', sid, n, sx: e.clientX, sy: e.clientY, ox: s.x, oy: s.y, moved: false, before: snap() };
    } else drag = { kind: 'pan', sx: e.clientX, sy: e.clientY, ox: U.pan.x, oy: U.pan.y };
    cv.setPointerCapture(e.pointerId); cv.classList.add('drag');
  });
  cv.addEventListener('pointermove', e => {
    if (!drag) return; const dx = e.clientX - drag.sx, dy = e.clientY - drag.sy;
    if (drag.kind === 'pan') { U.pan.x = drag.ox + dx; U.pan.y = drag.oy + dy; applyView(); }
    else { if (Math.abs(dx) + Math.abs(dy) > 3) drag.moved = true; const s = S.scenes[drag.sid]; s.x = Math.round((drag.ox + dx / U.zoom) / 10) * 10; s.y = Math.round((drag.oy + dy / U.zoom) / 10) * 10; drag.n.style.left = s.x + 'px'; drag.n.style.top = s.y + 'px'; $('#wires').innerHTML = wiresSvg(); }
  });
  const end = () => { if (drag && drag.kind === 'node' && drag.moved) { H.past.push(drag.before); H.fut = []; savedSoon(); const u = $('[data-a=undo]'); if (u) u.disabled = false; } drag = null; cv.classList.remove('drag'); };
  cv.addEventListener('pointerup', end); cv.addEventListener('pointercancel', end);
  cv.addEventListener('dblclick', e => { const n = e.target.closest('.node'); if (n) { U.scene = n.dataset.n; const l = lastLine(U.scene); U.sel = l ? { k: 'block', id: l.id } : { k: 'scene', id: U.scene }; go('yaz'); } });
  cv.addEventListener('wheel', e => { e.preventDefault(); const r = cv.getBoundingClientRect(); const mx = e.clientX - r.left, my = e.clientY - r.top; const z0 = U.zoom; const z = Math.min(1.6, Math.max(.4, z0 * (e.deltaY < 0 ? 1.1 : 1 / 1.1))); U.pan.x = mx - (mx - U.pan.x) * z / z0; U.pan.y = my - (my - U.pan.y) * z / z0; U.zoom = z; applyView(); }, { passive: false });
}
function refreshAkisRight() { const r = $('.right'); if (!r) return; const t = document.createElement('div'); t.innerHTML = `<div class="right">${previewCard()}<section class="isl" style="flex:1;min-height:0;display:flex;flex-direction:column">${akisInsp()}</section></div>`; r.replaceWith(t.firstChild); $$('#tree .row').forEach(x => x.classList.toggle('on', x.dataset.s === U.scene)); }
A.pickNode = el => { U.scene = el.dataset.s; U.sel = { k: 'scene', id: U.scene }; render(); };
A.openYaz = () => { const l = lastLine(U.scene); U.sel = l ? { k: 'block', id: l.id } : { k: 'scene', id: U.scene }; go('yaz'); };
A.zoomBy = el => { const cv = $('#cv'); const r = cv.getBoundingClientRect(); const mx = r.width / 2, my = r.height / 2; const z0 = U.zoom; const z = Math.min(1.6, Math.max(.4, z0 * (+el.dataset.d > 0 ? 1.2 : 1 / 1.2))); U.pan.x = mx - (mx - U.pan.x) * z / z0; U.pan.y = my - (my - U.pan.y) * z / z0; U.zoom = z; applyView(); };
A.homeView = () => { const cv = $('#cv'); const r = cv.getBoundingClientRect(); const ids = Object.keys(S.scenes); const x0 = Math.min(...ids.map(i => S.scenes[i].x)), y0 = Math.min(...ids.map(i => S.scenes[i].y)), y1 = Math.max(...ids.map(i => S.scenes[i].y + nodeH(i))); U.zoom = .8; U.pan.x = 40 - x0 * U.zoom; U.pan.y = Math.max(40, (r.height - (y1 - y0) * U.zoom) / 2) - y0 * U.zoom; applyView(); };
A.fitView = () => { const cv = $('#cv'); const r = cv.getBoundingClientRect(); const ids = Object.keys(S.scenes); const xs = ids.map(i => S.scenes[i].x), ys = ids.map(i => S.scenes[i].y); const x0 = Math.min(...xs) - 30, y0 = Math.min(...ys) - 40, x1 = Math.max(...xs) + NODE_W + 30, y1 = Math.max(...ys.map((y, k) => y + nodeH(ids[k]))) + 30; const z = Math.min(1.2, Math.max(.4, Math.min(r.width / (x1 - x0), r.height / (y1 - y0)))); U.zoom = z; U.pan.x = (r.width - (x1 - x0) * z) / 2 - x0 * z; U.pan.y = (r.height - (y1 - y0) * z) / 2 - y0 * z; applyView(); };
