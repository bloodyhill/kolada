// The popup: pair once with a code, then catch the page, what is selected,
// or the link, with a line of your own.

import { api, browserName, catchClip, Core, drive, extract, mimeOf, readTab } from './catch.js';

// The apps' own filled icons (Fluent UI System Icons, MIT; THIRD-PARTY.md).
const ICONS = {
  page: 'M12 8V2H6C4.89543 2 4 2.89543 4 4V20C4 21.1046 4.89543 22 6 22H18C19.1046 22 20 21.1046 20 20V10H14C12.8954 10 12 9.10457 12 8ZM8.25 11.5H15.75C16.1642 11.5 16.5 11.8358 16.5 12.25C16.5 12.6642 16.1642 13 15.75 13H8.25C7.83579 13 7.5 12.6642 7.5 12.25C7.5 11.8358 7.83579 11.5 8.25 11.5ZM8.25 14.25H15.75C16.1642 14.25 16.5 14.5858 16.5 15C16.5 15.4142 16.1642 15.75 15.75 15.75H8.25C7.83579 15.75 7.5 15.4142 7.5 15C7.5 14.5858 7.83579 14.25 8.25 14.25ZM8.25 17H15.75C16.1642 17 16.5 17.3358 16.5 17.75C16.5 18.1642 16.1642 18.5 15.75 18.5H8.25C7.83579 18.5 7.5 18.1642 7.5 17.75C7.5 17.3358 7.83579 17 8.25 17ZM13.5 8V2.5L19.5 8.5H14C13.7239 8.5 13.5 8.27614 13.5 8Z',
  selection: 'M5.25 2C4.00736 2 3 3.00736 3 4.25V7.25C3 8.49264 4.00736 9.5 5.25 9.5H18.75C19.9926 9.5 21 8.49264 21 7.25V4.25C21 3.00736 19.9926 2 18.75 2H5.25ZM5 11.75V11H19V11.75C19 12.9926 17.9926 14 16.75 14H7.25C6.00736 14 5 12.9926 5 11.75ZM7.50294 15.5H16.5013L16.5017 16.7881C16.5017 17.6031 16.0616 18.3494 15.36 18.7463L15.2057 18.8259L8.57101 21.9321C8.10478 22.1504 7.57405 21.8451 7.50953 21.3536L7.503 21.2529L7.50294 15.5Z',
  link: 'M9 7C9.55228 7 10 7.44772 10 8C10 8.51284 9.61396 8.93551 9.11662 8.99327L9 9H7C5.34315 9 4 10.3431 4 12C4 13.5977 5.24892 14.9037 6.82373 14.9949L7 15H9C9.55228 15 10 15.4477 10 16C10 16.5128 9.61396 16.9355 9.11662 16.9933L9 17H7C4.23858 17 2 14.7614 2 12C2 9.31125 4.12231 7.11818 6.78311 7.00462L7 7H9ZM17 7C19.7614 7 22 9.23858 22 12C22 14.6888 19.8777 16.8818 17.2169 16.9954L17 17H15C14.4477 17 14 16.5523 14 16C14 15.4872 14.386 15.0645 14.8834 15.0067L15 15H17C18.6569 15 20 13.6569 20 12C20 10.4023 18.7511 9.09634 17.1763 9.00509L17 9H15C14.4477 9 14 8.55228 14 8C14 7.48716 14.386 7.06449 14.8834 7.00673L15 7H17ZM7 11H17C17.5523 11 18 11.4477 18 12C18 12.5128 17.614 12.9355 17.1166 12.9933L17 13H7C6.44772 13 6 12.5523 6 12C6 11.4872 6.38604 11.0645 6.88338 11.0067L7 11H17H7Z',
  folder: 'M2 8V6.25C2 4.45507 3.45507 3 5.25 3H8.12868C8.72542 3 9.29771 3.23705 9.71967 3.65901L11.25 5.18934L8.65901 7.78033C8.51836 7.92098 8.32759 8 8.12868 8H2ZM2 9.5V17.75C2 19.5449 3.45507 21 5.25 21H18.75C20.5449 21 22 19.5449 22 17.75V8.75C22 6.95507 20.5449 5.5 18.75 5.5H13.0607L9.71967 8.84099C9.29771 9.26295 8.72542 9.5 8.12868 9.5H2Z',
  gear: 'M12.0122 2.25C12.7462 2.25846 13.4773 2.34326 14.1937 2.50304C14.5064 2.57279 14.7403 2.83351 14.7758 3.15196L14.946 4.67881C15.0231 5.37986 15.615 5.91084 16.3206 5.91158C16.5103 5.91188 16.6979 5.87238 16.8732 5.79483L18.2738 5.17956C18.5651 5.05159 18.9055 5.12136 19.1229 5.35362C20.1351 6.43464 20.8889 7.73115 21.3277 9.14558C21.4223 9.45058 21.3134 9.78203 21.0564 9.9715L19.8149 10.8866C19.4607 11.1468 19.2516 11.56 19.2516 11.9995C19.2516 12.4389 19.4607 12.8521 19.8157 13.1129L21.0582 14.0283C21.3153 14.2177 21.4243 14.5492 21.3297 14.8543C20.8911 16.2685 20.1377 17.5649 19.1261 18.6461C18.9089 18.8783 18.5688 18.9483 18.2775 18.8206L16.8712 18.2045C16.4688 18.0284 16.0068 18.0542 15.6265 18.274C15.2463 18.4937 14.9933 18.8812 14.945 19.3177L14.7759 20.8444C14.741 21.1592 14.5122 21.4182 14.204 21.4915C12.7556 21.8361 11.2465 21.8361 9.79803 21.4915C9.48991 21.4182 9.26105 21.1592 9.22618 20.8444L9.05736 19.32C9.00777 18.8843 8.75434 18.498 8.37442 18.279C7.99451 18.06 7.5332 18.0343 7.1322 18.2094L5.72557 18.8256C5.43422 18.9533 5.09403 18.8833 4.87678 18.6509C3.86462 17.5685 3.11119 16.2705 2.6732 14.8548C2.57886 14.5499 2.68786 14.2186 2.94485 14.0293L4.18818 13.1133C4.54232 12.8531 4.75147 12.4399 4.75147 12.0005C4.75147 11.561 4.54232 11.1478 4.18771 10.8873L2.94516 9.97285C2.6878 9.78345 2.5787 9.45178 2.67337 9.14658C3.11212 7.73215 3.86594 6.43564 4.87813 5.35462C5.09559 5.12236 5.43594 5.05259 5.72724 5.18056L7.12762 5.79572C7.53056 5.97256 7.9938 5.94585 8.37577 5.72269C8.75609 5.50209 9.00929 5.11422 9.05817 4.67764L9.22824 3.15196C9.26376 2.83335 9.49786 2.57254 9.8108 2.50294C10.5281 2.34342 11.26 2.25865 12.0122 2.25ZM11.9997 8.99995C10.3428 8.99995 8.9997 10.3431 8.9997 12C8.9997 13.6568 10.3428 15 11.9997 15C13.6565 15 14.9997 13.6568 14.9997 12C14.9997 10.3431 13.6565 8.99995 11.9997 8.99995Z',
  back: 'M10.2949 19.7152C10.6883 20.1028 11.3215 20.0981 11.7091 19.7047C12.0967 19.3113 12.092 18.6782 11.6986 18.2906L6.32827 12.9992H19.9995C20.5517 12.9992 20.9995 12.5514 20.9995 11.9992C20.9995 11.4469 20.5517 10.9992 19.9995 10.9992H6.33488L11.6986 5.71428C12.092 5.32666 12.0967 4.69351 11.7091 4.3001C11.3215 3.9067 10.6883 3.90201 10.2949 4.28963L3.37073 11.112C2.87382 11.6016 2.87382 12.4032 3.37073 12.8928L10.2949 19.7152Z',
  check: 'M8.5 16.5858L4.70711 12.7929C4.31658 12.4024 3.68342 12.4024 3.29289 12.7929C2.90237 13.1834 2.90237 13.8166 3.29289 14.2071L7.79289 18.7071C8.18342 19.0976 8.81658 19.0976 9.20711 18.7071L20.2071 7.70711C20.5976 7.31658 20.5976 6.68342 20.2071 6.29289C19.8166 5.90237 19.1834 5.90237 18.7929 6.29289L8.5 16.5858Z',
};
const icon = (name, el = document.createElementNS('http://www.w3.org/2000/svg', 'svg')) => {
  el.setAttribute('viewBox', '0 0 24 24');
  const path = document.createElementNS('http://www.w3.org/2000/svg', 'path');
  path.setAttribute('d', ICONS[name]);
  el.replaceChildren(path);
  return el;
};
for (const el of document.querySelectorAll('svg[data-icon]')) icon(el.dataset.icon, el);

