(() => {
  const rect = (el) => { const r = el.getBoundingClientRect(); return { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) }; };
  const hit = (el) => { const r = el.getBoundingClientRect(); const h = document.elementFromPoint(r.x + r.width/2, r.y + r.height/2); return !!h && (h === el || el.contains(h)); };
  const hud = [...document.querySelectorAll('[data-testid="viewport-host"] [data-testid]')]
    .filter(el => el.tagName === 'BUTTON' || el.getAttribute('role') === 'button')
    .map(el => ({ testid: el.dataset.testid || null, label: el.getAttribute('aria-label') || (el.innerText||'').trim().slice(0,20), rect: rect(el), hitSelf: hit(el) }));
  return {
    statusPill: (() => { const el = document.querySelector('[data-testid="status-pill"], header [role="status"]'); return el ? { attrs: [...el.attributes].map(a=>a.name+'='+a.value).slice(0,8), text: (el.innerText||'').trim() } : null; })(),
    steps: (document.querySelector('[data-testid="status-steps"]')||{}).textContent,
    hud,
    lineEditor: (() => { const el = document.querySelector('[data-testid="line-editor-host"]'); return el ? rect(el) : null; })(),
    treeFailure: !!document.querySelector('[data-testid="tree-failure-node"]'),
    inspectorTabs: [...document.querySelectorAll('[data-testid="right-dock"] [role="tab"]')].map(t => ({ text: (t.innerText||'').trim(), selected: t.getAttribute('aria-selected') })),
  };
})()
