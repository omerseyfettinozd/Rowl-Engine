/* Rowl ifade dili: koşullar, değişken işlemleri, metin içinde {değer}. eval yok, güvenli ayrıştırıcı.
   Örnek: cesaret >= 2 ve fener   |   cesaret += 1   |   "Merhaba {ad}" */
const XKW = { ve: '&&', veya: '||', 'değil': '!', and: '&&', or: '||', not: '!' };
const XCONST = { 'doğru': true, evet: true, true: true, 'yanlış': false, 'hayır': false, false: false };
const XFN = {
  rastgele: (a, b) => b === undefined ? Math.floor(Math.random() * a) : a + Math.floor(Math.random() * (b - a + 1)),
  en_az: Math.min, en_cok: Math.max, min: Math.min, max: Math.max, yuvarla: Math.round, mutlak: Math.abs, uzunluk: s => String(s).length,
};
const XBP = { '||': 1, '&&': 2, '=': 3, '==': 3, '!=': 3, '<': 4, '<=': 4, '>': 4, '>=': 4, '+': 5, '-': 5, '*': 6, '/': 6, '%': 6 };
const ID0 = /[A-Za-z_ÇĞİÖŞÜçğıöşü]/, IDC = /[A-Za-z0-9_ÇĞİÖŞÜçğıöşü]/;
const has = (o, k) => Object.prototype.hasOwnProperty.call(o, k);
function xTok(src) {
  const t = []; let i = 0;
  while (i < src.length) {
    const c = src[i];
    if (/\s/.test(c)) { i++; continue; }
    if (/[0-9]/.test(c)) { let j = i; while (j < src.length && /[0-9.]/.test(src[j])) j++; t.push({ k: 'n', v: parseFloat(src.slice(i, j)) }); i = j; continue; }
    if (c === '"' || c === "'" || c === '“') { const q = c === '“' ? '”' : c; let j = i + 1; while (j < src.length && src[j] !== q) j++; if (j >= src.length) throw new Error('Tırnak kapanmamış'); t.push({ k: 's', v: src.slice(i + 1, j) }); i = j + 1; continue; }
    if (ID0.test(c)) { let j = i; while (j < src.length && IDC.test(src[j])) j++; const w = src.slice(i, j); const lw = w.toLocaleLowerCase('tr'); if (has(XKW, lw)) t.push({ k: 'o', v: XKW[lw] }); else if (has(XCONST, lw)) t.push({ k: 'b', v: XCONST[lw] }); else t.push({ k: 'id', v: w }); i = j; continue; }
    const two = src.slice(i, i + 2);
    if (['==', '!=', '<=', '>=', '&&', '||'].includes(two)) { t.push({ k: 'o', v: two }); i += 2; continue; }
    if ('+-*/%<>!(),='.includes(c)) { t.push({ k: 'o', v: c }); i++; continue; }
    throw new Error(`"${c}" işaretini tanımıyorum`);
  }
  return t;
}
function xParse(src) {
  const t = xTok(src); let p = 0;
  if (!t.length) throw new Error('Boş');
  const peek = () => t[p];
  const eat = v => { const k = t[p]; if (!k || (v && k.v !== v)) throw new Error(v ? `"${v}" bekleniyordu` : 'İfade yarım kaldı'); p++; return k; };
  function prim() {
    const k = eat();
    if (k.k === 'n' || k.k === 's' || k.k === 'b') return { c: k.v };
    if (k.k === 'id') {
      if (peek()?.v === '(') { eat('('); const args = []; if (peek()?.v !== ')') { args.push(expr(0)); while (peek()?.v === ',') { eat(','); args.push(expr(0)); } } eat(')'); if (!has(XFN, k.v)) throw new Error(`"${k.v}" diye bir işlev yok`); return { f: k.v, args }; }
      return { id: k.v };
    }
    if (k.v === '(') { const e = expr(0); eat(')'); return e; }
    if (k.v === '!' || k.v === '-') return { u: k.v, a: expr(6.5) };
    throw new Error(`"${k.v}" burada olmaz`);
  }
  function expr(min) { let l = prim(); for (;;) { const k = peek(); const bp = k && k.k === 'o' && has(XBP, k.v) ? XBP[k.v] : 0; if (bp <= min) return l; p++; l = { b: k.v, l, r: expr(bp) }; } }
  const e = expr(0); if (p < t.length) throw new Error(`"${t[p].v}" fazla`); return e;
}
function xEval(n, V) {
  if (has(n, 'c')) return n.c;
  if (has(n, 'id')) { if (!has(V, n.id)) throw new Error(`"${n.id}" diye bir değişken yok`); return V[n.id]; }
  if (n.f) return XFN[n.f](...n.args.map(a => xEval(a, V)));
  if (n.u) { const a = xEval(n.a, V); return n.u === '!' ? !a : -a; }
  if (n.b === '&&') return xEval(n.l, V) && xEval(n.r, V);
  if (n.b === '||') return xEval(n.l, V) || xEval(n.r, V);
  const a = xEval(n.l, V), b = xEval(n.r, V);
  switch (n.b) {
    case '+': return a + b; case '-': return a - b; case '*': return a * b; case '/': return b === 0 ? 0 : a / b; case '%': return b === 0 ? 0 : a % b;
    case '=': case '==': return a == b; case '!=': return a != b; case '<': return a < b; case '<=': return a <= b; case '>': return a > b; case '>=': return a >= b;
  }
}
const XC = new Map();
function xAst(src) { src = String(src ?? ''); if (!XC.has(src)) XC.set(src, xParse(src)); return XC.get(src); }
const evalX = (src, V) => xEval(xAst(src), V);
const ST_RE = /^([A-Za-z_ÇĞİÖŞÜçğıöşü][A-Za-z0-9_ÇĞİÖŞÜçğıöşü]*)\s*(\+=|-=|\*=|\/=|=)(?!=)\s*(.+)$/;
function xStmts(src) {
  return String(src || '').split(/\n|;/).map(s => s.trim()).filter(s => s && !s.startsWith('//') && !s.startsWith('#')).map(s => {
    const m = s.match(ST_RE); if (!m) throw new Error(`"${s}" anlaşılmadı. Örnek: cesaret += 1`); xAst(m[3]); return { v: m[1], op: m[2], x: m[3] };
  });
}
function applyOp(V, v, op, x) {
  if (!has(V, v)) throw new Error(`"${v}" diye bir değişken yok`);
  if (op === 'tersi') { V[v] = !V[v]; return; }
  const r = evalX(x, V); V[v] = op === '=' ? r : op === '+=' ? V[v] + r : op === '-=' ? V[v] - r : op === '*=' ? V[v] * r : r === 0 ? V[v] : V[v] / r;
}
function runStmts(src, V) { const ch = []; for (const s of xStmts(src)) { applyOp(V, s.v, s.op, s.x); ch.push(s.v); } return ch; }
/* editör denetimi: sözdizimi + bilinmeyen değişken */
function xVarsOk(n) {
  if (has(n, 'id') && !S.vars.some(v => v.id === n.id)) throw new Error(`"${n.id}" diye bir değişken yok`);
  for (const k of ['l', 'r', 'a']) if (n[k]) xVarsOk(n[k]); n.args?.forEach(xVarsOk);
}
function checkX(src, kind = 'kosul') {
  try {
    if (kind === 'betik') { xStmts(src).forEach(s => { if (!S.vars.some(v => v.id === s.v)) throw new Error(`"${s.v}" diye bir değişken yok`); xVarsOk(xAst(s.x)); }); return ''; }
    if (!String(src ?? '').trim()) return kind === 'deger' ? 'Değer yaz' : 'Koşul yaz';
    xVarsOk(xAst(src)); return '';
  } catch (e) { return e.message; }
}
const fmtVal = v => typeof v === 'boolean' ? (v ? 'Evet' : 'Hayır') : typeof v === 'number' ? String(Math.round(v * 100) / 100).replace('.', ',') : String(v ?? '');
function interp(text, V) { return String(text ?? '').replace(/\{([^{}]+)\}/g, (m, x) => { try { const v = evalX(x, V); return typeof v === 'boolean' ? (v ? 'evet' : 'hayır') : fmtVal(v); } catch (e) { return m; } }); }
/* editörde canlı denetim: alanın yanındaki .xerr yazısını günceller */
function xLive(inp, kind) { const e = checkX(inp.value, kind || inp.dataset.x || 'kosul'); const w = inp.closest('.xwrap') || inp.parentNode; const s = w.querySelector('.xerr'); if (s) s.textContent = e; inp.classList.toggle('bad', !!e); }