const $ = id => document.getElementById(id);
const WORDS = { page: 'Catch this page', selection: 'Catch selection', link: 'Catch link' };
const REFUSED = {
  NoSuchCode: 'That code isn\'t showing anywhere.', Expired: 'That code ran out. Show a new one.', Burned: 'That code was tried too often. Show a new one.',
  Country: 'Both devices need to be in the same country.', Busy: 'Someone else is trying that code.', Slow: 'Too many tries. Wait a minute.',
  Quota: 'Pairing is resting until tomorrow.', WrongCode: 'That code didn\'t match.', Denied: 'Your device said no.', Full: 'That group is full.', Network: 'Kolada can\'t be reached.',
};
// The code's alphabet (Crockford's base32), read as Kolada reads it: lower
// case, O for 0, I and L for 1; dashes, spaces and anything else dropped.
const ALPHABET = '0123456789ABCDEFGHJKMNPQRSTVWXYZ';
const tidyCode = s => [...s.toUpperCase()].map(c => ({ O: '0', I: '1', L: '1' })[c] ?? c).filter(c => ALPHABET.includes(c)).join('').slice(0, 8);

const ALL_SITES = { origins: ['https://*/*', 'http://*/*'] };

const core = await Core.open();
const prefs = await settingsKept();
const view = core.state?.paired ? 'ready' : 'pair';
if (view === 'ready') ready(); else pair();
settings(view);

