(() => {
  const r = (el) => { const b = el.getBoundingClientRect(); return { x: Math.round(b.x), y: Math.round(b.y), w: Math.round(b.width), h: Math.round(b.height) }; };
  const describe = (el) => el ? { tag: el.tagName.toLowerCase(), testid: el.dataset?.testid || null, label: (el.getAttribute?.('aria-label') || el.innerText || '').replace(/\s+/g,' ').trim().slice(0,30), rect: r(el) } : null;
  const probe = (el) => { const b = el.getBoundingClientRect(); const h = document.elementFromPoint(b.x + b.width/2, b.y + b.height/2); return { self: describe(el), top: describe(h), containsSelf: !!h && (h === el || el.contains(h)) }; };
  const buttons = [...document.querySelectorAll('button')].filter(b => b.closest('[data-testid="viewport-host"]'));
  const named = (label) => buttons.find(b => (b.getAttribute('aria-label') || b.innerText || '').includes(label));
  const targets = ['选择工具', '测量工具', '剖切工具', '着色', '适配', '网格', '投影'];
  const out = {};
  for (const t of targets) { const el = named(t); out[t] = el ? probe(el) : 'not-found'; }
  return { lineEditor: describe(document.querySelector('[data-testid="line-editor-host"]')), targets: out };
})()
