(() => {
  const el = document.querySelector('[data-testid=status-pill]');
  if (!el) return null;
  const cs = getComputedStyle(el);
  const icon = el.querySelector('svg');
  return { rect: (r => ({ w: Math.round(r.width), h: Math.round(r.height) }))(el.getBoundingClientRect()), height: cs.height, minHeight: cs.minHeight, lineHeight: cs.lineHeight, fontSize: cs.fontSize, display: cs.display, alignItems: cs.alignItems, icon: icon ? (r => ({ w: Math.round(r.width), h: Math.round(r.height) }))(icon.getBoundingClientRect()) : null, className: el.className };
})()