// Pairing: the code Kolada shows under Devices, typed into eight cells.
function pair() {
  $('pair').hidden = false;
  const input = $('code');
  const cells = $('cells');
  const show = () => {
    const typed = tidyCode(input.value);
    if (input.value !== typed) input.value = typed;
    cells.replaceChildren();
    for (let i = 0; i < 8; i++) {
      if (i === 4) cells.append(document.createElement('i'));
      const s = document.createElement('span');
      s.textContent = typed[i] ?? '';
      if (i === typed.length) s.className = 'cur';
      cells.append(s);
    }
    $('go-pair').disabled = typed.length !== 8;
  };
  cells.onclick = () => input.focus();
  input.oninput = show;
  // A handler that returns false cancels the key, so these return nothing.
  input.addEventListener('keydown', e => {
    if (e.key === 'Enter') {
      if (!$('go-pair').disabled) $('go-pair').click();
      return;
    }
    // The code is Latin: on another layout (Arabic, Russian, ...) a letter
    // or digit key types its own Latin character.
    const key = /^(?:Key([A-Z])|Digit([0-9])|Numpad([0-9]))$/.exec(e.code);
    if (key && !e.isComposing && !e.ctrlKey && !e.metaKey && !e.altKey && !/^[0-9A-Za-z]$/.test(e.key)) {
      e.preventDefault();
      input.setRangeText(key[1] ?? key[2] ?? key[3], input.selectionStart, input.selectionEnd, 'end');
      show();
    }
  });
  show();
  input.focus();
  $('go-pair').onclick = () => {
    const said = $('pair-said');
    said.className = 'said';
    said.textContent = 'Waiting for your device';
    $('go-pair').disabled = true;
    let paired = false;
    drive(core, frames => {
      for (const f of frames) {
        if (f.t === 'event' && f.h.what === 'refused') {
          said.className = 'said error';
          said.textContent = REFUSED[f.h.why] ?? 'That didn\'t pair. Try again.';
          $('go-pair').disabled = false;
          return true;
        }
        if (f.t === 'event' && f.h.what === 'paired') paired = true;
      }
      // Paired, and known to the group (its socket is open and has the list).
      if (paired && core.state?.devices > 0) {
        setTimeout(() => location.reload(), 600);
        return true;
      }
      return false;
    });
    core.call({ t: 'pair', code: input.value });
  };
}

