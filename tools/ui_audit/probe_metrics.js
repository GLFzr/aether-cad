(() => {
  const r = (el) => {
    if (!el) return null;
    const b = el.getBoundingClientRect();
    return { x: Math.round(b.x), y: Math.round(b.y), w: Math.round(b.width), h: Math.round(b.height) };
  };
  const appbar = document.querySelector('[data-testid="appbar"]');
  const items = appbar
    ? Array.from(appbar.querySelectorAll("*"))
        .filter((el) => el.dataset && (el.dataset.testid || el.tagName === "BUTTON"))
        .map((el) => ({
          testid: el.dataset.testid || null,
          tag: el.tagName.toLowerCase(),
          rect: r(el),
          text: (el.innerText || "").replace(/\s+/g, " ").trim().slice(0, 40),
          pe: getComputedStyle(el).pointerEvents,
          display: getComputedStyle(el).display,
        }))
    : null;
  const cb = document.querySelector('[data-testid="commandbar"]');
  const cbButtons = cb
    ? Array.from(cb.querySelectorAll("button")).map((el) => ({ testid: el.dataset.testid, rect: r(el), text: (el.innerText || "").replace(/\s+/g, " ").slice(0, 20) }))
    : null;
  return {
    vw: innerWidth, vh: innerHeight, dpr: devicePixelRatio,
    screen: { x: screenX, y: screenY, w: screen.width, h: screen.height, aw: screen.availWidth, ah: screen.availHeight },
    outer: { w: outerWidth, h: outerHeight },
    html: r(document.documentElement), body: r(document.body), shell: r(document.querySelector('[data-testid="app-shell"]')),
    appbarRect: r(appbar),
    appbarItems: items,
    commandbarRect: r(cb),
    commandbarButtons: cbButtons,
    scroll: { x: scrollX, y: scrollY, docW: document.documentElement.scrollWidth, docH: document.documentElement.scrollHeight },
  };
})()
