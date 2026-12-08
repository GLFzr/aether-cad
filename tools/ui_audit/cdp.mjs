#!/usr/bin/env node
/**
 * AETHER-CAD · real-browser interaction audit driver (W9)
 * ============================================================================
 * Drives a real Chromium over the Chrome DevTools Protocol and records what a
 * human user would actually experience:
 *
 *   - `scan`   : enumerate every interactive control in a screen region, then
 *                hit-test it at its own pixels (`document.elementFromPoint`),
 *                report the topmost element / its ancestors / computed styles.
 *                This is how "the button is covered by something" is proved.
 *   - `click`  : dispatch *real* CDP mouse input (mouseMoved → mousePressed →
 *                mouseReleased, not `el.click()`), record the pointer/click
 *                event path, the DOM-state delta around the click, and
 *                before/after crops of the control.
 *   - `shot`   : one plain viewport screenshot (or a clip).
 *   - `eval`   : run an expression in the page and print its JSON value.
 *
 * No npm dependencies: Node >= 22 global `fetch` + `WebSocket` only.
 *
 * Usage
 *   node tools/ui_audit/cdp.mjs scan  --out docs/evidence/gui_waves/W9/x --scope appbar
 *   node tools/ui_audit/cdp.mjs click --out ... --scope appbar --each-reload
 *   node tools/ui_audit/cdp.mjs shot  --out .../full.png --url 'http://127.0.0.1:7878/?theme=light'
 *   node tools/ui_audit/cdp.mjs eval  --js 'document.title'
 *
 * Common flags
 *   --url <u>            page URL (default http://127.0.0.1:7878/?theme=light&sample=plate)
 *   --width/--height     viewport CSS px (default 1440x900)
 *   --dpr <n>            device scale factor (default 1)
 *   --scope <list>       comma list of: appbar,menubar,commandbar,statusbar,all
 *   --out <dir|file>     output directory (scan/click) or file (shot)
 *   --port <n>           remote-debugging port (default 9333)
 *   --settle <ms>        extra settle wait after load (default 1500)
 *   --chrome <path>      Chromium/Chrome executable
 *   --headed             run a visible window instead of --headless=new
 *
 * Exit code 0 = driver ran; the *audit verdict* lives in report.json.
 */
import { spawn, execFileSync } from "node:child_process";
import { mkdir, mkdtemp, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const DEFAULT_CHROME =
  process.env.AUDIT_CHROME || "C:/Program Files/Google/Chrome/Application/chrome.exe";

/* ────────────────────────────── CLI parsing ─────────────────────────────── */

function parseArgs(argv) {
  const out = { _: [] };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (!a.startsWith("--")) {
      out._.push(a);
      continue;
    }
    const key = a.slice(2);
    const next = argv[i + 1];
    if (next === undefined || next.startsWith("--")) {
      out[key] = true;
    } else {
      out[key] = next;
      i++;
    }
  }
  return out;
}

const args = parseArgs(process.argv.slice(2));
const command = args._[0];
if (!command) {
  console.error("usage: cdp.mjs <scan|click|shot|eval> [flags]");
  process.exit(2);
}

const URL_ =
  args.url || "http://127.0.0.1:7878/?theme=light&sample=plate";
const WIDTH = Number(args.width ?? 1440);
const HEIGHT = Number(args.height ?? 900);
const DPR = Number(args.dpr ?? 1);
const PORT = Number(args.port ?? 9333);
const SETTLE = Number(args.settle ?? 1500);
const CHROME = args.chrome || DEFAULT_CHROME;
const HEADED = Boolean(args.headed);

const SCOPE_SELECTORS = {
  appbar: ['[data-testid="appbar"]'],
  menubar: ['[data-testid="menubar"]'],
  commandbar: ['[data-testid="commandbar"]'],
  statusbar: ['[data-testid="statusbar"]'],
  all: [
    '[data-testid="appbar"]',
    '[data-testid="menubar"]',
    '[data-testid="commandbar"]',
    '[data-testid="statusbar"]',
  ],
};

function resolveScopes(spec) {
  const names = (spec || "all").split(",").map((s) => s.trim()).filter(Boolean);
  const sels = [];
  const keys = [];
  for (const n of names) {
    const list = SCOPE_SELECTORS[n];
    if (list) {
      sels.push(...list);
      keys.push(n);
    } else {
      // Any other token is treated as a raw CSS selector so callers can audit
      // arbitrary regions (docks, panels, HUD, dialogs) without editing this file.
      sels.push(n);
      keys.push(n);
    }
  }
  return { sels, keys };
}

/* ────────────────────────────── CDP client ──────────────────────────────── */

class Client {
  constructor(wsUrl) {
    this.ws = new WebSocket(wsUrl);
    this.seq = 0;
    this.waiters = new Map();
    this.listeners = new Map();
    this.ready = new Promise((resolve, reject) => {
      this.ws.onopen = () => resolve();
      this.ws.onerror = (e) => reject(new Error("ws error: " + (e?.message || e)));
    });
    this.ws.onmessage = (ev) => {
      const raw = typeof ev.data === "string" ? ev.data : Buffer.from(ev.data).toString();
      let msg;
      try {
        msg = JSON.parse(raw);
      } catch {
        return;
      }
      if (msg.id != null && this.waiters.has(msg.id)) {
        const { resolve, reject } = this.waiters.get(msg.id);
        this.waiters.delete(msg.id);
        if (msg.error) reject(new Error(`${msg.error.message} (${JSON.stringify(msg.error.data ?? "")})`));
        else resolve(msg.result);
        return;
      }
      if (msg.method) {
        for (const fn of this.listeners.get(msg.method) || []) fn(msg.params);
      }
    };
  }

