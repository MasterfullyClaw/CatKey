// The cat's own colours (fur, outline and toe beans), for the bits of cat drawn outside the
// main window: the switcher's paw and the paws on the Cat Island.

export const SKIN = { mochi: ['#FFF7F0', '#6B4A5E'], kuro: ['#2D2638', '#0E0A14'], tora: ['#FFB36B', '#7A3E12'], sora: ['#CFDBF1', '#43506E'] };
const HEX = /^#[0-9a-f]{6}$/i;
const rgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
export const lum = (h) => { const c = rgb(h).map((v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }); return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]; };
const contrast = (a, b) => { const x = lum(a), y = lum(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); };
const mix = (a, b, t) => `#${rgb(a).map((v, i) => Math.round(v + (rgb(b)[i] - v) * t).toString(16).padStart(2, '0')).join('')}`;

/** Toe beans in the accent, unless the accent melts into the fur: then a deeper shade of it. */
export function beanFor(ac, fur, line) {
  if (!HEX.test(ac || '')) return '#FF8CC6';
  if (!HEX.test(fur || '') || contrast(ac, fur) >= 1.45) return ac;
  return mix(ac, HEX.test(line || '') ? line : '#000000', 0.42);
}

/** { fur, line, bean, stripes } from the look the main window shares. */
export function furOf(u = {}) {
  const look = u.look || {};
  const base = SKIN[look.skin] || SKIN[u.skin] || SKIN.mochi;
  const c = look.colors || {};
  const fur = HEX.test(c.fur || '') ? c.fur : base[0];
  const line = HEX.test(c.line || '') ? c.line : base[1];
  return { fur, line, bean: beanFor(u.vars?.['--ac'], fur, line), stripes: look.skin === 'tora' || (look.patches || []).includes('stripes') };
}
