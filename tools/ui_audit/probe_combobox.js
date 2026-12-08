(() => {
  const combos = [...document.querySelectorAll('[role=combobox]')].map(el => {
    const r = el.getBoundingClientRect();
    return { testid: el.dataset.testid || null, label: el.getAttribute('aria-label') || (el.innerText||'').replace(/\s+/g,' ').trim().slice(0,40), rect: { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) }, expanded: el.getAttribute('aria-expanded') };
  });
  return { count: combos.length, combos };
})()
