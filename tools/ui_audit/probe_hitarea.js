(() => {
  const label = (el) => el ? (el.getAttribute?.('aria-label') || el.innerText?.replace(/\s+/g,' ').trim().slice(0,10) || el.tagName?.toLowerCase()) : null;
  const probe = (x, y) => { const el = document.elementFromPoint(x, y); return { label: label(el), rectX: el && el.getBoundingClientRect ? Math.round(el.getBoundingClientRect().x) : null }; };
  const btn = [...document.querySelectorAll('button')].find(b => (b.getAttribute('aria-label')||'') === '适配视图 (F)');
  const cs = btn ? getComputedStyle(btn, '::after') : null;
  const before = [288, 305, 330, 360, 390, 410].map(x => ({ x, ...probe(x, 745) }));
  const style = document.createElement('style');
  style.textContent = '.hit-area::after{display:none !important}';
  document.head.appendChild(style);
  const after = [288, 305, 330, 360, 390, 410].map(x => ({ x, ...probe(x, 745) }));
  const btnInfo = btn ? { rect: (r => ({ x: Math.round(r.x), w: Math.round(r.width) }))(btn.getBoundingClientRect()), afterStyle: { position: cs.position, inset: cs.inset, top: cs.top, left: cs.left, width: cs.width, height: cs.height, display: cs.display }, parentPosition: getComputedStyle(btn.parentElement).position, parentClass: btn.parentElement.className.slice(0, 80), parentRect: (r => ({ x: Math.round(r.x), w: Math.round(r.width) }))(btn.parentElement.getBoundingClientRect()) } : null;
  return { before, after, btnInfo };
})()
