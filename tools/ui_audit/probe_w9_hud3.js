(() => {
  const r = (el) => { const b = el.getBoundingClientRect(); return { x: +b.x.toFixed(1), y: +b.y.toFixed(1), w: +b.width.toFixed(1), h: +b.height.toFixed(1) }; };
  const all = [...document.querySelectorAll('button')].filter(b => b.closest('[data-testid="viewport-host"]'));
  const fit = all.filter(b => (b.getAttribute('aria-label')||'').includes('适配视图'));
  const sel = all.filter(b => (b.getAttribute('aria-label')||'').includes('选择工具'));
  const hitEl = document.elementFromPoint(305, 745);
  const chain = []; let n = hitEl; while (n && chain.length < 6) { chain.push({ tag: n.tagName?.toLowerCase(), testid: n.dataset?.testid || null, cls: (typeof n.className === 'string' ? n.className : '').slice(0, 90), rect: n.getBoundingClientRect ? r(n) : null }); n = n.parentElement; }
  return {
    viewport: { w: innerWidth, h: innerHeight },
    count: all.length,
    fitButtons: fit.map(b => ({ rect: r(b), pe: getComputedStyle(b).pointerEvents, opacity: getComputedStyle(b).opacity, parent: b.parentElement?.dataset?.testid || b.parentElement?.tagName })),
    selButtons: sel.map(b => ({ rect: r(b), pe: getComputedStyle(b).pointerEvents })),
    hitAt305_745: { tag: hitEl?.tagName, label: hitEl?.getAttribute?.('aria-label'), rect: hitEl ? r(hitEl) : null },
    chain,
  };
})()