  async send(method, params = {}, timeoutMs = 30000) {
    await this.ready;
    const id = ++this.seq;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.waiters.delete(id);
        reject(new Error(`CDP timeout: ${method}`));
      }, timeoutMs);
      this.waiters.set(id, {
        resolve: (v) => {
          clearTimeout(timer);
          resolve(v);
        },
        reject: (e) => {
          clearTimeout(timer);
          reject(e);
        },
      });
      this.ws.send(JSON.stringify({ id, method, params }));
    });
  }

  once(method) {
    return new Promise((resolve) => {
      const entry = { fn: (p) => {
        this.listeners.set(method, (this.listeners.get(method) || []).filter((f) => f !== entry.fn));
        resolve(p);
      } };
      const list = this.listeners.get(method) || [];
      list.push(entry.fn);
      this.listeners.set(method, list);
    });
  }

  close() {
    try {
      this.ws.close();
    } catch {
      /* ignore */
    }
  }
}

/* ────────────────────────────── browser boot ────────────────────────────── */

const APP_MODE = Boolean(args.app) || args.mode === "app";
const ATTACH = Boolean(args.attach);
const REAL_POINTER = Boolean(args["real-pointer"]);
const PWSH =
  process.env.AUDIT_PWSH ||
  "C:/Windows/System32/WindowsPowerShell/v1.0/powershell.exe";

/** Inject one physical OS click (or just move the cursor) via os_click.ps1. */
function osClick(x, y, { moveOnly = false } = {}) {
  const script = path.resolve("tools/ui_audit/os_click.ps1");
  const argv = [
    "-NoProfile",
    "-NonInteractive",
    "-ExecutionPolicy",
    "Bypass",
    "-File",
    script,
    "-X",
    String(Math.round(x)),
    "-Y",
    String(Math.round(y)),
  ];
  if (moveOnly) argv.push("-MoveOnly");
  const out = execFileSync(PWSH, argv, { encoding: "utf8", timeout: 30000 });
  const line = out.trim().split(/\r?\n/).filter(Boolean).pop() || "{}";
  try {
    return JSON.parse(line);
  } catch {
    return { raw: line };
  }
}

const HOVER_JS = `(() => {
  const chain = Array.from(document.querySelectorAll(":hover"))
    .map((el) => (el.dataset && el.dataset.testid) || el.tagName.toLowerCase())
    .slice(0, 12);
  return { chain, activeTestid: document.activeElement && document.activeElement.dataset ? (document.activeElement.dataset.testid || document.activeElement.tagName.toLowerCase()) : null };
})()`;

async function launchBrowser() {
  if (ATTACH) {
    // Attach to an already-running Chromium (e.g. the real `--app` window the
    // desktop shell opens). Never kills it.
    let version = null;
    for (let i = 0; i < 100 && !version; i++) {
      try {
        const res = await fetch(`http://127.0.0.1:${PORT}/json/version`, {
          signal: AbortSignal.timeout(1000),
        });
        if (res.ok) version = await res.json();
      } catch {
        /* keep polling */
      }
      if (!version) await sleep(200);
    }
    if (!version) throw new Error(`no DevTools endpoint on :${PORT} to attach to`);
    let target = null;
    for (let i = 0; i < 60 && !target; i++) {
      const list = await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json();
      target = list.find((t) => t.type === "page" && t.url && t.url.startsWith("http"));
      if (!target) await sleep(250);
    }
    if (!target) throw new Error("no http page target to attach to");
    return { proc: null, profile: null, version, target };
  }
  const profile = await mkdtemp(path.join(tmpdir(), "aether-audit-"));
  const argv = [
    HEADED || APP_MODE ? "--headless=false" : "--headless=new",
    `--remote-debugging-port=${PORT}`,
    `--user-data-dir=${profile}`,
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-extensions",
    "--mute-audio",
    "--hide-scrollbars",
    `--window-size=${WIDTH},${HEIGHT}`,
    ...(args["start-maximized"] ? ["--start-maximized"] : []),
    ...(APP_MODE ? [`--app=${URL_}`, "--window-position=20,20"] : []),
    "--use-gl=angle",
    "--use-angle=swiftshader",
    "--enable-unsafe-swiftshader",
    "--disable-background-timer-throttling",
    "--disable-renderer-backgrounding",
    "--disable-backgrounding-occluded-windows",
    "--force-color-profile=srgb",
    "about:blank",
  ];
  const proc = spawn(CHROME, argv, { stdio: ["ignore", "pipe", "pipe"] });
  let stderr = "";
  proc.stderr.on("data", (d) => {
    stderr += d.toString();
    if (stderr.length > 200000) stderr = stderr.slice(-100000);
  });
  proc.on("error", () => {});

  // Wait for the DevTools HTTP endpoint.
  let version = null;
  for (let i = 0; i < 150; i++) {
    try {
      const res = await fetch(`http://127.0.0.1:${PORT}/json/version`, {
        signal: AbortSignal.timeout(1000),
      });
      if (res.ok) {
        version = await res.json();
        break;
      }
    } catch {
      /* keep polling */
    }
    await sleep(100);
  }
  if (!version) {
    proc.kill();
    throw new Error(`Chrome did not expose DevTools on :${PORT}\n${stderr.slice(-4000)}`);
  }

  // Open (or attach to) the page target we own.
  let target = null;
  if (APP_MODE) {
    for (let i = 0; i < 60 && !target; i++) {
      try {
        const res = await fetch(`http://127.0.0.1:${PORT}/json/list`, { signal: AbortSignal.timeout(1000) });
        if (res.ok) {
          const list = await res.json();
          const page = list.find((t) => t.type === "page" && t.url && t.url.startsWith("http"));
          if (page) target = page;
        }
      } catch {
        /* retry */
      }
      if (!target) await sleep(250);
    }
  } else {
    for (let i = 0; i < 30 && !target; i++) {
      try {
        const res = await fetch(`http://127.0.0.1:${PORT}/json/new?about:blank`, { method: "PUT" });
        if (res.ok) target = await res.json();
      } catch {
        /* retry */
      }
      if (!target) await sleep(100);
    }
  }
  if (!target) {
    proc.kill();
    throw new Error(`could not obtain a page target (appMode=${APP_MODE})`);
  }
  return { proc, profile, version, target };
}

