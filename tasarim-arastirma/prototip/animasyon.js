/* Animasyon düzenleyici: zaman çizelgesi, kare dizisi ve ana kareler. Karakterde de nesnede de aynı. */
const AE = { f: 0, playing: false, raf: 0, t0: 0, key: null };
function aeOwner() {
  const o = U.animOwner || { k: 'char', id: U.char || 'nuri' };
  if (o.k === 'obj') { const ob = objById(o.id, o.sid); return { name: ob?.name || 'Nesne', anims: ob?.anims || [], obj: ob, sid: o.sid }; }
  const c = S.characters[o.id]; return { name: c.name, anims: c.anims, cid: o.id };
}
const aeClip = () => { const w = aeOwner(); return w.anims.find(a => a.id === U.clip) || w.anims[0]; };
function aePreviewHtml(clip, fr) {
  const w = aeOwner(); const o = clip ? animEval(clip, fr) : { src: '', scale: 100, rot: 0, dx: 0, dy: 0, op: 100 };
  const tf = `translate(${o.dx}%,${o.dy}%) rotate(${o.rot}deg) scale(${o.scale / 100})`;
  if (w.cid) { const e = S.characters[w.cid].exprs[0]?.id; const src = o.src === 'ifade' ? '' : o.src; return `<div style="position:absolute;left:50%;bottom:0;height:96%;aspect-ratio:200/250;transform:translateX(-50%)"><div style="transform-origin:50% 100%;transform:${tf};opacity:${o.op / 100}">${exprArt(w.cid, U.aeExpr || e, src)}</div></div>`; }
  const ob = w.obj; const res = ob?.comps.find(c => c.t === 'resim'), met = ob?.comps.find(c => c.t === 'metin');
  const a = res && S.assets.find(x => x.id === res.asset);
  const inner = met ? `<div style="font-family:Literata,Georgia,serif;font-size:6cqh;color:#E9E4D0;text-align:center">${esc(met.text)}</div>` : a ? `<div style="position:relative;aspect-ratio:16/9;width:100%;border-radius:4px;overflow:hidden">${a.url ? `<img src="${a.url}" alt="" style="width:100%;height:100%;object-fit:cover">` : ART.scene(a.art)}</div>` : `<div class="gizmo" style="position:static;margin:0">${ic('grid', 14)}</div>`;
  return `<div style="position:absolute;left:50%;top:50%;width:40%;transform:translate(-50%,-50%);display:flex;justify-content:center"><div style="transform:${tf};opacity:${o.op / 100};width:100%;display:flex;justify-content:center">${inner}</div></div>`;
}
function laneHtml(tr, clip) {
  const L = clip.len; const ks = [...tr.keys].sort((a, b) => a.f - b.f); const pct = f => Math.min(100, f / L * 100);
  if (tr.t === 'kare') return ks.map((k, i) => { const end = i < ks.length - 1 ? ks[i + 1].f : L; const w = aeOwner(); return `<button class="kcell ${AE.key?.tr === tr.id && AE.key.f === k.f ? 'on' : ''}" data-a="aeKey" data-tr="${tr.id}" data-f="${k.f}" style="left:${pct(k.f)}%;width:calc(${pct(end) - pct(k.f)}% - 2px)" title="${esc(srcName(k.src))}">${w.cid ? `<span class="kth">${exprArt(w.cid, S.characters[w.cid].exprs[0]?.id, k.src === 'ifade' ? '' : k.src)}</span>` : ''}<span class="kn">${esc(srcName(k.src))}</span></button>`; }).join('');
  if (tr.t === 'ses') return ks.map(k => `<button class="ksnd ${AE.key?.tr === tr.id && AE.key.f === k.f ? 'on' : ''}" data-a="aeKey" data-tr="${tr.id}" data-f="${k.f}" style="left:${pct(k.f)}%">${ic('sound', 11)}${esc(k.v)}</button>`).join('');
  const vs = ks.map(k => k.v); const lo = Math.min(...vs), hi = Math.max(...vs); const y = v => hi === lo ? 50 : 80 - (v - lo) / (hi - lo) * 60;
  return `<svg class="kcurve" viewBox="0 0 100 100" preserveAspectRatio="none"><polyline points="${ks.map(k => `${pct(k.f)},${y(k.v)}`).join(' ')}" fill="none" stroke="var(--acc)" stroke-width="1.5" vector-effect="non-scaling-stroke" opacity=".55"/></svg>` +
    ks.map(k => `<button class="kdia ${AE.key?.tr === tr.id && AE.key.f === k.f ? 'on' : ''}" data-a="aeKey" data-tr="${tr.id}" data-f="${k.f}" style="left:${pct(k.f)}%;top:${y(k.v)}%" aria-label="Ana kare ${k.f}"></button>`).join('');
}
const srcName = s => SRC_TR[s] || (s?.startsWith('ifade:') ? exprName(aeOwner().cid, s.slice(6)) : s?.startsWith('url:') ? 'Yüklenen resim' : s);
function aeInsp(clip) {
  if (!clip) return '<div class="insp"><h3>Klip yok</h3></div>';
  const tr = AE.key && clip.tracks.find(t => t.id === AE.key.tr); const k = tr && tr.keys.find(x => x.f === AE.key.f);
  const keyPart = k ? `<section class="comp"><div class="ch2">${ic(TRACK[tr.t][0], 13, 'var(--t3)')}<span style="flex:1;font-weight:500">Ana kare, ${esc(tr.name)}</span></div><div class="cb" style="display:flex;flex-direction:column;gap:10px">
      <div class="nfs"><label class="nf"><span>Kare</span><input type="number" min="0" max="${clip.len}" value="${k.f}" onchange="aeKeySet('f',+this.value)"><i></i></label>${tr.t !== 'kare' && tr.t !== 'ses' ? `<label class="nf"><span>Değer</span><input type="number" step=".1" value="${k.v}" onchange="aeKeySet('v',+this.value)"><i>${{ olcek: '%', donus: '°', konumx: '%', konumy: '%', saydam: '%' }[tr.t]}</i></label>` : ''}</div>
      ${tr.t === 'kare' ? `<button class="field" data-a="aeSrc" style="text-align:left;display:flex;align-items:center;justify-content:space-between">${esc(srcName(k.src))}${ic('down', 12, 'var(--t3)')}</button>` : ''}
      ${tr.t === 'ses' ? `<select class="field" onchange="aeKeySet('v',this.value)">${S.assets.filter(a => a.kind === 'sound').map(a => `<option ${a.name === k.v ? 'selected' : ''}>${esc(a.name)}</option>`).join('')}</select>` : ''}
      ${tr.t !== 'kare' && tr.t !== 'ses' ? `<label><span class="lab">Sonraki kareye geçiş</span><select class="field" onchange="aeKeySet('ease',this.value)">${['Yumuşak', 'Doğrusal', 'Anında'].map(x => `<option ${k.ease === x ? 'selected' : ''}>${x}</option>`).join('')}</select></label>` : ''}
      <button class="b sec" data-a="aeKeyDel" style="color:var(--err);align-self:flex-start">Ana kareyi sil</button></div></section>` : '<p class="cap" style="margin:0;line-height:17px">Zaman çizelgesinde bir ana kareye tıkla. Yeni ana kare için oynatma çizgisini götür, izi seç ve Ana kare ekle.</p>';
  return `<div class="insp" style="gap:14px"><label><span class="lab">Klip adı</span><input class="field" value="${esc(clip.name)}" onchange="aeClipSet('name',this.value)"></label>
    <label><span class="lab">Ne zaman oynar</span><select class="field" onchange="aeClipSet('when',this.value)">${Object.entries(WHEN).map(([kk, v]) => `<option value="${kk}" ${clip.when === kk ? 'selected' : ''}>${v}</option>`).join('')}</select></label>
    ${clip.when === 'rastgele' ? `<div class="nfs"><label class="nf"><span>En az</span><input type="number" min="0" step=".5" value="${clip.min}" onchange="aeClipSet('min',+this.value)"><i>sn</i></label><label class="nf"><span>En çok</span><input type="number" min="0" step=".5" value="${clip.max}" onchange="aeClipSet('max',+this.value)"><i>sn</i></label></div>` : ''}
    <div class="nfs"><label class="nf"><span>Hız</span><input type="number" min="1" max="60" value="${clip.fps}" onchange="aeClipSet('fps',+this.value)"><i>fps</i></label><label class="nf"><span>Uzunluk</span><input type="number" min="1" max="600" value="${clip.len}" onchange="aeClipSet('len',+this.value)"><i>kare</i></label></div>
    <div style="display:flex;justify-content:space-between;align-items:center"><span>Döngü</span><button class="sw ${clip.loop ? 'on' : ''}" role="switch" aria-checked="${!!clip.loop}" aria-label="Döngü" data-a="aeLoop"></button></div>
    ${keyPart}
    <p class="cap" style="margin:auto 0 0;line-height:17px">İskelet animasyonu (Spine, DragonBones) içe aktarma motor desteği gelince bu listeye eklenir.</p></div>`;
}
V.animasyon = app => {
  const w = aeOwner(); const clip = aeClip(); if (clip) U.clip = clip.id; if (AE.f > (clip?.len || 0)) AE.f = 0;
  const ticks = clip ? Array.from({ length: Math.floor(clip.len / step(clip)) + 1 }, (_, i) => i * step(clip)) : [];
  const tl = clip ? `<div class="tl" id="tl">
      <div class="tlh"><div class="tlname"><button class="b ghost" data-a="aeAddTrack" style="padding:0 6px">${ic('plus', 13)}İz ekle</button></div><div class="ruler" id="ruler">${ticks.map(t => `<span style="left:${t / clip.len * 100}%">${t}</span>`).join('')}</div></div>
      ${clip.tracks.map(tr => `<div class="trk ${AE.tr === tr.id ? 'on' : ''}"><div class="tlname" data-a="aeTr" data-tr="${tr.id}">${ic(TRACK[tr.t][0], 13, 'var(--t3)')}<span class="tn">${esc(tr.name)}</span><button class="ib" style="width:24px;height:24px" data-a="aeTrMenu" data-tr="${tr.id}" aria-label="İz seçenekleri">${ic('more', 12)}</button></div><div class="lane" data-tr="${tr.id}" style="${tr.off ? 'opacity:.4' : ''}">${laneHtml(tr, clip)}</div></div>`).join('')}
      ${clip.tracks.length ? '' : `<div class="cap" style="padding:18px 14px">Bu klipte iz yok. İz ekle: kare dizisi resimleri sırayla gösterir; ölçek, döndürme, konum ve saydamlık ana kareler arasında yumuşakça değişir; ses olayı belli karede ses çalar.</div>`}
      <div class="ph" id="ph" style="left:calc(170px + (100% - 170px) * ${AE.f / clip.len})"><i></i></div></div>` : '';
  const others = w.anims;
  app.innerHTML = `<header class="top"><div class="l"><button class="b ghost" data-a="aeExit">${ic('back', 14)}<span>${esc(w.name)}</span></button></div>
    <div class="c"><button class="b sec" data-a="aeClips" style="min-width:220px;justify-content:space-between">${ic('speed', 13)}<span style="flex:1;text-align:left">${esc(clip?.name || 'Klip yok')}</span>${ic('down', 12, 'var(--t3)')}</button></div>
    <div class="r"><button class="b sec" data-a="aeNewClip">${ic('plus', 13)}<span class="hide-sm">Yeni klip</span></button></div></header>
    <div class="work"><main class="isl mid" style="padding:12px;gap:10px">
      <div class="cstage" style="flex:1;min-height:200px;container-type:size" id="aepv">${aePreviewHtml(clip, AE.f)}</div>
      <div class="transport" style="max-width:none"><button class="playbtn" data-a="aePlay" aria-label="${AE.playing ? 'Durdur' : 'Oynat'}" id="aepb">${ic(AE.playing ? 'pause' : 'play', 14)}</button>
        <button class="ib" data-a="aeStep" data-d="-1" aria-label="Önceki kare">${ic('back', 14)}</button><button class="ib" data-a="aeStep" data-d="1" aria-label="Sonraki kare" style="transform:scaleX(-1)">${ic('back', 14)}</button>
        <span class="num" id="aefr" style="min-width:86px;color:var(--t2)">Kare ${AE.f} / ${clip?.len || 0}</span>
        ${w.cid && S.characters[w.cid].exprs.length > 1 ? `<button class="b ghost" data-a="aeExpr">${ic('person', 13)}İfade: ${esc(exprName(w.cid, U.aeExpr || S.characters[w.cid].exprs[0].id))}</button>` : ''}
        <span style="flex:1"></span><button class="b pri" data-a="aeAddKey" ${clip?.tracks.length ? '' : 'disabled'}>${ic('plus', 13)}Ana kare ekle</button></div>
      ${tl}</main>
      <div class="right"><section class="isl" style="flex:1;min-height:0;display:flex;flex-direction:column">${aeInsp(clip)}</section></div></div>`;
  bindTl();
};
function step(clip) { return clip.len <= 12 ? 1 : clip.len <= 30 ? 2 : clip.len <= 60 ? 6 : 12; }
function aeSetFrame(f) { const clip = aeClip(); if (!clip) return; AE.f = Math.max(0, Math.min(clip.len, Math.round(f))); const pv = $('#aepv'); if (pv) pv.innerHTML = aePreviewHtml(clip, AE.f); const ph = $('#ph'); if (ph) ph.style.left = `calc(170px + (100% - 170px) * ${AE.f / clip.len})`; const fr = $('#aefr'); if (fr) fr.textContent = `Kare ${AE.f} / ${clip.len}`; }
function bindTl() {
  const tl = $('#tl'); if (!tl) return; let drag = null;
  const fAt = x => { const r = $('#ruler').getBoundingClientRect(); return (x - r.left) / r.width * aeClip().len; };
  tl.addEventListener('pointerdown', e => {
    const key = e.target.closest('[data-a=aeKey]'); const lane = e.target.closest('.lane'); const rul = e.target.closest('#ruler,.ph');
    if (key) { AE.key = { tr: key.dataset.tr, f: +key.dataset.f }; AE.tr = key.dataset.tr; drag = { k: 'key', tr: key.dataset.tr, f0: +key.dataset.f, x0: e.clientX, before: snap(), moved: false }; tl.setPointerCapture(e.pointerId); e.preventDefault(); return; }
    if (rul || lane) { if (lane) AE.tr = lane.dataset.tr; drag = { k: 'scrub' }; aeSetFrame(fAt(e.clientX)); tl.setPointerCapture(e.pointerId); }
  });
  tl.addEventListener('pointermove', e => {
    if (!drag) return; if (drag.k === 'scrub') { aeSetFrame(fAt(e.clientX)); return; }
    const clip = aeClip(); const tr = clip.tracks.find(t => t.id === drag.tr); const nf = Math.max(0, Math.min(clip.len, Math.round(fAt(e.clientX)))); const k = tr.keys.find(x => x.f === AE.key.f);
    if (k && nf !== k.f && !tr.keys.some(x => x !== k && x.f === nf)) { drag.moved = true; k.f = nf; AE.key.f = nf; $(`.lane[data-tr="${tr.id}"]`).innerHTML = laneHtml(tr, clip); aeSetFrame(nf); }
  });
  tl.addEventListener('pointerup', () => { if (drag?.k === 'key') { if (drag.moved) { H.past.push(drag.before); H.fut = []; savedSoon(); } render(); } else if (drag?.k === 'scrub') render(); drag = null; });
}
function aePlayLoop(now) {
  if (!AE.playing || U.view !== 'animasyon') { AE.playing = false; return; }
  const clip = aeClip(); const fr = (now - AE.t0) / 1000 * clip.fps; let f = Math.floor(fr);
  if (f > clip.len) { if (clip.loop) { AE.t0 = now; f = 0; } else { AE.playing = false; aeSetFrame(clip.len); const pb = $('#aepb'); if (pb) pb.innerHTML = ic('play', 14); return; } }
  if (f !== AE.f) aeSetFrame(f); AE.raf = requestAnimationFrame(aePlayLoop);
}
A.aePlay = () => { const clip = aeClip(); if (!clip) return; AE.playing = !AE.playing; $('#aepb').innerHTML = ic(AE.playing ? 'pause' : 'play', 14); if (AE.playing) { if (AE.f >= clip.len) AE.f = 0; AE.t0 = performance.now() - AE.f / clip.fps * 1000; AE.raf = requestAnimationFrame(aePlayLoop); } };
A.aeStep = el => { AE.playing = false; aeSetFrame(AE.f + +el.dataset.d); };
A.aeExit = () => { AE.playing = false; AE.key = null; go(U.animBack || 'karakter'); };
A.aeClips = el => { const w = aeOwner(); menu(el, [...w.anims.map(a => ({ label: a.name, icon: a.id === U.clip ? 'check' : 'speed', k: WHEN[a.when], run: () => { U.clip = a.id; AE.f = 0; AE.key = null; render(); } }))]); };
A.aeNewClip = () => { const w = aeOwner(); const a = { id: nid('k'), name: 'Yeni klip', when: 'elle', fps: 24, len: 24, loop: false, tracks: [] }; mut('Klip', () => { w.anims.push(a); U.clip = a.id; AE.f = 0; AE.key = null; }); };
A.aeTr = el => { AE.tr = el.dataset.tr; render(); };
A.aeAddTrack = el => { const clip = aeClip(); menu(el, [{ head: 'İz ekle' }, ...Object.entries(TRACK).filter(([t]) => !(t === 'kare' && !aeOwner().cid)).map(([t, [i, n]]) => ({ label: n, icon: i, run: () => { const tr = { id: nid('t'), t, name: n, keys: t === 'kare' ? [{ f: 0, src: 'ifade' }] : t === 'ses' ? [{ f: 0, v: S.assets.find(a => a.kind === 'sound')?.name || '' }] : [{ f: 0, v: t === 'olcek' || t === 'saydam' ? 100 : 0 }] }; mut('İz', () => { clip.tracks.push(tr); AE.tr = tr.id; AE.key = { tr: tr.id, f: 0 }; }); } }))]); };
A.aeTrMenu = (el, e) => { e.stopPropagation(); const clip = aeClip(); const tr = clip.tracks.find(t => t.id === el.dataset.tr);
  menu(el, [{ label: 'Yeniden adlandır', icon: 'edit', run: () => { const n = $(`.tlname[data-tr="${tr.id}"] .tn`); n && renameInline(n, tr.name, v => mut('Ad', () => { tr.name = v; })); } }, { label: tr.off ? 'Açık yap' : 'Kapat (sessize al)', icon: 'eye', run: () => mut('İz', () => { tr.off = !tr.off; }) }, { label: 'Çoğalt', icon: 'plus', run: () => mut('İz', () => { clip.tracks.splice(clip.tracks.indexOf(tr) + 1, 0, { ...JSON.parse(JSON.stringify(tr)), id: nid('t'), name: tr.name + ' 2' }); }) }, '-', { label: 'İzi sil', icon: 'close', danger: true, run: () => { const b = snap(); mut('İz sil', () => { clip.tracks = clip.tracks.filter(x => x !== tr); }); toast(`${tr.name} izi silindi`, () => { restore(b); render(); }); } }]); };
