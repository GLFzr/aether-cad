(() => {
  const items = [...document.querySelectorAll('[role=menu] [role=menuitem],[role=menu] [role=menuitemradio]')].map(el => {
    const r = el.getBoundingClientRect();
    return { text: (el.innerText||'').replace(/\s+/g,' ').trim(), disabled: !!el.disabled || el.getAttribute('aria-disabled')==='true', rect: { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) } };
  });
  return { dpr: devicePixelRatio, items };
})()
