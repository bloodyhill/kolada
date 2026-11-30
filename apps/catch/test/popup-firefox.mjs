// Catcher for Kolada's popup in Firefox, through WebDriver BiDi (no packages
// needed): the Firefox package installed as a temporary add-on, its popup
// page opened in a tab (headless Firefox opens no toolbar popup), and keys
// pressed as a person presses them.
//
//   node apps/catch/test/popup-firefox.mjs <unzipped catcher-<v>-firefox.zip>
//
// The browser is KOLADA_FIREFOX or Firefox where Windows, macOS or Linux put
// it. With KOLADA_SYNC_URL and KOLADA_CATCH_DIR set, it also pairs by typing
// the code a PC shows (kolada-win's `pairs_a_test_instance_with_kolada_catch`
// alongside), as popup.mjs does. Catching itself is popup.mjs's and e2e.mjs's.

import { spawn } from 'node:child_process';
import { cpSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer as http } from 'node:http';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const packed = resolve(process.argv[2] ?? '');
if (!existsSync(join(packed, 'manifest.json'))) throw new Error('usage: popup-firefox.mjs <unzipped Firefox package>');
// Firefox lets no test open an add-on's page, so a copy of the package lets
// a plain page open the popup's (web_accessible_resources); nothing else in
// it changes.
const ext = mkdtempSync(join(tmpdir(), 'catcher-ff-ext-'));
cpSync(packed, ext, { recursive: true });
{
  const m = JSON.parse(readFileSync(join(ext, 'manifest.json'), 'utf8'));
  m.web_accessible_resources = [{ resources: ['popup.html'], matches: ['http://127.0.0.1/*'] }];
  writeFileSync(join(ext, 'manifest.json'), JSON.stringify(m, null, 2));
}
const site = http((req, res) => { res.writeHead(200, { 'content-type': 'text/html' }); res.end('<title>Start</title>'); });
await new Promise(r => site.listen(0, '127.0.0.1', r));
const start = `http://127.0.0.1:${site.address().port}/`;
const live = process.env.KOLADA_SYNC_URL && process.env.KOLADA_CATCH_DIR;
const exe = process.env.KOLADA_FIREFOX ?? ['C:/Program Files/Mozilla Firefox/firefox.exe', 'C:/Program Files (x86)/Mozilla Firefox/firefox.exe', '/Applications/Firefox.app/Contents/MacOS/firefox', '/usr/bin/firefox'].find(existsSync);
if (!exe) throw new Error('no Firefox found: set KOLADA_FIREFOX');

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

// A fixed address for the add-on's pages, and kolada.app kept on this machine
// (the welcome tab goes nowhere).
const UUID = '0e959400-c47c-4e00-8000-00000000ca7c';
const origin = `moz-extension://${UUID}`;
const profile = mkdtempSync(join(tmpdir(), 'catcher-firefox-'));
writeFileSync(join(profile, 'user.js'), [
  `user_pref("extensions.webextensions.uuids", ${JSON.stringify(JSON.stringify({ 'catch@kolada.app': UUID }))});`,
  'user_pref("network.dns.localDomains", "kolada.app");',
  'user_pref("browser.shell.checkDefaultBrowser", false);',
  'user_pref("datareporting.policy.dataSubmissionEnabled", false);',
  'user_pref("toolkit.telemetry.reportingpolicy.firstRun", false);',
  'user_pref("app.update.enabled", false);',
].join('\n'));
const port = await new Promise(r => { const s = createServer(); s.listen(0, '127.0.0.1', () => { const p = s.address().port; s.close(() => r(p)); }); });
// Add-on pages are privileged: reaching into one needs system access.
const browser = spawn(exe, ['--headless', '--no-remote', '--profile', profile, '--remote-debugging-port', String(port)], { stdio: 'ignore', env: { ...process.env, MOZ_REMOTE_ALLOW_SYSTEM_ACCESS: '1' } });

let ws;
await wait('Firefox', async () => {
  try {
    ws = new WebSocket(`ws://127.0.0.1:${port}/session`);
    await new Promise((r, j) => { ws.onopen = r; ws.onerror = j; });
    return true;
  } catch { return false; }
}, 30);
let next = 0;
const pending = new Map();
ws.onmessage = e => {
  const m = JSON.parse(e.data);
  if (m.id && pending.has(m.id)) { const [r, j] = pending.get(m.id); pending.delete(m.id); m.type === 'error' ? j(new Error(`${m.error}: ${m.message}`)) : r(m.result); }
};
const bidi = (method, params = {}) => new Promise((r, j) => { const id = ++next; pending.set(id, [r, j]); ws.send(JSON.stringify({ id, method, params })); });

