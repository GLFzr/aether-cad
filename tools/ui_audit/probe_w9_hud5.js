(() => {
  const r = (el) => { const b = el.getBoundingClientRect(); return { x: +b.x.toFixed(1), y: +b.y.toFixed(1), w: +b.width.toFixed(1), h: +b.height.toFixed(1) }; };
  const b = document.elementsFromPoint(300, 738)[0];
  const idx = [...document.querySelectorAll('button')].indexOf(b);
  const chain = []; let n = b; while (n && chain.length < 8) { const cs = getComputedStyle(n); chain.push({ tag: n.tagName?.toLowerCase(), testid: n.dataset?.testid || null, cls: (typeof n.className === 'string' ? n.className : '').slice(0, 70), transform: cs.transform, zoom: cs.zoom, position: cs.position, boxSizing: cs.boxSizing, left: cs.left, top: cs.top, marginLeft: cs.marginLeft, rect: n.getBoundingClientRect ? r(n) : null }); n = n.parentElement; }
  return {
    visualViewport: window.visualViewport ? { scale: window.visualViewport.scale, offsetLeft: window.visualViewport.offsetLeft, offsetTop: window.visualViewport.offsetTop, width: window.visualViewport.width, height: window.visualViewport.height } : null,
    scroll: { x: scrollX, y: scrollY, docW: document.documentElement.scrollWidth, clientW: document.documentElement.clientWidth },
    zoom: getComputedStyle(document.documentElement).zoom,
    bodyZoom: getComputedStyle(document.body).zoom,
    hitButtonIndex: idx,
    hitButton: { label: b.getAttribute('aria-label'), offsetLeft: b.offsetLeft, offsetTop: b.offsetTop, offsetParent: b.offsetParent?.dataset?.testid || b.offsetParent?.tagName, clientRects: [...b.getClientRects()].map(rr => ({ x: +rr.x.toFixed(1), y: +rr.y.toFixed(1), w: +rr.width.toFixed(1) })) },
    chain,
  };
})()