/* ────────────────────────────── page helpers ────────────────────────────── */

const INSTRUMENTATION = `(() => {
  if (window.__auditState) return "already";
  const state = { events: [], installedAt: Date.now() };
  window.__auditState = state;
  const describe = (el) => {
    if (!el || !el.tagName) return null;
    return {
      tag: el.tagName.toLowerCase(),
      testid: el.dataset ? (el.dataset.testid || null) : null,
      role: el.getAttribute ? el.getAttribute("role") : null,
      id: el.id || null,
    };
  };
  const rec = (phase) => (e) => {
    const t = e.target;
    state.events.push({
      phase,
      type: e.type,
      at: Math.round(performance.now()),
      target: describe(t),
      path: (e.composedPath ? e.composedPath() : []).slice(0, 8).map(describe).filter(Boolean),
      defaultPrevented: e.defaultPrevented,
    });
  };
  for (const ev of ["pointerdown", "pointerup", "mousedown", "mouseup", "click"]) {
    document.addEventListener(ev, rec("capture"), true);
  }
  return "ok";
})()`;

async function evaluate(client, expression, { awaitPromise = false, userGesture = true } = {}) {
  const r = await client.send("Runtime.evaluate", {
    expression,
    returnByValue: true,
    awaitPromise,
    userGesture,
  });
  if (r.exceptionDetails) {
    const d = r.exceptionDetails;
    throw new Error("page JS error: " + (d.exception?.description || d.text));
  }
  return r.result?.value;
}

async function waitFor(client, expression, timeoutMs = 20000) {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    try {
      if (await evaluate(client, `!!(${expression})`)) return true;
    } catch {
      /* page may be navigating */
    }
    await sleep(120);
  }
  throw new Error(`waitFor timeout: ${expression}`);
}

async function navigate(client, url) {
  const loaded = client.once("Page.loadEventFired");
  await client.send("Page.navigate", { url });
  await Promise.race([loaded, sleep(25000)]);
  await waitFor(client, 'document.querySelector(\'[data-testid="app-shell"]\')', 25000);
  await sleep(SETTLE);
  await evaluate(client, INSTRUMENTATION);
}

async function screenshot(client, file, clip) {
  const params = { format: "png", fromSurface: true };
  if (clip) {
    params.clip = {
      x: Math.max(0, clip.x),
      y: Math.max(0, clip.y),
      width: Math.max(1, clip.width),
      height: Math.max(1, clip.height),
      scale: clip.scale ?? 2,
    };
    params.captureBeyondViewport = true;
  }
  const { data } = await client.send("Page.captureScreenshot", params);
  await writeFile(file, Buffer.from(data, "base64"));
  return file.split(path.sep).join("/");
}

