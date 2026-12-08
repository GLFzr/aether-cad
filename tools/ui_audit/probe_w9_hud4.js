(() => {
  const r = (el) => { const b = el.getBoundingClientRect(); return { x: +b.x.toFixed(1), y: +b.y.toFixed(1), w: +b.width.toFixed(1), h: +b.height.toFixed(1) }; };
  const stack = (x, y) => document.elementsFromPoint(x, y).slice(0, 6).map(el => ({ tag: el.tagName.toLowerCase(), testid: el.dataset?.testid || null, label: (el.getAttribute?.('aria-label') || '').slice(0, 18), rect: r(el) }));
  const toolbar = document.querySelector('[data-testid="viewport-toolbar"]');
  const chainZoom = []; let n = toolbar; while (n && chainZoom.length < 8) { const cs = getComputedStyle(n); chainZoom.push({ tag: n.tagName.toLowerCase(), testid: n.dataset?.testid || null, transform: cs.transform, zoom: cs.zoom, scale: cs.scale, position: cs.position }); n = n.parentElement; }
  return {
    stack305_745: stack(305, 745),
    stack300_738: stack(300, 738),
    stack389_745: stack(389, 745),
    toolbar: toolbar ? { rect: r(toolbar), children: [...toolbar.children].slice(0, 8).map(c => ({ label: (c.getAttribute('aria-label')||'').slice(0,18), rect: r(c) })) } : null,
    chainZoom,
    docZoom: getComputedStyle(document.documentElement).zoom,
  };
})()
