(() => {
  const label = (el) => el ? (el.getAttribute('aria-label') || (el.innerText||'').replace(/\s+/g,' ').trim().slice(0,10) || el.tagName.toLowerCase()) : null;
  const row = [];
  for (let x = 288; x <= 430; x += 12) {
    const el = document.elementFromPoint(x, 745);
    const r = el && el.getBoundingClientRect ? el.getBoundingClientRect() : null;
    row.push({ x, label: label(el), rectX: r ? Math.round(r.x) : null });
  }
  const btn = [...document.querySelectorAll('button')].find(b => (b.getAttribute('aria-label')||'') === '适配视图 (F)');
  const chain = []; let n = btn; while (n && chain.length < 6) { const cs = getComputedStyle(n); chain.push({ tag: n.tagName?.toLowerCase(), testid: n.dataset?.testid || null, cls: (typeof n.className==='string'?n.className:'').slice(0,60), transform: cs.transform, zoom: cs.zoom, rect: (r2 => ({ x: Math.round(r2.x), y: Math.round(r2.y), w: Math.round(r2.width) }))(n.getBoundingClientRect()) }); n = n.parentElement; }
  return { hitMap: row, fitChain: chain };
})()
