/* Canlı karakter: yazarın kliplerini "ne zaman oynar" kuralına göre oynatır.
   Kullanım: <div class="anim" data-ac="nuri" data-ae="sakin" data-talk="1" data-elle="k4"></div> */
function animHtml(cid, eid, o = {}) {
  return `<div class="anim" data-ac="${cid}" data-ae="${eid || ''}" ${o.talk ? 'data-talk="1"' : ''} ${o.elle ? `data-elle="${o.elle}"` : ''} ${o.only ? `data-only="${o.only}"` : ''}><div class="an">${exprArt(cid, eid)}</div></div>`;
}
(function () {
  const PRI = { elle: 4, konusurken: 3, rastgele: 2, giris: 2, bosta: 1 };
  function frameOf(el, clip, t) {
    const st = el._st || (el._st = {});
    const fr = x => Math.floor(x * clip.fps);
    if (el.dataset.only) return clip.id === el.dataset.only ? (clip.loop ? fr(t) % clip.len : Math.min(fr(t) % (clip.len + clip.fps), clip.len)) : null;
    if (clip.when === 'bosta') return fr(t) % clip.len;
    if (clip.when === 'konusurken') { if (el.dataset.talk !== '1') { st.talk0 = null; return null; } st.talk0 ??= t; return fr(t - st.talk0) % clip.len; }
    if (clip.when === 'rastgele') {
      const k = 'r' + clip.id; st[k] ??= { next: t + (clip.min || 2) * Math.random(), at: -99 };
      if (t >= st[k].next) { st[k].at = t; st[k].next = t + (clip.min || 3) + Math.random() * Math.max(0, (clip.max || 5) - (clip.min || 3)); }
      const f = fr(t - st[k].at); return f <= clip.len ? f : null;
    }
    if (clip.when === 'elle' || clip.when === 'giris') {
      if (el.dataset.elle !== clip.id) return null; const k = 'e' + clip.id; st[k] ??= t;
      const f = fr(t - st[k]); return clip.loop ? f % clip.len : f <= clip.len ? f : null;
    }
    return null;
  }
  function tick(now) {
    const t = now / 1000; const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
    for (const el of document.querySelectorAll('.anim')) {
      const c = S.characters[el.dataset.ac]; const inner = el.firstElementChild; if (!c || !inner) continue;
      let src = '', pri = 0, scale = 100, rot = 0, dx = 0, dy = 0, op = 100;
      if (!still) for (const clip of c.anims) {
        if (clip.off) continue; const f = frameOf(el, clip, t); if (f == null) continue;
        const o = animEval(clip, f);
        if (o.src && (PRI[clip.when] || 1) >= pri) { src = o.src; pri = PRI[clip.when] || 1; }
        scale *= o.scale / 100; rot += o.rot; dx += o.dx; dy += o.dy; op = op * o.op / 100;
      }
      const key = el.dataset.ae + '|' + (src === 'ifade' ? '' : src);
      if (el._key !== key) { el._key = key; inner.innerHTML = exprArt(el.dataset.ac, el.dataset.ae, src === 'ifade' ? '' : src); }
      inner.style.transform = `translate(${dx}%,${dy}%) rotate(${rot}deg) scale(${scale / 100})`; inner.style.opacity = op / 100;
    }
    requestAnimationFrame(tick);
  }
  requestAnimationFrame(tick);
})();
