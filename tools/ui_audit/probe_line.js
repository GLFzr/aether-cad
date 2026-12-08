(() => {
  const host = document.querySelector('[data-testid="line-editor-host"]');
  const inputs = [...(host ? host.querySelectorAll('input,textarea') : [])].map(el => ({ testid: el.dataset.testid || null, placeholder: el.getAttribute('placeholder'), rect: (r => ({ x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) }))(el.getBoundingClientRect()) }));
  return { host: !!host, inputs };
})()
