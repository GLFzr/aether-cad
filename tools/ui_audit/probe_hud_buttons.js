(() => {
  const r = (el) => { const b = el.getBoundingClientRect(); return { x: Math.round(b.x + b.width/2), y: Math.round(b.y + b.height/2) }; };
  const host = document.querySelector('[data-testid="viewport-host"]');
  const controls = [...document.querySelectorAll('button')].filter(el => host && host.contains(el)).map(el => ({
    label: (el.getAttribute('aria-label') || el.innerText || '').replace(/\s+/g,' ').trim().slice(0,24),
    center: r(el),
    pressed: el.getAttribute('aria-pressed'),
    hitSelf: (() => { const b = el.getBoundingClientRect(); const h = document.elementFromPoint(b.x + b.width/2, b.y + b.height/2); return !!h && (h === el || el.contains(h)); })(),
  }));
  return { controls };
})()
