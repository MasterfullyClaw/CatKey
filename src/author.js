// Who makes Cat Key, and where to find them and support them: in one place, so a new name,
// handle or link is one edit here. (The same name also sits in src-tauri/tauri.conf.json
// "publisher" and "copyright", src-tauri/Cargo.toml "authors", REPO in
// src-tauri/src/updater.rs when the repository moves, the README and docs/index.html.)

export const AUTHOR = {
  name: 'Obsessionist',
  handle: 'itsObsessionist',
  github: 'https://github.com/itsObsessionist',
  x: 'https://x.com/itsObsessionist',
  site: 'https://itsobsessionist.github.io/CatKey/',
  repo: 'itsObsessionist/CatKey',
};

// The ways to support Cat Key, as shown on the Support button and page.
export const SUPPORT_WAYS = [
  { id: 'kofi', icon: 'coffee', title: 'Ko-fi', sub: 'Tip once or every month', url: 'https://ko-fi.com/obsessionist' },
  { id: 'crypto', icon: 'coin', title: 'CryptoCoffee', sub: 'Tip in crypto from your wallet', url: 'https://cryptocoffee.dev/u/masterfully' },
];

// Where to follow Obsessionist: square tiles under the tips in the Support popover, and links on
// the Support page. A new one is one more line here. `mark` is a short text mark for the tile
// (a letter or two, never a brand's logo), `icon` an icon name from app.js for the page.
export const SOCIALS = [
  { id: 'x', title: 'X', mark: '𝕏', icon: 'link', sub: '@itsObsessionist', url: 'https://x.com/itsObsessionist' },
  { id: 'github', title: 'GitHub', mark: '</>', icon: 'link', sub: '@itsObsessionist', url: 'https://github.com/itsObsessionist' },
];

// Cat Key's own pages (not Obsessionist's): shown under his, in the same places. Empty until
// they exist; a new one is one more line here, the same shape as SOCIALS.
export const APP_SOCIALS = [];
