(() => {
  const appbar = document.querySelector('[data-testid="appbar"]');
  const rect = (el) => { if (!el) return null; const b = el.getBoundingClientRect(); return { x: Math.round(b.x), y: Math.round(b.y), w: Math.round(b.width), h: Math.round(b.height) }; };
  const pick = (sel) => Array.from(document.querySelectorAll(sel)).map(el => ({ t: el.dataset.testid || el.tagName.toLowerCase(), r: rect(el), txt: (el.innerText||'').replace(/\s+/g,' ').trim().slice(0,32) }));
  return {
    vw: innerWidth, vh: innerHeight, dpr: devicePixelRatio,
    screen: { w: screen.width, h: screen.height, aw: screen.availWidth, ah: screen.availHeight, x: screenX, y: screenY },
    outer: { w: outerWidth, h: outerHeight },
    visualScale: window.visualViewport ? window.visualViewport.scale : null,
    physicalGuess: { w: Math.round(screen.width * devicePixelRatio), h: Math.round(screen.height * devicePixelRatio) },
    appbar: rect(appbar),
    appbar_right: pick('[data-testid="appbar"] [data-testid="command-palette-button"], [data-testid="appbar"] [data-testid="appbar-info"], [data-testid="appbar"] [data-testid="appbar-more"], [data-testid="appbar-backend"]'),
    menu_items: pick('[data-testid="menubar"] button'),
    cmdb_buttons: pick('[data-testid="commandbar"] button'),
    docW: document.documentElement.scrollWidth, docH: document.documentElement.scrollHeight,
    inner: { w: window.innerWidth, h: window.innerHeight },
  };
})()
