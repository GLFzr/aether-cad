(() => {
  const r = (el) => el.getBoundingClientRect();
  const hit = (el) => { const b = r(el); const h = document.elementFromPoint(b.x + b.width/2, b.y + b.height/2); return !!h && (h === el || el.contains(h)) ? true : (h ? (h.dataset?.testid || h.tagName.toLowerCase()) : null); };
  const host = document.querySelector('[data-testid="viewport-host"]');
  const cs = host ? getComputedStyle(host) : null;
  const controls = [...document.querySelectorAll('button, [role=button]')]
    .filter(el => host && host.contains(el))
    .map(el => ({ testid: el.dataset.testid || null, label: (el.getAttribute('aria-label') || el.innerText || '').replace(/\s+/g,' ').trim().slice(0,24), y: Math.round(r(el).y), hit: hit(el) }));
  const bottom = controls.filter(c => c.y > 500);
  return {
    cssVar: cs ? cs.getPropertyValue('--viewport-line-editor-offset') : null,
    total: controls.length,
    bottomLeft: bottom.filter(c => c.testid && /tool|measure|section|fit|grid|projection|style|filter/i.test(c.testid)),
    failing: controls.filter(c => c.hit !== true).map(c => ({ testid: c.testid, label: c.label, hit: c.hit })),
  };
})()