async function ready() {
  $('ready').hidden = false;
  $('devices').textContent = core.state.devices === 1 ? '1 device' : `${core.state.devices} devices`;
  const [tab] = await api.tabs.query({ active: true, currentWindow: true });
  $('title').textContent = tab?.title || tab?.url || '';
  try { $('site').textContent = new URL(tab.url).hostname.replace(/^www\./, ''); } catch { /* none */ }
  $('fav').append(tab?.favIconUrl?.startsWith('http') ? Object.assign(document.createElement('img'), { src: tab.favIconUrl, alt: '' }) : icon('page'));
  let page;
  try { page = await readTab(tab.id); } catch { page = { url: tab?.url ?? '', title: tab?.title ?? '', html: '', selHtml: '', selText: '' }; }
  const tabs = [...document.querySelectorAll('.seg button')];
  const readable = !!page.html;
  tabs.find(b => b.dataset.mode === 'page').disabled = !readable;
  tabs.find(b => b.dataset.mode === 'selection').disabled = !page.selText;
  // Catch first, as Settings says: Selection only when something is.
  const first = prefs.mode;
  let mode = first === 'link' ? 'link' : first === 'selection' && page.selText ? 'selection' : readable ? 'page' : page.selText ? 'selection' : 'link';
  let clip;
  const choose = m => {
    mode = m;
    for (const b of tabs) b.setAttribute('aria-selected', String(b.dataset.mode === m));
    $('go-word').textContent = WORDS[m];
    clip = extract(core, page, m);
    preview(clip, m);
    // Nothing to catch where the browser shows no address.
    $('go').disabled = !page.url;
  };
  for (const b of tabs) b.onclick = () => !b.disabled && choose(b.dataset.mode);
  choose(mode);

  const go = async () => {
    if ($('go').disabled) return;
    // Pictures from other sites, as Settings says: Ask asks in the click
    // itself (as the browser needs), and a browser that already allows it
    // doesn't ask again; Never leaves them links.
    const outside = clip.fetch.some(p => { try { return new URL(p.url).origin !== new URL(page.url).origin; } catch { return false; } });
    if (outside && prefs.pictures !== 'never') {
      const asking = api.permissions.request(ALL_SITES);
      try { await asking; } catch { /* declined: they stay links */ }
    }
    $('go').disabled = true;
    try {
      const where = await catchClip(core, clip, $('line').value, page.url);
      $('go').className = 'go done';
      $('go').replaceChildren(icon('check'), Object.assign(document.createElement('span'), { textContent: 'Caught' }));
      $('into').textContent = where;
      $('devices').textContent = '';
      setTimeout(() => window.close(), 1200);
    } catch (e) {
      $('go').disabled = false;
      $('into').className = 'error';
      $('into').textContent = e.message || 'Not sent. Try again.';
    }
  };
  $('go').onclick = go;
  $('line').addEventListener('keydown', e => { if (e.key === 'Enter') go(); });
  // The shortcut again, with the popup open: catch at once. Whatever the
  // browser has it as (a person may have changed it, or set it at all).
  const bound = (await api.commands.getAll().catch(() => [])).find(c => c.name === '_execute_action')?.shortcut || '';
  // "Alt+Shift+C", or on a Mac "⌥⇧C".
  const mac = { '⌘': 'command', '⌥': 'alt', '⇧': 'shift', '⌃': 'ctrl' };
  const parts = (bound.includes('+') ? bound.split('+') : [...bound].map(c => mac[c] ?? c)).map(p => p.trim().toLowerCase());
  const letter = parts.at(-1) ?? '';
  if (/^[a-z0-9]$/.test(letter)) {
    const want = { alt: parts.includes('alt'), shift: parts.includes('shift'), ctrl: parts.includes('ctrl'), meta: parts.includes('command') || parts.includes('macctrl') };
    document.addEventListener('keydown', e => {
      const key = /^(?:Key|Digit)(.)$/.exec(e.code)?.[1]?.toLowerCase();
      if (key === letter && e.altKey === want.alt && e.shiftKey === want.shift && e.ctrlKey === want.ctrl && e.metaKey === want.meta) { e.preventDefault(); go(); }
    });
  }
}