const COLLECT_JS = `
((scopes, opts) => {
  const scopeSel = scopes.join(",");
  const roots = Array.from(document.querySelectorAll(scopeSel));
  const inScope = (el) => roots.some((r) => r === el || r.contains(el));
  const rectOf = (el) => {
    const r = el.getBoundingClientRect();
    return { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) };
  };
  const describe = (el, depth) => {
    if (!el || !el.tagName) return null;
    let n = el, d = 0, out = [];
    while (n && n.tagName && d < depth) {
      let cs = null;
      try { cs = getComputedStyle(n); } catch { cs = null; }
      const r = n.getBoundingClientRect();
      out.push({
        tag: n.tagName.toLowerCase(),
        testid: n.dataset ? (n.dataset.testid || null) : null,
        role: n.getAttribute ? n.getAttribute("role") : null,
        cls: n.className && typeof n.className === "string" ? n.className.slice(0, 160) : null,
        position: cs ? cs.position : null,
        zIndex: cs ? cs.zIndex : null,
        pointerEvents: cs ? cs.pointerEvents : null,
        opacity: cs ? cs.opacity : null,
        visibility: cs ? cs.visibility : null,
        display: cs ? cs.display : null,
        background: cs ? cs.backgroundColor : null,
        rect: { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) },
      });
      n = n.parentElement; d++;
    }
    return out;
  };
  const CONTROL_SEL = [
    "button", "a[href]", "input", "select", "textarea",
    "[role=button]", "[role=menuitem]", "[role=menuitemradio]", "[role=tab]",
    "[role=treeitem]", "[role=option]", "[role=slider]", "[role=switch]",
    "[tabindex]", "[data-testid]"
  ].join(",");
  const seen = new Set();
  const controls = [];
  for (const root of roots) {
    for (const el of root.querySelectorAll(CONTROL_SEL)) {
      if (seen.has(el) || !inScope(el)) continue;
      seen.add(el);
      const cs = getComputedStyle(el);
      const r = el.getBoundingClientRect();
      const testid = el.dataset ? (el.dataset.testid || null) : null;
      const interactive = /^(button|a|input|select|textarea)$/.test(el.tagName.toLowerCase()) ||
        ["button","menuitem","menuitemradio","tab","treeitem","option","slider","switch"].includes(el.getAttribute("role")) ||
        el.hasAttribute("tabindex");
      if (!interactive && !testid) continue;
      const visible = r.width > 0 && r.height > 0 && cs.visibility !== "hidden" && cs.display !== "none";
      const center = { x: r.x + r.width / 2, y: r.y + r.height / 2 };
      let hit = null, chain = [], coveredCount = 0, points = [];
      if (visible) {
        const fracs = [[0.5,0.5],[0.25,0.25],[0.75,0.25],[0.25,0.75],[0.75,0.75]];
        for (const [fx, fy] of fracs) {
          const px = r.x + r.width * fx, py = r.y + r.height * fy;
          const h = document.elementFromPoint(px, py);
          const contained = !!h && (h === el || el.contains(h));
          if (contained) coveredCount++;
          points.push({ fx, fy, x: Math.round(px), y: Math.round(py), contained,
            hitTag: h ? h.tagName.toLowerCase() : null,
            hitTestid: h && h.dataset ? (h.dataset.testid || null) : null });
        }
        hit = document.elementFromPoint(center.x, center.y);
        chain = describe(hit, 7);
      }
      controls.push({
        id: testid || el.getAttribute("aria-label") || el.id || el.tagName.toLowerCase() + "#" + controls.length,
        testid,
        tag: el.tagName.toLowerCase(),
        role: el.getAttribute("role"),
        ariaLabel: el.getAttribute("aria-label"),
        title: el.getAttribute("title"),
        text: (el.innerText || el.value || "").replace(/\\s+/g, " ").trim().slice(0, 80),
        disabled: !!el.disabled || el.getAttribute("aria-disabled") === "true",
        visible,
        rect: rectOf(el),
        center: { x: Math.round(center.x), y: Math.round(center.y) },
        selfPointerEvents: cs.pointerEvents,
        hitAtCenter: hit ? { tag: hit.tagName.toLowerCase(), testid: hit && hit.dataset ? (hit.dataset.testid || null) : null } : null,
        hitContainsSelf: !!hit && (hit === el || el.contains(hit)),
        selfContainsHit: !!hit && hit.contains(el),
        pointsContained: coveredCount,
        pointTotal: points.length,
        occluderChain: chain,
        points,
        scope: (roots.find((r) => r.contains(el)) || {}).dataset ? (roots.find((r) => r.contains(el)) || {}).dataset.testid : null
      });
    }
  }
  return {
    url: location.href,
    viewport: { w: innerWidth, h: innerHeight, dpr: devicePixelRatio },
    scroll: { x: scrollX, y: scrollY },
    roots: roots.map((r) => ({ testid: r.dataset ? r.dataset.testid : null, rect: rectOf(r) })),
    controls,
    counts: { controls: controls.length, invisible: controls.filter((c) => !c.visible).length,
      fullyCovered: controls.filter((c) => c.visible && c.pointsContained === 0).length,
      partiallyCovered: controls.filter((c) => c.visible && c.pointsContained > 0 && c.pointsContained < c.pointTotal).length },
  };
})`;

const DOM_SIG_JS = `(() => {
  const ids = Array.from(document.querySelectorAll("[data-testid]")).map(n => n.dataset.testid).sort();
  const overlays = Array.from(document.querySelectorAll("[role=menu],[role=dialog],[role=alertdialog],[role=listbox],[role=tooltip]"))
    .map(n => ({ role: n.getAttribute("role"), testid: n.dataset ? n.dataset.testid : null,
                 label: n.getAttribute("aria-label") }));
  return {
    testids: ids,
    overlays,
    activeTestid: document.activeElement && document.activeElement.dataset ? (document.activeElement.dataset.testid || document.activeElement.tagName.toLowerCase()) : null,
    theme: document.documentElement.getAttribute("data-theme"),
    locale: document.documentElement.getAttribute("lang"),
    statusText: (document.querySelector("[data-testid=status-message]") || {}).textContent || null,
    toastCount: document.querySelectorAll("[data-testid^=toast],[data-testid*=toast]").length,
    bodyTextHash: (s => { let h = 0; for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) | 0; return h; })(document.body.innerText || ""),
    textLen: (document.body.innerText || "").length,
  };
})()`;

const OVERLAY_DIAG_JS = `(() => {
  const nodes = Array.from(document.querySelectorAll("[role=menu],[role=dialog],[role=listbox],[role=alertdialog]"));
  const describe = (el) => {
    const cs = getComputedStyle(el);
    const r = el.getBoundingClientRect();
    const cx = r.x + r.width / 2, cy = r.y + r.height / 2;
    const hit = document.elementFromPoint(cx, cy);
    const hitsSelf = !!hit && (hit === el || el.contains(hit));
    // Walk the ancestor chain of the topmost node at the overlay centre.
    let n = hit, chain = [], d = 0;
    while (n && n.tagName && d < 6) {
      const c2 = getComputedStyle(n);
      chain.push({ tag: n.tagName.toLowerCase(), testid: n.dataset ? (n.dataset.testid || null) : null,
                   position: c2.position, zIndex: c2.zIndex, pointerEvents: c2.pointerEvents });
      n = n.parentElement; d++;
    }
    return {
      role: el.getAttribute("role"),
      testid: el.dataset ? (el.dataset.testid || null) : null,
      label: el.getAttribute("aria-label"),
      rect: { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) },
      opacity: cs.opacity, visibility: cs.visibility, display: cs.display,
      position: cs.position, zIndex: cs.zIndex, transform: cs.transform,
      inViewport: r.width > 0 && r.height > 0 && r.bottom > 0 && r.right > 0 && r.top < innerHeight && r.left < innerWidth,
      hitAtCenter: hit ? { tag: hit.tagName.toLowerCase(), testid: hit.dataset ? (hit.dataset.testid || null) : null, role: hit.getAttribute("role") } : null,
      hitsSelf,
      topmostChain: chain,
    };
  };
  return nodes.map(describe);
})()`;