let code = 0;
try {
  await bidi('session.new', { capabilities: {} });
  await bidi('webExtension.install', { extensionData: { type: 'path', path: ext } });
  const tree = async () => (await bidi('browsingContext.getTree', {})).contexts;
  const welcome = await wait('the welcome tab', async () => (await tree()).find(c => c.url.startsWith('https://kolada.app/catch/#start') || c.url.includes('kolada.app/catch/#start')), 10).catch(() => null);
  check('installing opens the welcome tab at kolada.app/catch/#start', !!welcome, (await tree()).map(c => c.url));

  const { context } = await bidi('browsingContext.create', { type: 'tab' });
  const go = async () => {
    await bidi('browsingContext.navigate', { context, url: start, wait: 'complete' });
    await bidi('script.evaluate', { expression: `location.href = ${JSON.stringify(`${origin}/popup.html`)}`, target: { context }, awaitPromise: false });
    await wait('the popup page', async () => (await tree()).find(c => c.context === context)?.url === `${origin}/popup.html`, 10);
  };
  const run = async expression => {
    const r = await bidi('script.evaluate', { expression: `(async () => JSON.stringify(await (${expression})))()`, target: { context }, awaitPromise: true });
    if (r.type === 'exception') throw new Error(r.exceptionDetails?.text ?? 'exception');
    return r.result.value === undefined ? undefined : JSON.parse(r.result.value);
  };
  if (live) {
    await go();
    await run(`browser.storage.local.set({ base: ${JSON.stringify(process.env.KOLADA_SYNC_URL)} })`);
  }
  await go();
  await wait('the pairing screen', () => run(`document.querySelectorAll('#cells span').length === 8 && !document.getElementById('pair').hidden`).catch(() => false));

  const keys = async values => {
    const actions = [];
    for (const v of values) actions.push({ type: 'keyDown', value: v }, { type: 'keyUp', value: v });
    await bidi('input.performActions', { context, actions: [{ type: 'key', id: 'keyboard', actions }] });
  };
  const type = text => keys([...text]);
  const BACKSPACE = '\uE003', ENTER = '\uE007';
  const clear = () => keys(Array(12).fill(BACKSPACE));
  const click = async selector => {
    const at = await run(`(r => ({ x: Math.round(r.x + r.width / 2), y: Math.round(r.y + r.height / 2) }))(document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect())`);
    await bidi('input.performActions', { context, actions: [{ type: 'pointer', id: 'mouse', actions: [{ type: 'pointerMove', x: at.x, y: at.y }, { type: 'pointerDown', button: 0 }, { type: 'pointerUp', button: 0 }] }] });
    await new Promise(r => setTimeout(r, 150));
  };
  const state = () => run(`({ focus: document.activeElement?.id, cells: [...document.querySelectorAll('#cells span')].map(x => x.textContent || '_').join(''), pair: !document.getElementById('go-pair').disabled })`);
  const kept = k => run(`browser.storage.local.get(${JSON.stringify(k)}).then(o => o[${JSON.stringify(k)}] ?? null)`);

  const intro = await run(`({ what: document.querySelector('#pair .what')?.textContent, how: document.querySelector('#pair .how')?.textContent, links: [...document.querySelectorAll('#links a')].map(a => [a.textContent, a.href, a.target]) })`);
  check('the pairing view says what Catcher is and where the code comes from', intro.what === 'Save pages into Kolada, on all your computers.' && intro.how === 'In Kolada, click Pair a device and type the code here.', intro);
  check('with the three links at the foot, each in a new tab', JSON.stringify(intro.links) === JSON.stringify([['Get Kolada', 'https://kolada.app/', '_blank'], ['How it works', 'https://kolada.app/catch/', '_blank'], ['Privacy', 'https://kolada.app/privacy/#catcher', '_blank']]), intro.links);

  let st = await state();
  check('the code field has the focus when the popup opens', st.focus === 'code', st);
  await type('f4fs2r');
  check('typing fills the cells, upper case', (await state()).cells === 'F4FS2R__', await state());
  await type('sa9');
  st = await state();
  check('eight characters enable Pair, a ninth is not taken', st.cells === 'F4FS2RSA' && st.pair, st);
  await keys([BACKSPACE, BACKSPACE, BACKSPACE]);
  check('backspace takes characters back across cells', (await state()).cells === 'F4FS2___', await state());
  await clear();
  for (const pasted of ['T3F4-XTJA', 't3f4xtja', 'T3F4 XTJA', 'T3F4-XTJA\n']) {
    // A paste: the text arrives as one input, as the clipboard gives it.
    await run(`(i => { i.focus(); i.setRangeText(${JSON.stringify(pasted)}, i.selectionStart, i.selectionEnd, 'end'); i.dispatchEvent(new InputEvent('input', { inputType: 'insertFromPaste', bubbles: true })); return true; })(document.getElementById('code'))`);
    st = await state();
    check(`pasting ${JSON.stringify(pasted)} fills the cells and enables Pair`, st.cells === 'T3F4XTJA' && st.pair, st);
    await clear();
  }
  await type('o1l0iabc');
  check('O is read as 0, I and L as 1', (await state()).cells === '01101ABC', await state());
  await clear();
  await run(`document.getElementById('code').blur() ?? true`);
  await click('#cells');
  await type('f4');
  st = await state();
  check('clicking the cells takes typing again', st.focus === 'code' && st.cells === 'F4______', st);
  await clear();

  await click('#gear');
  const checked = id => run(`document.querySelector('#${id} [aria-checked="true"]')?.dataset.v ?? null`);
  const view = await run(`({ settings: !document.getElementById('settings').hidden, firefox: !document.getElementById('shortcut-firefox').hidden, change: !document.getElementById('change-shortcut').hidden, shortcut: document.getElementById('shortcut').textContent, paired: document.getElementById('paired-with').textContent })`);
  check('the gear opens Settings', view.settings, view);
  check('on Firefox, Settings says where to change the shortcut', view.firefox && !view.change && /Alt\+Shift\+C|Not set/.test(view.shortcut), view);
  check('unpaired, Settings says so', view.paired === 'Not paired', view.paired);
  await click('#set-pictures [data-v="never"]');
  check('Pictures: Never is kept', (await checked('set-pictures')) === 'never' && (await kept('pictures')) === 'never', await kept('pictures'));
  await click('#set-pictures [data-v="ask"]');
  await click('#set-mode [data-v="link"]');
  check('Catch first: Link is kept', (await kept('mode')) === 'link', await kept('mode'));
  await click('#set-mode [data-v="selection"]');
  await click('#back');

  if (live) {
    const dir = process.env.KOLADA_CATCH_DIR;
    const shown = await wait('the code', () => existsSync(join(dir, 'code')) && readFileSync(join(dir, 'code'), 'utf8').trim(), 900);
    await run(`document.getElementById('code').focus() ?? true`);
    await type(shown);
    await keys([ENTER]);
    await wait('pairing', () => run(`!document.getElementById('ready').hidden && document.getElementById('devices').textContent !== ''`).catch(() => false), 90);
    check('pairing by typing the code and Enter', true);
    await click('#gear');
    const with_ = await run(`document.getElementById('paired-with').textContent`);
    check('Settings says whom it is paired with, by name', /^Paired with (?!\d+ devices?$)\S/.test(with_), with_);
    const pairedKeys = await kept('keys');
    await click('#unpair');
    await click('#unpair');
    await wait('the pairing view again', () => run(`!document.getElementById('pair').hidden && document.querySelectorAll('#cells span').length === 8`).catch(() => false), 10);
    check('Unpair, confirmed, forgets this browser', (await kept('keys')) !== pairedKeys && (await kept('names')) === null, 'keys unchanged');
  }
} catch (e) {
  console.log(`FAIL ${e.message}`);
  failed++;
} finally {
  try { await bidi('session.end', {}); } catch { /* gone */ }
  ws?.close();
  browser.kill();
  await new Promise(r => setTimeout(r, 800));
  rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  rmSync(ext, { recursive: true, force: true });
  site.close();
  code = failed ? 1 : 0;
}
console.log(failed ? `${failed} failed` : 'all passed');
process.exit(code);
