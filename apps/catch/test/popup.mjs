// Catcher for Kolada's popup in a real browser: the extension loaded as
// packed, its own toolbar popup opened over a page, and keys pressed as a
// person presses them (DevTools protocol, no packages needed).
//
//   node apps/catch/test/popup.mjs [<extension folder>]
//
// The folder is apps/catch by default; pass an unzipped store package to test
// exactly what ships. The browser is KOLADA_BROWSER, or the first of Brave,
// Edge, Chrome or Chromium found (Chrome 137+ may refuse to load it).
//
// With KOLADA_SYNC_URL and KOLADA_CATCH_DIR set, it also pairs, by typing the
// code a PC shows into KOLADA_CATCH_DIR/code, through that server (wrangler
// dev), with kolada-sync's e2e test as the PC, run alongside:
//   KOLADA_SYNC_URL=... KOLADA_CATCH_DIR=... cargo test -p kolada-sync --test e2e a_browser
// then catches the test page with a line, and the PC saves it into Caught.
//
// With KOLADA_RENDERS set to a folder, it saves the popup there as each view
// looks, on paper and on graphite.

import { spawn } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { deflateSync } from 'node:zlib';

const packed = resolve(process.argv[2] ?? new URL('..', import.meta.url).pathname.replace(/^\/(\w:)/, '$1'));
const live = process.env.KOLADA_SYNC_URL && process.env.KOLADA_CATCH_DIR;
// A click on the toolbar button lets Catcher read the page under it; a
// headless browser never grants that, so for a live catch (and renders
// with a real page) a copy of the package also allows the test site.
const ext = live || process.env.KOLADA_RENDERS ? mkdtempSync(join(tmpdir(), 'catcher-ext-')) : packed;
if (ext !== packed) {
  cpSync(packed, ext, { recursive: true, filter: f => !/[\\/]test([\\/]|$)/.test(f.slice(packed.length)) });
  const m = JSON.parse(readFileSync(join(ext, 'manifest.json'), 'utf8'));
  m.host_permissions = [...(m.host_permissions ?? []), 'http://127.0.0.1/*'];
  writeFileSync(join(ext, 'manifest.json'), JSON.stringify(m, null, 2));
}
const BROWSERS = [
  'C:/Program Files/BraveSoftware/Brave-Browser/Application/brave.exe',
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  'C:/Program Files/Google/Chrome/Application/chrome.exe',
  '/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge',
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  '/usr/bin/chromium', '/usr/bin/chromium-browser', '/usr/bin/google-chrome', '/usr/bin/microsoft-edge',
];
const exe = process.env.KOLADA_BROWSER ?? BROWSERS.find(existsSync);
if (!exe) throw new Error('no Chromium browser found: set KOLADA_BROWSER');

let failed = 0;
const check = (what, ok, got) => {
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}${ok ? '' : `: got ${JSON.stringify(got)}`}`);
  if (!ok) failed++;
};
const wait = async (what, ok, secs = 15) => {
  const start = Date.now();
  for (;;) {
    const v = await ok();
    if (v) return v;
    if (Date.now() - start > secs * 1000) throw new Error(`timed out waiting for ${what}`);
    await new Promise(r => setTimeout(r, 100));
  }
};

// A page to catch, with a picture of its own (a real PNG, 64 by 48).
function png(w, h) {
  const crc = buf => { let c = ~0; for (const x of buf) { c ^= x; for (let k = 0; k < 8; k++) c = (c >>> 1) ^ (0xEDB88320 & -(c & 1)); } return ~c >>> 0; };
  const chunk = (type, data) => { const t = Buffer.from(type); const out = Buffer.alloc(12 + data.length); out.writeUInt32BE(data.length); t.copy(out, 4); data.copy(out, 8); out.writeUInt32BE(crc(Buffer.concat([t, data])), 8 + data.length); return out; };
  const ihdr = Buffer.alloc(13); ihdr.writeUInt32BE(w); ihdr.writeUInt32BE(h, 4); ihdr[8] = 8; ihdr[9] = 2;
  const rows = Buffer.concat(Array.from({ length: h }, () => Buffer.concat([Buffer.from([0]), Buffer.alloc(w * 3, 0x55)])));
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', ihdr), chunk('IDAT', deflateSync(rows)), chunk('IEND', Buffer.alloc(0))]);
}
const html = '<html><head><title>Walking | Test</title></head><body><nav><a href="/">Home</a></nav><article><h1>The quiet power of walking</h1><p>An hour a day on foot changes how we think.</p><img src="/walk.png" alt="A path"></article><footer>Footer</footer></body></html>';
const site = createServer((req, res) => {
  if (req.url === '/walk.png') { res.writeHead(200, { 'content-type': 'image/png', 'access-control-allow-origin': '*' }); res.end(png(64, 48)); } else { res.writeHead(200, { 'content-type': 'text/html' }); res.end(html); }
});
await new Promise(r => site.listen(0, '127.0.0.1', r));
const page = `http://127.0.0.1:${site.address().port}/walking`;