function diffSig(before, after) {
  const beforeSet = new Set(before.testids);
  const afterSet = new Set(after.testids);
  const added = after.testids.filter((t) => !beforeSet.has(t));
  const removed = before.testids.filter((t) => !afterSet.has(t));
  return {
    addedTestids: added.slice(0, 40),
    removedTestids: removed.slice(0, 40),
    overlayBefore: before.overlays.length,
    overlayAfter: after.overlays.length,
    overlaysAfter: after.overlays.slice(0, 12),
    activeChanged: before.activeTestid !== after.activeTestid
      ? { before: before.activeTestid, after: after.activeTestid }
      : null,
    themeChanged: before.theme !== after.theme ? { before: before.theme, after: after.theme } : null,
    localeChanged: before.locale !== after.locale ? { before: before.locale, after: after.locale } : null,
    textChanged: before.bodyTextHash !== after.bodyTextHash,
    textLenDelta: after.textLen - before.textLen,
  };
}

/* ────────────────────────────── main commands ───────────────────────────── */

async function withBrowser(fn) {
  const browser = await launchBrowser();
  const client = new Client(browser.target.webSocketDebuggerUrl);
  try {
    await client.send("Page.enable");
    await client.send("Runtime.enable");
    if (!APP_MODE) {
      await client.send("Emulation.setDeviceMetricsOverride", {
        width: WIDTH,
        height: HEIGHT,
        deviceScaleFactor: DPR,
        mobile: false,
      });
    }
    return await fn(client);
  } finally {
    client.close();
    try {
      browser.proc.kill();
    } catch {
      /* ignore */
    }
  }
}

async function cmdScan(client) {
  const outDir = path.resolve(args.out || "docs/evidence/gui_waves/W9/scan");
  await mkdir(outDir, { recursive: true });
  const { sels, keys } = resolveScopes(args.scope);
  await navigate(client, URL_);

  const collected = await evaluate(
    client,
    `${COLLECT_JS}(${JSON.stringify(sels)}, ${JSON.stringify({})})`,
  );
  // Per-control crop (2x) so a human/reviewer can SEE the pixels being hit-tested.
  const shots = [];
  if (args["no-shots"] !== true) {
    for (const c of collected.controls) {
      if (!c.visible) continue;
      const file = path.join(
        outDir,
        `${String(shots.length + 1).padStart(2, "0")}--${(c.testid || c.id).replace(/[^a-zA-Z0-9_.-]/g, "_")}.png`,
      );
      await screenshot(client, file, {
        x: c.rect.x - 6,
        y: c.rect.y - 6,
        width: c.rect.w + 12,
        height: c.rect.h + 12,
        scale: 4,
      });
      shots.push(file);
    }
    await screenshot(client, path.join(outDir, "full--light.png"));
  }
  const report = {
    kind: "scan",
    url: collected.url,
    viewport: collected.viewport,
    scopes: keys,
    generatedAt: new Date().toISOString(),
    counts: collected.counts,
    roots: collected.roots,
    controls: collected.controls,
    screenshots: shots.map((s) => path.relative(outDir, s).split(path.sep).join("/")),
  };
  await writeFile(path.join(outDir, "scan.json"), JSON.stringify(report, null, 2));
  printSummary("scan", report);
}