A.aeKey = () => { render(); };
A.aeAddKey = el => {
  const clip = aeClip(); const tr = clip.tracks.find(t => t.id === AE.tr) || clip.tracks[0]; AE.tr = tr.id; const f = AE.f;
  const put = k => mut('Ana kare', () => { tr.keys = tr.keys.filter(x => x.f !== f); tr.keys.push({ f, ...k }); AE.key = { tr: tr.id, f }; });
  if (tr.t === 'kare') return srcMenu(el, src => put({ src }));
  if (tr.t === 'ses') return put({ v: tr.keys[0]?.v || '' });
  const cur = animEval({ tracks: [tr] }, f); put({ v: Math.round({ olcek: cur.scale, donus: cur.rot, konumx: cur.dx, konumy: cur.dy, saydam: cur.op }[tr.t] * 10) / 10 });
};
function srcMenu(el, pick) {
  const w = aeOwner(); const c = S.characters[w.cid];
  menu(el, [{ head: 'Bu karede ne görünsün' }, ...Object.entries(SRC_TR).map(([k, v]) => ({ label: v, icon: 'person', run: () => pick(k) })), '-', ...c.exprs.slice(0, 12).map(e => ({ label: 'İfade: ' + e.name, icon: 'image', run: () => pick('ifade:' + e.id) })),
    { label: 'Resim yükle', icon: 'plus', run: () => { const i = document.createElement('input'); i.type = 'file'; i.accept = 'image/*'; i.onchange = () => i.files[0] && pick('url:' + URL.createObjectURL(i.files[0])); i.click(); } }]);
}
A.aeSrc = el => { const clip = aeClip(); const tr = clip.tracks.find(t => t.id === AE.key.tr); const k = tr.keys.find(x => x.f === AE.key.f); srcMenu(el, src => mut('Kare', () => { k.src = src; })); };
function aeKeySet(p, v) { const clip = aeClip(); const tr = clip.tracks.find(t => t.id === AE.key.tr); const k = tr.keys.find(x => x.f === AE.key.f); if (p === 'f' && tr.keys.some(x => x !== k && x.f === v)) { toast('O karede zaten ana kare var'); render(); return; } mut('Ana kare', () => { k[p] = v; if (p === 'f') AE.key.f = v; }); }
A.aeKeyDel = () => { const clip = aeClip(); const tr = clip.tracks.find(t => t.id === AE.key.tr); mut('Sil', () => { tr.keys = tr.keys.filter(x => x.f !== AE.key.f); AE.key = null; }); };
function aeClipSet(k, v) { const clip = aeClip(); mut('Klip', () => { clip[k] = v; if (k === 'when' && v === 'rastgele') { clip.min ??= 3; clip.max ??= 5; } }); }
A.aeLoop = () => aeClipSet('loop', !aeClip().loop);
A.aeExpr = el => { const w = aeOwner(); menu(el, S.characters[w.cid].exprs.map(e => ({ label: e.name, icon: e.id === (U.aeExpr || S.characters[w.cid].exprs[0].id) ? 'check' : '', run: () => { U.aeExpr = e.id; render(); } }))); };
document.addEventListener('keydown', e => {
  if (U.view !== 'animasyon' || e.target.closest('input,textarea,select') || $('.scrim') || $('#menu')) return;
  if (e.key === ' ') { e.preventDefault(); A.aePlay(); }
  else if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') { e.preventDefault(); AE.playing = false; aeSetFrame(AE.f + (e.key === 'ArrowLeft' ? -1 : 1)); }
  else if ((e.key === 'Delete' || e.key === 'Backspace') && AE.key) { e.preventDefault(); A.aeKeyDel(); }
});