/** The clip's first lines, plain, and its pictures. */
function preview(clip, mode) {
  const prev = $('prev');
  prev.replaceChildren();
  const lines = clip.markdown.split('\n').map(l => l.replace(/!\[\[[^\]]*\]\]|!\[[^\]]*\]\([^)]*\)/g, '').replace(/^#+\s*|[*_`>]/g, '').replace(/\[([^\]]*)\]\([^)]*\)/g, '$1').trim()).filter(Boolean);
  if (mode === 'selection') {
    prev.append(Object.assign(document.createElement('div'), { className: 'quote', textContent: lines.join(' ').slice(0, 280) }));
  } else {
    prev.append(Object.assign(document.createElement('b'), { textContent: clip.title }));
    const first = lines[0] === clip.title ? lines.slice(1) : lines;
    prev.append(Object.assign(document.createElement('p'), { textContent: first.join(' ').slice(0, 220) }));
  }
  const pics = [...clip.inside.map(p => URL.createObjectURL(new Blob([p.bytes], { type: mimeOf(p.name) }))), ...clip.fetch.map(p => p.url)];
  if (pics.length) {
    const row = document.createElement('div');
    row.className = 'pics';
    for (const src of pics.slice(0, 2)) row.append(Object.assign(document.createElement('div'), { style: `background-image:url("${src.replace(/"/g, '%22')}")` }));
    if (pics.length > 2) row.append(Object.assign(document.createElement('div'), { textContent: `+${pics.length - 2}` }));
    prev.append(row);
  }
  prev.append(Object.assign(document.createElement('div'), { className: 'fade' }));
}

/** Settings as kept; Pictures starts from the answer given before Settings. */
async function settingsKept() {
  const kept = await api.storage.local.get(['pictures', 'mode', 'askedPictures']);
  let pictures = kept.pictures;
  if (!pictures) {
    pictures = !kept.askedPictures ? 'ask' : (await api.permissions.contains(ALL_SITES).catch(() => false)) ? 'always' : 'never';
    api.storage.local.set({ pictures });
  }
  return { pictures, mode: kept.mode || 'selection' };
}

/** The gear, the settings view, and the links at the foot. */
async function settings(from) {
  $('gear').hidden = false;
  $('links').hidden = false;
  const open = on => {
    $('settings').hidden = !on;
    $(from).hidden = on;
    $('gear').hidden = on;
  };
  $('gear').onclick = () => open(true);
  $('back').onclick = () => open(false);

  const segment = (id, value, set) => {
    const buttons = [...$(id).querySelectorAll('button')];
    const show = v => { for (const b of buttons) b.setAttribute('aria-checked', String(b.dataset.v === v)); };
    show(value);
    for (const b of buttons) b.onclick = async () => show(await set(b.dataset.v) ?? b.dataset.v);
  };
  segment('set-pictures', prefs.pictures, async v => {
    // Always asks the browser now, in this click; turned down, it stays Ask.
    if (v === 'always' && !(await api.permissions.request(ALL_SITES).catch(() => false))) v = 'ask';
    if (v === 'never') await api.permissions.remove(ALL_SITES).catch(() => false);
    prefs.pictures = v;
    await api.storage.local.set({ pictures: v });
    return v;
  });
  segment('set-mode', prefs.mode, async v => {
    prefs.mode = v;
    await api.storage.local.set({ mode: v });
  });

  const firefox = browserName() === 'Firefox';
  const commands = await api.commands.getAll().catch(() => []);
  $('shortcut').textContent = commands.find(c => c.name === '_execute_action')?.shortcut || 'Not set';
  $('change-shortcut').hidden = firefox;
  $('shortcut-firefox').hidden = !firefox;
  $('change-shortcut').onclick = () => api.tabs.create({ url: `${browserName() === 'Edge' ? 'edge' : 'chrome'}://extensions/shortcuts` });

  const paired = !!core.state?.paired;
  const { names } = await api.storage.local.get('names');
  const n = core.state?.devices || 0;
  // A muted label, as the other rows; whom, in full ink.
  const whom = names || (n === 1 ? '1 device' : `${n} devices`);
  $('paired-with').replaceChildren(...(paired ? ['Paired with ', Object.assign(document.createElement('b'), { textContent: whom })] : ['Not paired']));
  $('unpair').hidden = !paired;
  let sure;
  $('unpair').onclick = async () => {
    // Asks once more on the button itself, then forgets this browser's keys.
    if (!sure) {
      sure = setTimeout(() => { sure = null; $('unpair').textContent = 'Unpair'; $('unpair').classList.remove('sure'); }, 4000);
      $('unpair').textContent = 'Unpair?';
      $('unpair').classList.add('sure');
      return;
    }
    await api.storage.local.remove(['keys', 'devices', 'names']);
    location.reload();
  };
}