async function cmdClick(client) {
  const outDir = path.resolve(args.out || "docs/evidence/gui_waves/W9/click");
  const shotDir = path.join(outDir, "shots");
  await mkdir(shotDir, { recursive: true });
  const { sels, keys } = resolveScopes(args.scope);
  const eachReload = args["each-reload"] !== false && args["no-reload"] !== true;
  const only = args.only ? String(args.only).split(",").map((s) => s.trim()) : null;

  await navigate(client, URL_);
  let scan = await evaluate(client, `${COLLECT_JS}(${JSON.stringify(sels)}, {})`);
  let controls = scan.controls.filter((c) => c.visible && !c.disabled);
  if (only) controls = controls.filter((c) => only.includes(c.testid) || only.includes(c.id));

  const results = [];
  let index = 0;
  for (const c of controls) {
    index++;
    if (eachReload) {
      // Reset the whole app state so one open menu cannot mask the next control.
      await navigate(client, URL_);
      const fresh = await evaluate(client, `${COLLECT_JS}(${JSON.stringify(sels)}, {})`);
      const match = fresh.controls.find((f) => (f.testid && f.testid === c.testid) || f.id === c.id);
      if (!match) {
        results.push({ ...c, click: { skipped: "control disappeared after reload" } });
        continue;
      }
      Object.assign(c, match);
      if (!c.visible) {
        results.push({ ...c, click: { skipped: "invisible after reload" } });
        continue;
      }
    }
    const slug = (c.testid || c.id).replace(/[^a-zA-Z0-9_.-]/g, "_");
    const prefix = `${String(index).padStart(2, "0")}--${slug}`;
    const beforeSig = await evaluate(client, DOM_SIG_JS);
    await evaluate(client, "window.__auditState && (window.__auditState.events.length = 0); true");
    const beforeShot = await screenshot(client, path.join(shotDir, `${prefix}__before.png`), {
      x: c.rect.x - 10, y: c.rect.y - 10, width: c.rect.w + 20, height: Math.max(c.rect.h + 20, 40), scale: 4,
    });
    let hover = null;
    let osInfo = null;
    if (REAL_POINTER) {
      const pageDpr = Number(await evaluate(client, "devicePixelRatio")) || 1;
      const scale = Number(args["os-dpr"] ?? pageDpr);
      let ox = args["content-x"] === undefined ? null : Number(args["content-x"]);
      let oy = args["content-y"] === undefined ? null : Number(args["content-y"]);
      if (ox === null || oy === null) {
        // Derive the page's physical origin from Chrome's own window geometry:
        // the frame's left/bottom borders are symmetric, the title bar is not.
        const g = await evaluate(
          client,
          `({ sx: window.screenX, sy: window.screenY, ow: outerWidth, oh: outerHeight, iw: innerWidth, ih: innerHeight, dpr: devicePixelRatio })`,
        );
        const d = g.dpr || 1;
        ox = ox === null ? Math.round(g.sx * d + ((g.ow - g.iw) * d) / 2) : ox;
        oy = oy === null ? Math.round((g.sy + (g.oh - g.ih)) * d) : oy;
      }
      const px = ox + c.center.x * scale;
      const py = oy + c.center.y * scale;
      osInfo = { px: Math.round(px), py: Math.round(py), scale, origin: { x: ox, y: oy } };
      osInfo.move = osClick(px, py, { moveOnly: true });
      hover = await evaluate(client, HOVER_JS);
      osInfo.click = osClick(px, py);
      await sleep(Number(args["after-wait"] ?? 700));
    } else {
      await client.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: c.center.x, y: c.center.y, button: "none", buttons: 0 });
      await sleep(30);
      await client.send("Input.dispatchMouseEvent", { type: "mousePressed", x: c.center.x, y: c.center.y, button: "left", buttons: 1, clickCount: 1 });
      await sleep(40);
      await client.send("Input.dispatchMouseEvent", { type: "mouseReleased", x: c.center.x, y: c.center.y, button: "left", buttons: 0, clickCount: 1 });
      await sleep(Number(args["after-wait"] ?? 450));
    }
    const events = await evaluate(client, "window.__auditState ? window.__auditState.events.slice(0, 40) : []");
    const afterSig = await evaluate(client, DOM_SIG_JS);
    const overlayDiag = await evaluate(client, OVERLAY_DIAG_JS);
    let overlayShot = null;
    if (overlayDiag.length > 0 && args["no-overlay-shot"] !== true) {
      overlayShot = await screenshot(client, path.join(shotDir, `${prefix}__overlay.png`));
    }
    const afterShot = await screenshot(client, path.join(shotDir, `${prefix}__after.png`), {
      x: c.rect.x - 10, y: c.rect.y - 10, width: c.rect.w + 20, height: Math.max(c.rect.h + 20, 40), scale: 4,
    });
    // A wider "what appeared" crop: the region under + below the control.
    const wideShot = await screenshot(client, path.join(shotDir, `${prefix}__effect.png`), {
      x: Math.max(0, c.rect.x - 260),
      y: Math.max(0, c.rect.y - 20),
      width: Math.min(WIDTH, 640),
      height: Math.min(HEIGHT - Math.max(0, c.rect.y - 20), 420),
      scale: 2,
    });
    const delivered = events.some((e) =>
      ["pointerdown", "mousedown", "click"].includes(e.type) &&
      e.path && e.path.some((p) => (c.testid && p.testid === c.testid) || (p.tag === c.tag && p.testid === c.testid)) ||
      (e.target && c.testid && e.target.testid === c.testid),
    );
    results.push({
      ...c,
      click: {
        delivered,
        realPointer: REAL_POINTER,
        osInfo,
        hover,
        events,
        overlayDiag,
        overlayScreenshot: overlayShot ? path.relative(outDir, overlayShot).split(path.sep).join("/") : null,
        sigDelta: diffSig(beforeSig, afterSig),
        beforeSig: { theme: beforeSig.theme, testids: beforeSig.testids.length },
        screenshots: {
          before: path.relative(outDir, beforeShot).split(path.sep).join("/"),
          after: path.relative(outDir, afterShot).split(path.sep).join("/"),
          effect: path.relative(outDir, wideShot).split(path.sep).join("/"),
        },
      },
    });
  }
  const actualViewport = await evaluate(
    client,
    "({ w: innerWidth, h: innerHeight, dpr: devicePixelRatio })",
  );
  const report = {
    kind: "click",
    url: URL_,
    viewport: actualViewport,
    scopes: keys,
    eachReload,
    generatedAt: new Date().toISOString(),
    results,
    verdicts: {
      total: results.length,
      delivered: results.filter((r) => r.click.delivered).length,
      blocked: results.filter((r) => !r.click.delivered).length,
      noVisibleEffect: results.filter((r) => r.click.delivered && !r.click.sigDelta.textChanged &&
        !r.click.sigDelta.addedTestids.length && !r.click.sigDelta.overlayAfter && !r.click.sigDelta.activeChanged).length,
    },
  };
  await writeFile(path.join(outDir, "click.json"), JSON.stringify(report, null, 2));
  printSummary("click", report);
}