// The browser, a profile of its own, and its DevTools socket.
const profile = mkdtempSync(join(tmpdir(), 'catcher-popup-'));
const browser = spawn(exe, [
  // KOLADA_HEADED=1: a real window, off-screen (as a person's install has it).
  ...(process.env.KOLADA_HEADED ? ['--window-position=-4000,0', '--window-size=900,700'] : ['--headless=new']), `--user-data-dir=${profile}`, '--remote-debugging-port=0', '--no-first-run', '--no-default-browser-check',
  `--disable-extensions-except=${ext}`, `--load-extension=${ext}`,
  // Chrome 137+ takes --load-extension only with this.
  '--disable-features=DisableLoadExtensionCommandLineSwitch',
  // The welcome tab goes nowhere: no test leaves this machine.
  '--host-resolver-rules=MAP kolada.app 127.0.0.1:9',
  page,
], { stdio: 'ignore' });
const port = await wait('the browser', () => existsSync(join(profile, 'DevToolsActivePort')) && readFileSync(join(profile, 'DevToolsActivePort'), 'utf8').split('\n'), 20);
const ws = new WebSocket(`ws://127.0.0.1:${port[0]}${port[1]}`);
await new Promise((r, j) => { ws.onopen = r; ws.onerror = j; });
let next = 0;
const pending = new Map();
const events = new Map();
ws.onmessage = e => {
  const m = JSON.parse(e.data);
  if (m.id && pending.has(m.id)) { const [r, j] = pending.get(m.id); pending.delete(m.id); m.error ? j(new Error(m.error.message)) : r(m.result); }
  if (m.method) events.get(m.method)?.(m.params, m.sessionId);
};
const cdp = (method, params = {}, sessionId) => new Promise((r, j) => { const id = ++next; pending.set(id, [r, j]); ws.send(JSON.stringify({ id, method, params, sessionId })); });
const attach = async targetId => (await cdp('Target.attachToTarget', { targetId, flatten: true })).sessionId;
const run = async (s, expression) => {
  const r = await cdp('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true }, s);
  if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
  return r.result.value;
};
const targets = async () => (await cdp('Target.getTargets')).targetInfos;

let code = 0;
let shoot = async () => {};
try {
  // The toolbar popup, opened by the extension's own action over the page.
  // Catcher's service worker (the browser may run extensions of its own).
  let sw, swSession;
  await wait('the extension', async () => {
    for (const t of (await targets()).filter(t => t.type === 'service_worker' && t.url.startsWith('chrome-extension://'))) {
      const id = await attach(t.targetId);
      if (await run(id, `self.chrome?.runtime?.getManifest?.().name ?? ''`).catch(() => '') === 'Catcher for Kolada') { [sw, swSession] = [t, id]; return true; }
      await cdp('Target.detachFromTarget', { sessionId: id });
    }
    return false;
  });
  const origin = `chrome-extension://${new URL(sw.url).host}`;
  // On first install, a welcome tab: how to start, on kolada.app.
  const welcome = await wait('the welcome tab', async () => (await targets()).find(t => t.type === 'page' && t.url === 'https://kolada.app/catch/#start'), 10).catch(() => null);
  check('installing opens the welcome tab at kolada.app/catch/#start', !!welcome, (await targets()).map(t => t.url));
  const tab = await wait('the page', async () => (await targets()).find(t => t.type === 'page' && t.url === page));
  await cdp('Target.activateTarget', { targetId: tab.targetId });
  const tabSession = await attach(tab.targetId);
  const open = async () => {
    // As a person opens it, Alt+Shift+C over the page (which also lets
    // Catcher read that page); the extension's own call if the shortcut
    // doesn't reach the browser.
    const alt = 1, shift = 8;
    // Over the test page (installing put the welcome tab in front).
    await cdp('Target.activateTarget', { targetId: tab.targetId });
    await cdp('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: 'C', code: 'KeyC', windowsVirtualKeyCode: 67, modifiers: alt | shift }, tabSession);
    await cdp('Input.dispatchKeyEvent', { type: 'keyUp', key: 'C', code: 'KeyC', windowsVirtualKeyCode: 67, modifiers: alt | shift }, tabSession);
    const popup = async () => (await targets()).find(t => t.url === `${origin}/popup.html`);
    let t = await wait('the popup', popup, 3).catch(() => null);
    if (t) console.log('(opened by Alt+Shift+C)');
    else { await run(swSession, 'chrome.action.openPopup()'); t = await wait('the popup', popup, 15).catch(() => null); }
    if (!t) {
      // Some browsers open no toolbar popup without a screen: the same page
      // in a tab, which can't catch the page under it.
      if (live) throw new Error('this browser opens no toolbar popup headless: use Brave or Chromium');
      console.log('(no toolbar popup here: popup.html in a tab)');
      await run(swSession, `chrome.tabs.create({ url: 'popup.html' })`);
      t = await wait('popup.html', async () => (await targets()).find(t => t.url === `${origin}/popup.html`));
    }
    const s = await attach(t.targetId);
    await cdp('Runtime.enable', {}, s);
    return s;
  };
  if (live) await run(swSession, `chrome.storage.local.set({ base: ${JSON.stringify(process.env.KOLADA_SYNC_URL)} })`);
  let s = await open();
  await wait('the pairing screen', () => run(s, `document.querySelectorAll('#cells span').length === 8 && !document.getElementById('pair').hidden`).catch(() => false));

  const state = () => run(s, `({ focus: document.activeElement?.id, cells: [...document.querySelectorAll('#cells span')].map(x => x.textContent || '_').join(''), pair: !document.getElementById('go-pair').disabled })`);
  const key = async (key, code, text, vk) => {
    await cdp('Input.dispatchKeyEvent', { type: text ? 'keyDown' : 'rawKeyDown', key, code, text, unmodifiedText: text, windowsVirtualKeyCode: vk }, s);
    await cdp('Input.dispatchKeyEvent', { type: 'keyUp', key, code, windowsVirtualKeyCode: vk }, s);
  };
  // A Latin character as an English layout types it.
  const latin = c => key(c, /\d/.test(c) ? `Digit${c}` : `Key${c.toUpperCase()}`, c, c.toUpperCase().charCodeAt(0));
  const type = async text => { for (const c of text) c === '-' ? await key('-', 'Minus', '-', 189) : await latin(c); };
  const backspace = () => key('Backspace', 'Backspace', undefined, 8);
  const clear = async () => { for (let i = 0; i < 12; i++) await backspace(); };
  const click = async selector => {
    const at = await run(s, `(r => ({ x: r.x + r.width / 2, y: r.y + r.height / 2 }))(document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect())`);
    for (const ev of ['mousePressed', 'mouseReleased']) await cdp('Input.dispatchMouseEvent', { type: ev, ...at, button: 'left', clickCount: 1 }, s);
    await new Promise(r => setTimeout(r, 150));
  };
  const kept = k => run(s, `chrome.storage.local.get(${JSON.stringify(k)}).then(o => o[${JSON.stringify(k)}] ?? null)`);
  const renders = process.env.KOLADA_RENDERS;
  if (renders) mkdirSync(renders, { recursive: true });
  // A popup can't be sized from here: each render keeps the popup as it
  // stands, and at the end each is shot in a tab of the extension's own,
  // sized as a browser sizes the popup (to its content).
  const stills = [];
  const render = async (name, from = s) => {
    if (renders) stills.push([name, await run(from, `(() => { for (const i of document.querySelectorAll('input')) i.setAttribute('value', i.value); const d = document.documentElement.cloneNode(true); for (const x of d.querySelectorAll('script')) x.remove(); return d.innerHTML; })()`)]);
  };
  shoot = async () => {
    if (!stills.length) return;
    await run(swSession, `chrome.tabs.create({ url: 'THIRD-PARTY.md' })`);
    const t = await wait('the stage', async () => (await targets()).find(t => t.url === `${origin}/THIRD-PARTY.md`));
    const stage = await attach(t.targetId);
    await cdp('Target.activateTarget', { targetId: t.targetId });
    for (const [name, html] of stills) {
      await run(stage, `document.documentElement.innerHTML = ${JSON.stringify(html)}; new Promise(r => setTimeout(r, 400))`);
      for (const scheme of ['light', 'dark']) {
        await cdp('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: scheme }] }, stage);
        await cdp('Emulation.setDeviceMetricsOverride', { width: 340, height: 600, deviceScaleFactor: 2, mobile: false }, stage);
        await new Promise(r => setTimeout(r, 250));
        const box = await run(stage, `({ w: document.body.offsetWidth, h: document.body.offsetHeight })`);
        await cdp('Emulation.setDeviceMetricsOverride', { width: box.w, height: box.h, deviceScaleFactor: 2, mobile: false }, stage);
        await new Promise(r => setTimeout(r, 250));
        const shot = await cdp('Page.captureScreenshot', { format: 'png' }, stage);
        writeFileSync(join(renders, `${name}-${scheme === 'light' ? 'paper' : 'graphite'}.png`), Buffer.from(shot.data, 'base64'));
      }
    }
  };

  // What Catcher is, where the code comes from, and the links at the foot.
  const intro = await run(s, `({ what: document.querySelector('#pair .what')?.textContent, how: document.querySelector('#pair .how')?.textContent, shown: !document.getElementById('links').hidden, links: [...document.querySelectorAll('#links a')].map(a => [a.textContent, a.href, a.target]) })`);
  check('the pairing view says what Catcher is', intro.what === 'Save pages into Kolada, on all your computers.', intro.what);
  check('and where the code comes from', intro.how === 'In Kolada, click Pair a device and type the code here.', intro.how);
  check('with Get Kolada, How it works and Privacy at the foot, each in a new tab', intro.shown && JSON.stringify(intro.links) === JSON.stringify([['Get Kolada', 'https://kolada.app/', '_blank'], ['How it works', 'https://kolada.app/catch/', '_blank'], ['Privacy', 'https://kolada.app/privacy/#catcher', '_blank']]), intro);
  await render('1-unpaired');

  let st = await state();
  check('the code field has the focus when the popup opens', st.focus === 'code', st);
  check('Pair waits for a whole code', !st.pair, st);
  await type('f4fs2r');
  st = await state();
  check('typing fills the cells, upper case', st.cells === 'F4FS2R__' && !st.pair, st);
  await type('sa');
  st = await state();
  check('eight characters enable Pair', st.cells === 'F4FS2RSA' && st.pair, st);
  await type('9');
  check('a ninth character is not taken', (await state()).cells === 'F4FS2RSA', await state());
  await backspace(); await backspace(); await backspace();
  st = await state();
  check('backspace takes characters back across cells', st.cells === 'F4FS2___' && !st.pair, st);
  await clear();
  check('backspace empties every cell', (await state()).cells === '________', await state());
  // Pasted as Kolada copies it, or as a person retypes it.
  for (const pasted of ['T3F4-XTJA', 't3f4xtja', 'T3F4 XTJA', 'T3F4-XTJA\n', '  T3F4 - XTJA  ']) {
    await cdp('Input.insertText', { text: pasted }, s);
    st = await state();
    check(`pasting ${JSON.stringify(pasted)} fills the cells and enables Pair`, st.cells === 'T3F4XTJA' && st.pair, st);
    await clear();
  }
  await type('o1l0-iabc');
  check('O is read as 0, I and L as 1', (await state()).cells === '0110' + '1ABC', await state());
  await clear();
  await type('uuf4');
  check('letters outside the code are left out', (await state()).cells === 'F4______', await state());
  await clear();
  // An Arabic layout: the same keys type Arabic letters (F is ب, S is س).
  for (const [k, ch] of [['F', 'ب'], ['4', '4'], ['F', 'ب'], ['S', 'س']]) await key(ch, /\d/.test(k) ? `Digit${k}` : `Key${k}`, ch, k.charCodeAt(0));
  check('on an Arabic layout the keys type their Latin letters', (await state()).cells === 'F4FS____', await state());
  await clear();
  await run(s, `document.getElementById('code').blur()`);
  const at = await run(s, `(r => ({ x: r.x + r.width / 2, y: r.y + r.height / 2 }))(document.getElementById('cells').getBoundingClientRect())`);
  for (const ev of ['mousePressed', 'mouseReleased']) await cdp('Input.dispatchMouseEvent', { type: ev, ...at, button: 'left', clickCount: 1 }, s);
  await type('f4');
  st = await state();
  check('clicking the cells takes typing again', st.focus === 'code' && st.cells === 'F4______', st);
  await clear();

  // Settings, behind the gear.
  const shown = () => run(s, `({ settings: !document.getElementById('settings').hidden, pair: !document.getElementById('pair').hidden, ready: !document.getElementById('ready').hidden, gear: !document.getElementById('gear').hidden })`);
  const checked = id => run(s, `document.querySelector('#${id} [aria-checked="true"]')?.dataset.v ?? null`);
  await click('#gear');
  let v = await shown();
  check('the gear opens Settings', v.settings && !v.pair && !v.gear, v);
  const shortcut = await run(s, `document.getElementById('shortcut').textContent`);
  const bound = await run(swSession, `chrome.commands.getAll().then(c => c.find(x => x.name === '_execute_action')?.shortcut || '')`);
  check(`Settings shows the shortcut as the browser has it (${shortcut})`, shortcut === (bound || 'Not set'), [shortcut, bound]);
  check('Pictures starts at Ask, Catch first at Selection', (await checked('set-pictures')) === 'ask' && (await checked('set-mode')) === 'selection', [await checked('set-pictures'), await checked('set-mode')]);
  await click('#set-pictures [data-v="never"]');
  check('Pictures: Never is kept', (await checked('set-pictures')) === 'never' && (await kept('pictures')) === 'never', await kept('pictures'));
  await click('#set-pictures [data-v="ask"]');
  check('Pictures: Ask again', (await kept('pictures')) === 'ask', await kept('pictures'));
  await click('#set-mode [data-v="link"]');
  check('Catch first: Link is kept', (await checked('set-mode')) === 'link' && (await kept('mode')) === 'link', await kept('mode'));
  const paired0 = await run(s, `({ text: document.getElementById('paired-with').textContent, unpair: !document.getElementById('unpair').hidden })`);
  check('unpaired, Settings says so and offers no Unpair', paired0.text === 'Not paired' && !paired0.unpair, paired0);
  await render('3-settings-unpaired');
  await click('#change-shortcut');
  const shortcuts = await wait('the shortcuts page', async () => (await targets()).find(t => /^(chrome|edge|brave):\/\/extensions\/shortcuts/.test(t.url)), 5).catch(() => null);
  check("Change opens the browser's shortcuts page", !!shortcuts, (await targets()).map(t => t.url));
  if (shortcuts) await cdp('Target.closeTarget', { targetId: shortcuts.targetId });
  // The popup closes as the page opens: open it again; the choice holds.
  await wait('the popup to close', async () => !(await targets()).some(t => t.url === `${origin}/popup.html`), 5).catch(() => null);
  if ((await targets()).some(t => t.url === `${origin}/popup.html`)) await click('#back');
  else s = await open();
  await wait('the pairing screen', () => run(s, `!document.getElementById('pair').hidden`).catch(() => false));
  v = await shown();
  check('back at the pairing view, with the gear', v.pair && !v.settings && v.gear, v);
  await click('#gear');
  check('Catch first stays Link when the popup opens again', (await checked('set-mode')) === 'link', await checked('set-mode'));
  await click('#set-mode [data-v="selection"]');
  await click('#back');
  await run(s, `document.getElementById('code').focus()`);

  if (live) {
    const dir = process.env.KOLADA_CATCH_DIR;
    const shown = await wait('the code', () => existsSync(join(dir, 'code')) && readFileSync(join(dir, 'code'), 'utf8').trim(), 900);
    await type(shown);
    await key('Enter', 'Enter', '\r', 13);
    // Paired, the popup reloads to its catching screen.
    await wait('pairing', async () => { try { return await run(s, `!document.getElementById('ready').hidden && document.getElementById('devices').textContent !== ''`); } catch { return false; } }, 90);
    check('pairing by typing the code and Enter', true);
    const links = await run(s, `!document.getElementById('links').hidden && document.querySelectorAll('#links a').length`);
    check('paired, the links stay at the foot', links === 3, links);
    await click('#gear');
    const with_ = await run(s, `document.getElementById('paired-with').textContent`);
    check('Settings says whom it is paired with, by name', /^Paired with (?!\d+ devices?$)\S/.test(with_), with_);
    await render('4-settings-paired');
    await click('#back');
    await run(s, `document.getElementById('line').focus()`);
    await type('for thursday');
    const line = await run(s, `document.getElementById('line').value`);
    check('a line can be typed', line === 'for thursday', line);

    // Catching. A headless browser never lets Catcher read the page under
    // it (a toolbar click does), so the catch runs in Catcher's own popup
    // page in a tab, with only that access stood in for: the tab under it,
    // its page as read, and leave to fetch its picture. The rest is
    // Catcher's: extract, the line, the picture, the send, the PC saving it.
    await run(swSession, `chrome.tabs.create({ url: 'popup.html?catch' })`);
    const pt = await wait('the popup page', async () => (await targets()).find(t => t.url === `${origin}/popup.html?catch`));
    const p = await attach(pt.targetId);
    await cdp('Page.enable', {}, p);
    await cdp('Runtime.enable', {}, p);
    const under = { url: page, title: 'Walking | Test', html, selHtml: '', selText: '' };
    await cdp('Page.addScriptToEvaluateOnNewDocument', { source: `{
      const under = ${JSON.stringify(under)};
      chrome.tabs.query = async () => [{ id: 1, url: under.url, title: under.title, favIconUrl: '' }];
      chrome.scripting.executeScript = async () => [{ result: under }];
      chrome.permissions.contains = async () => true;
      chrome.permissions.request = async () => true;
    }` }, p);
    // And Catcher's leave to talk to its server, which skips the browser's
    // cross-origin checks: its requests go to the server through here.
    const CORS = [['Access-Control-Allow-Origin', '*'], ['Access-Control-Allow-Headers', '*'], ['Access-Control-Allow-Methods', '*'], ['Access-Control-Expose-Headers', '*']].map(([name, value]) => ({ name, value }));
    events.set('Fetch.requestPaused', async ({ requestId, request }, sid) => {
      try {
        if (request.method === 'OPTIONS') return await cdp('Fetch.fulfillRequest', { requestId, responseCode: 204, responseHeaders: CORS }, sid);
        const body = request.postDataEntries ? Buffer.concat(request.postDataEntries.map(x => Buffer.from(x.bytes ?? '', 'base64'))) : undefined;
        const headers = Object.fromEntries(Object.entries(request.headers).filter(([k]) => !/^(host|content-length)$/i.test(k)));
        const res = await fetch(request.url, { method: request.method, headers, body });
        const got = Buffer.from(await res.arrayBuffer());
        const responseHeaders = [...res.headers].filter(([k]) => !/^(content-encoding|content-length|access-control-)/i.test(k)).map(([name, value]) => ({ name, value })).concat(CORS);
        await cdp('Fetch.fulfillRequest', { requestId, responseCode: res.status, responseHeaders, body: got.toString('base64') }, sid);
      } catch (e) {
        await cdp('Fetch.failRequest', { requestId, errorReason: 'Failed' }, sid).catch(() => {});
      }
    });
    await cdp('Fetch.enable', { patterns: [{ urlPattern: `${process.env.KOLADA_SYNC_URL}/*` }] }, p);
    await cdp('Page.reload', {}, p);
    await wait('the page read', () => run(p, `document.getElementById('title').textContent === 'Walking | Test' && document.querySelector('.seg [aria-selected="true"]')?.dataset.mode === 'page' && document.getElementById('prev').textContent.length > 0`).catch(() => false), 20);
    check('paired, the popup reads the page and opens on it', true);
    await render('2-paired', p);
    const swapped = s;
    s = p;
    await run(s, `document.getElementById('line').focus()`);
    await type('For Thursday');
    await key('Enter', 'Enter', '\r', 13);
    const caught = await wait('Caught', () => run(s, `(g => /done/.test(g.className) ? 'Caught' : document.getElementById('into').classList.contains('error') ? document.getElementById('into').textContent : '')(document.getElementById('go'))`).catch(() => 'Caught'), 60);
    check('Enter catches the page', caught === 'Caught', caught);
    await render('5-caught', s);
    await wait('the PC to save it', () => existsSync(join(dir, 'done')), 120);
    check('it lands in Caught on the PC, picture beside it', true);
    s = swapped;
    s = await open();
    await wait('the catching view', () => run(s, `!document.getElementById('ready').hidden`).catch(() => false));
    // Unpair asks on the button itself, then forgets this browser.
    const pairedKeys = await kept('keys');
    await click('#gear');
    await click('#unpair');
    const asking = await run(s, `document.getElementById('unpair').textContent`);
    check('Unpair asks first', asking === 'Unpair?', asking);
    await click('#unpair');
    await wait('the pairing view again', () => run(s, `!document.getElementById('pair').hidden && document.querySelectorAll('#cells span').length === 8`).catch(() => false), 10);
    // A new, unpaired identity (never printed: keys are keys).
    const fresh = await kept('keys');
    check('confirmed, Unpair forgets this browser and goes back to pairing', fresh !== pairedKeys && (await kept('names')) === null, { newKeys: fresh !== pairedKeys });
  }
} catch (e) {
  console.log(`FAIL ${e.message}`);
  failed++;
} finally {
  await shoot().catch(e => console.log(`renders: ${e.message}`));
  ws.close();
  browser.kill();
  site.close();
  await new Promise(r => setTimeout(r, 500));
  rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  if (ext !== packed) rmSync(ext, { recursive: true, force: true });
  code = failed ? 1 : 0;
}
console.log(failed ? `${failed} failed` : 'all passed');
process.exit(code);
