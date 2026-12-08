(() => {
  const r = (el) => {
    const b = el.getBoundingClientRect();
    return { x: Math.round(b.x), y: Math.round(b.y), w: Math.round(b.width), h: Math.round(b.height) };
  };
  const pill = document.querySelector('[data-testid=status-pill]');
  const pillStyle = pill ? getComputedStyle(pill) : null;
  const filterBtn = document.querySelector('[data-testid=left-dock-filter]');
  const refreshBtn = document.querySelector('[data-testid=left-dock-refresh]');
  const host = document.querySelector('[data-testid=viewport-host]');
  const hudButtons = [...document.querySelectorAll('button')].filter((el) => host && host.contains(el));
  const hudHit = hudButtons.map((el) => {
    const b = el.getBoundingClientRect();
    const hit = document.elementFromPoint(b.x + b.width / 2, b.y + b.height / 2);
    return { label: (el.getAttribute('aria-label') || el.innerText || '').replace(/\s+/g, ' ').trim().slice(0, 20), hitSelf: !!hit && (hit === el || el.contains(hit)) };
  });
  return {
    viewport: { w: innerWidth, h: innerHeight },
    shell: document.querySelector('[data-testid=app-shell]')?.getAttribute('data-docks-auto-collapsed'),
    viewportRegion: r(document.querySelector('[data-testid=viewport-region]')),
    pill: pill ? { rect: r(pill), height: pillStyle.height, className: pill.className } : null,
    dockFilter: filterBtn ? { title: filterBtn.getAttribute('title'), disabled: filterBtn.disabled, pointerEvents: getComputedStyle(filterBtn).pointerEvents, cursor: getComputedStyle(filterBtn).cursor } : null,
    dockRefresh: refreshBtn ? { title: refreshBtn.getAttribute('title'), disabled: refreshBtn.disabled } : null,
    hudHitTotal: hudHit.length,
    hudHitFailing: hudHit.filter((x) => !x.hitSelf),
    bodyMentionsConnectionFailed: (document.body.innerText || '').includes('连接失败'),
  };
})()