function printSummary(kind, report) {
  const lines = [];
  if (kind === "scan") {
    lines.push(`scan: ${report.counts.controls} controls in [${report.scopes.join(",")}]`);
    const bad = report.controls.filter((c) => c.visible && !c.hitContainsSelf);
    lines.push(`  blocked (elementFromPoint at centre is not the control): ${bad.length}`);
    for (const c of bad.slice(0, 20)) {
      const top = (c.occluderChain && c.occluderChain[0]) || {};
      lines.push(`   - ${c.testid || c.id}: hit=${top.tag}${top.testid ? "[" + top.testid + "]" : ""} pe=${top.pointerEvents} z=${top.zIndex} rect=${JSON.stringify(top.rect)}`);
    }
  } else {
    lines.push(`click: ${report.verdicts.total} controls, delivered=${report.verdicts.delivered}, blocked=${report.verdicts.blocked}, deliveredWithoutVisibleEffect=${report.verdicts.noVisibleEffect}`);
    for (const r of report.results.filter((x) => !x.click.delivered).slice(0, 20)) {
      lines.push(`   BLOCKED ${r.testid || r.id} centre=(${r.center.x},${r.center.y})`);
    }
  }
  console.log(lines.join("\n"));
}

/* ─────────────────────── scripted interaction sequences ─────────────────── */

const CLICK_TARGET_JS = (selector) => `(() => {
  const el = document.querySelector(${JSON.stringify(selector)});
  if (!el) return null;
  const r = el.getBoundingClientRect();
  const cx = r.x + r.width / 2, cy = r.y + r.height / 2;
  const hit = document.elementFromPoint(cx, cy);
  return {
    rect: { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) },
    center: { x: Math.round(cx), y: Math.round(cy) },
    hitSelf: !!hit && (hit === el || el.contains(hit)),
    hit: hit ? { tag: hit.tagName.toLowerCase(), testid: hit.dataset ? (hit.dataset.testid || null) : null } : null,
    disabled: !!el.disabled || el.getAttribute("aria-disabled") === "true",
    text: (el.innerText || "").replace(/\\s+/g, " ").trim().slice(0, 60),
  };
})()`;

const TEXT_TARGET_JS = (text, scope) => `(() => {
  const text = ${JSON.stringify(text)};
  const scope = ${JSON.stringify(scope || null)};
  const roots = scope ? [document.querySelector(scope)].filter(Boolean) : [document];
  for (const root of roots) {
    const candidates = Array.from(root.querySelectorAll("button,[role=menuitem],[role=menuitemradio],[role=option],a[href],[data-testid]"));
    const el = candidates.find((candidate) => {
      const label = ((candidate.getAttribute && candidate.getAttribute("aria-label")) || candidate.innerText || "").replace(/\\s+/g, " ").trim();
      return label.startsWith(text) || label.includes(text);
    });
    if (el) {
      const r = el.getBoundingClientRect();
      const cx = r.x + r.width / 2, cy = r.y + r.height / 2;
      const hit = document.elementFromPoint(cx, cy);
      return {
        rect: { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) },
        center: { x: Math.round(cx), y: Math.round(cy) },
        hitSelf: !!hit && (hit === el || el.contains(hit)),
        hit: hit ? { tag: hit.tagName.toLowerCase(), testid: hit.dataset ? (hit.dataset.testid || null) : null } : null,
        disabled: !!el.disabled || el.getAttribute("aria-disabled") === "true",
        text: ((el.innerText || "").replace(/\\s+/g, " ").trim()).slice(0, 60),
      };
    }
  }
  return null;
})()`;

const VIRTUAL_KEYS = {
  Escape: 27, Enter: 13, Tab: 9, ArrowDown: 40, ArrowUp: 38, ArrowLeft: 37, ArrowRight: 39,
  Home: 36, End: 35, PageUp: 33, PageDown: 34, Backspace: 8, Delete: 46, " ": 32,
  Meta: 91, Shift: 16, Control: 17, Alt: 18,
};

const KEY_MODIFIERS = { Alt: 1, Control: 2, Meta: 4, Shift: 8 };

function modifierMask(list) {
  return (list || []).reduce((m, name) => m | (KEY_MODIFIERS[name] ?? 0), 0);
}

/**
 * Run a JSON interaction script. Each step is one honest user action; every
 * step records machine evidence (hit test, delivered pointer events, DOM
 * signature / panel stacking diagnostics, screenshots, expectation results).
 *
 *   { "steps": [
 *     { "op": "click", "testid": "menubar-file" },
 *     { "op": "wait", "ms": 400 },
 *     { "op": "overlay" },
 *     { "op": "shot", "name": "file-menu-open" },
 *     { "op": "click", "testid": "menuitem-new", "expect": "document.querySelector('[role=menu]')" },
 *     { "op": "key", "key": "Escape" },
 *     { "op": "eval", "js": "document.querySelectorAll('[role=menu]').length", "expect": "document.querySelectorAll('[role=menu]').length === 0" }
 *   ] }
 */
