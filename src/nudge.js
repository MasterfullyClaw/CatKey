// Little reminders of the keys: Cat Start and Cat Finder show the shortcut that opens them,
// and a way to give them one when none does.

const MAC_MODS = { Ctrl: '⌃', Alt: '⌥', Shift: '⇧', Win: '⌘' };
const WIN_MODS = { Win: 'Win', Ctrl: 'Ctrl', Alt: 'Alt', Shift: 'Shift' };
const MAC_ORDER = ['Ctrl', 'Alt', 'Shift', 'Win'];
const WIN_ORDER = ['Win', 'Ctrl', 'Alt', 'Shift'];
const KEY_NAMES = { Space: 'Space', Enter: 'Enter', Esc: 'Esc', Backspace: '⌫', Tab: 'Tab', Left: '←', Right: '→', Up: '↑', Down: '↓' };

/** "Win+Alt+Space" → ['⌥', '⌘', 'Space'] on a Mac, ['Win', 'Alt', 'Space'] on Windows. */
export function keyCaps(str, mac) {
  const parts = String(str || '').split('+').map((p) => p.trim()).filter(Boolean);
  if (!parts.length) return [];
  const key = parts.pop();
  const mods = new Set(parts.map((p) => p.replace(/^(L|R)(?=Win|Ctrl|Alt|Shift)/, '')));
  const out = (mac ? MAC_ORDER : WIN_ORDER).filter((m) => mods.has(m)).map((m) => (mac ? MAC_MODS : WIN_MODS)[m]);
  const k = key.replace(/^(L|R)(?=Win|Ctrl|Alt|Shift)/, '');
  out.push((mac ? MAC_MODS : WIN_MODS)[k] || KEY_NAMES[k] || k);
  return out;
}

/** The keycaps as elements, for a chip. */
export function capsEl(str, mac) {
  const box = document.createElement('span');
  box.className = 'nk-caps';
  for (const c of keyCaps(str, mac)) {
    const k = document.createElement('kbd');
    k.textContent = c;
    box.append(k);
  }
  return box;
}

/**
 * Fill `el` with the keys that open `tool`: "⌥ ⌘ Space opens Cat Start". With none, a small
 * "Give it keys" button. `invoke` is the page's own.
 */
export async function showToolKeys(el, { invoke, tool, name, mac, words = 'opens this anywhere' }) {
  if (!el) return;
  const keys = (await invoke('tool_keys', { tool }).catch(() => null)) || [];
  el.textContent = '';
  if (keys.length) {
    el.classList.remove('none');
    el.title = `${keyCaps(keys[0], mac).join(mac ? '' : ' + ')} ${words}. Change it in Cat Key.`;
    el.append(capsEl(keys[0], mac));
    const w = document.createElement('span');
    w.className = 'nk-w';
    w.textContent = words;
    el.append(w);
    el.onclick = () => invoke('tool_keys_set', { tool, name }).catch(() => {});
  } else {
    el.classList.add('none');
    el.title = `No keys open ${name} yet. Choose some in Cat Key.`;
    const w = document.createElement('span');
    w.className = 'nk-w';
    w.textContent = `Give ${name} keys`;
    el.append(w);
    el.onclick = () => invoke('tool_keys_set', { tool, name }).catch(() => {});
  }
}