async function cmdSeq(client) {
  const outDir = path.resolve(args.out || "docs/evidence/gui_waves/W9/seq");
  const shotDir = path.join(outDir, "shots");
  await mkdir(shotDir, { recursive: true });
  const planPath = args.plan || args["plan-file"];
  if (!planPath) throw new Error("seq requires --plan <file.json>");
  const plan = JSON.parse(
    await (await import("node:fs/promises")).readFile(String(planPath), "utf8"),
  );
  const url = plan.url || URL_;
  await navigate(client, url);
  const results = [];
  let index = 0;
  for (const step of plan.steps || []) {
    index++;
    const label = String(step.name || `${step.op}-${index}`).replace(/[^a-zA-Z0-9_.-]/g, "_");
    const entry = { index, op: step.op, label, note: step.note ?? null };
    try {
      if (step.op === "wait") {
        await sleep(Number(step.ms ?? 300));
      } else if (step.op === "click" || step.op === "rclick") {
        const selector =
          step.selector || (step.testid ? `[data-testid="${step.testid}"]` : null);
        let x;
        let y;
        if (step.text) {
          const info = await evaluate(client, TEXT_TARGET_JS(step.text, step.scope));
          entry.target = info;
          if (!info) throw new Error(`text target not found: ${step.text}`);
          x = info.center.x;
          y = info.center.y;
        } else if (selector) {
          const info = await evaluate(client, CLICK_TARGET_JS(selector));
          entry.target = info;
          if (!info) throw new Error(`selector not found: ${selector}`);
          x = info.center.x;
          y = info.center.y;
        } else if (step.x != null && step.y != null) {
          x = Number(step.x);
          y = Number(step.y);
        } else throw new Error("click needs testid/selector or x/y");
        const right = step.op === "rclick";
        await evaluate(client, "window.__auditState && (window.__auditState.events.length = 0); true");
        await client.send("Input.dispatchMouseEvent", { type: "mouseMoved", x, y, button: "none", buttons: 0 });
        await sleep(25);
        await client.send("Input.dispatchMouseEvent", {
          type: "mousePressed",
          x,
          y,
          button: right ? "right" : "left",
          buttons: right ? 2 : 1,
          clickCount: 1,
        });
        await sleep(35);
        await client.send("Input.dispatchMouseEvent", {
          type: "mouseReleased",
          x,
          y,
          button: right ? "right" : "left",
          buttons: 0,
          clickCount: 1,
        });
        await sleep(Number(step.wait ?? plan.afterClick ?? 500));
        entry.events = await evaluate(client, "window.__auditState ? window.__auditState.events.slice(0, 30) : []");
        entry.delivered = (entry.events || []).some((e) => e.type === "click");
      } else if (step.op === "hover") {
        const selector = step.selector || (step.testid ? `[data-testid="${step.testid}"]` : null);
        const info = await evaluate(client, CLICK_TARGET_JS(selector));
        entry.target = info;
        if (!info) throw new Error(`selector not found: ${selector}`);
        await client.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: info.center.x, y: info.center.y, button: "none", buttons: 0 });
        await sleep(Number(step.wait ?? 600));
      } else if (step.op === "type") {
        await client.send("Input.insertText", { text: String(step.text ?? "") });
        await sleep(Number(step.wait ?? 200));
      } else if (step.op === "key") {
        const key = String(step.key);
        const payload = {
          key,
          code: step.code || key,
          windowsVirtualKeyCode: VIRTUAL_KEYS[key] ?? 0,
          nativeVirtualKeyCode: VIRTUAL_KEYS[key] ?? 0,
          modifiers: modifierMask(step.modifiers),
        };
        await client.send("Input.dispatchKeyEvent", { type: "keyDown", ...payload });
        await client.send("Input.dispatchKeyEvent", { type: "keyUp", ...payload });
        await sleep(Number(step.wait ?? 250));
      } else if (step.op === "shot") {
        const file = path.join(shotDir, `${String(index).padStart(2, "0")}--${label}.png`);
        await screenshot(client, file, step.clip);
        entry.screenshot = path.relative(outDir, file).split(path.sep).join("/");
      } else if (step.op === "eval") {
        entry.value = await evaluate(client, String(step.js), { awaitPromise: true });
      } else if (step.op === "sig") {
        entry.value = await evaluate(client, DOM_SIG_JS);
      } else if (step.op === "overlay") {
        entry.value = await evaluate(client, OVERLAY_DIAG_JS);
      } else if (step.op === "scroll") {
        await evaluate(client, `window.scrollTo(${Number(step.x ?? 0)}, ${Number(step.y ?? 0)})`);
        await sleep(120);
      } else {
        throw new Error(`unknown op "${step.op}"`);
      }
      if (step.expect) {
        entry.expect = {
          expression: step.expect,
          value: await evaluate(client, `!!(${step.expect})`),
        };
      }
    } catch (err) {
      entry.error = err.message;
    }
    results.push(entry);
  }
  const report = {
    kind: "seq",
    url,
    plan: planPath,
    generatedAt: new Date().toISOString(),
    failed: results.filter((r) => r.error || (r.expect && r.expect.value === false)).length,
    steps: results,
  };
  await writeFile(path.join(outDir, "sequence.json"), JSON.stringify(report, null, 2));
  console.log(`seq: ${results.length} steps, failed=${report.failed}`);
}

async function cmdShot(client) {
  const file = path.resolve(args.out || "screenshot.png");
  await navigate(client, URL_);
  await screenshot(client, file);
  console.log("wrote " + file);
}

async function cmdEval(client) {
  if (!args["no-nav"]) await navigate(client, URL_);
  const expr = args["js-file"]
    ? await (await import("node:fs/promises")).readFile(String(args["js-file"]), "utf8")
    : String(args.js);
  const value = await evaluate(client, String(expr), { awaitPromise: true });
  console.log(JSON.stringify(value, null, 2));
}

/* ────────────────────────────────── run ─────────────────────────────────── */

try {
  await withBrowser(async (client) => {
    if (command === "scan") return cmdScan(client);
    if (command === "click") return cmdClick(client);
    if (command === "seq") return cmdSeq(client);
    if (command === "shot") return cmdShot(client);
    if (command === "eval") return cmdEval(client);
    throw new Error(`unknown command "${command}"`);
  });
  process.exit(0);
} catch (err) {
  console.error(`[ui_audit] ${command} failed: ${err.message}`);
  process.exit(1);
}
