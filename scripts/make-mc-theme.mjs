// Minecraft themes: font, backgrounds, widget sprites and click sound from game version 1.21.11 → <app>/icons/ui/mc/
// Like the item icons these are Mojang's, so they are built on your PC and never committed.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { PNG } from 'pngjs';

const SRC = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const MC = path.join(SRC, 'mc-assets', 'jar', 'assets', 'minecraft');
const OUT = path.join(SRC, '..', 'icons', 'ui', 'mc');
fs.mkdirSync(OUT, { recursive: true });

const files = {
  button: 'gui/sprites/widget/button', button_highlighted: 'gui/sprites/widget/button_highlighted', slot: 'gui/sprites/container/slot',
  slot_highlight: 'gui/sprites/container/slot_highlight_front', toast: 'gui/sprites/toast/advancement',
  ...Object.fromEntries(['checkbox', 'checkbox_highlighted', 'checkbox_selected', 'checkbox_selected_highlighted', 'slider', 'slider_handle', 'slider_handle_highlighted'].map(n => [n, `gui/sprites/widget/${n}`])),
  'bg-light': 'block/birch_planks', 'bg-dark': 'block/dirt',
};
for (const [name, tex] of Object.entries(files)) fs.copyFileSync(path.join(MC, 'textures', `${tex}.png`), path.join(OUT, `${name}.png`));
fs.copyFileSync(path.join(SRC, 'mc-assets', 'sounds', 'click.ogg'), path.join(OUT, 'click.ogg'));

// ---------- bitmap font → TrueType, one square per pixel ----------
const PX = 100, UPM = 8 * PX; // font-size 16px = 2 screen pixels per font pixel
const glyphs = new Map(); // code point → { adv, loops }

/** Outline of the filled pixels: collect cell edges, drop the shared ones, chain the rest into loops. */
function trace(on, w, h) {
  const next = new Map();
  const add = (x1, y1, x2, y2) => { const k = `${x1},${y1}`; (next.get(k) ?? next.set(k, []).get(k)).push([x2, y2]); };
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    if (!on(x, y)) continue;
    if (!on(x, y - 1)) add(x, y, x + 1, y);
    if (!on(x + 1, y)) add(x + 1, y, x + 1, y + 1);
    if (!on(x, y + 1)) add(x + 1, y + 1, x, y + 1);
    if (!on(x - 1, y)) add(x, y + 1, x, y);
  }
  const loops = [];
  for (const [k, outs] of next) while (outs.length) {
    const start = k.split(',').map(Number), loop = [start];
    let p = outs.pop();
    while (p[0] !== start[0] || p[1] !== start[1]) { loop.push(p); p = next.get(`${p[0]},${p[1]}`).pop(); }
    // keep corners only
    loops.push(loop.filter((c, i) => {
      const a = loop.at(i - 1), b = loop[(i + 1) % loop.length];
      return !((a[0] === c[0] && c[0] === b[0]) || (a[1] === c[1] && c[1] === b[1]));
    }));
  }
  return loops;
}

const { providers } = JSON.parse(fs.readFileSync(path.join(MC, 'font', 'include', 'default.json'), 'utf8'));
for (const p of providers.filter(q => q.type === 'bitmap')) {
  const img = PNG.sync.read(fs.readFileSync(path.join(MC, 'textures', p.file.replace('minecraft:', ''))));
  const rows = p.chars.map(r => [...r]);
  const cw = img.width / rows[0].length, ch = img.height / rows.length;
  rows.forEach((row, ry) => row.forEach((c, rx) => {
    const cp = c.codePointAt(0);
    if (!cp || cp > 0xffff || glyphs.has(cp)) return;
    const on = (x, y) => x >= 0 && y >= 0 && x < cw && y < ch && img.data[((ry * ch + y) * img.width + rx * cw + x) * 4 + 3] > 0;
    let w = 0;
    for (let y = 0; y < ch; y++) for (let x = 0; x < cw; x++) if (on(x, y)) w = Math.max(w, x + 1);
    if (!w) return;
    glyphs.set(cp, { adv: (w + 1) * PX, loops: trace(on, cw, ch).map(l => l.map(([x, y]) => [x * PX, (p.ascent - y) * PX])) });
  }));
}
for (const cp of [0x20, 0xa0]) glyphs.set(cp, { adv: 4 * PX, loops: [] });
glyphs.set(0x202f, { adv: 2 * PX, loops: [] });

const u16 = (...v) => { const b = Buffer.alloc(v.length * 2); v.forEach((n, i) => b.writeUInt16BE(n & 0xffff, i * 2)); return b; };
const u32 = (...v) => { const b = Buffer.alloc(v.length * 4); v.forEach((n, i) => b.writeUInt32BE(n >>> 0, i * 4)); return b; };
const pad = b => Buffer.concat([b, Buffer.alloc((4 - (b.length % 4)) % 4)]);

const list = [[null, { adv: 6 * PX, loops: [] }], ...[...glyphs].sort((a, b) => a[0] - b[0])];
const box = { x0: 0, y0: 0, x1: 0, y1: 0 };
let maxPts = 0, maxLoops = 0;
const outlines = list.map(([, g]) => {
  const pts = g.loops.flat();
  if (!pts.length) return Buffer.alloc(0);
  const xs = pts.map(q => q[0]), ys = pts.map(q => q[1]);
  const b = [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)];
  box.x0 = Math.min(box.x0, b[0]); box.y0 = Math.min(box.y0, b[1]); box.x1 = Math.max(box.x1, b[2]); box.y1 = Math.max(box.y1, b[3]);
  maxPts = Math.max(maxPts, pts.length); maxLoops = Math.max(maxLoops, g.loops.length);
  let end = -1;
  const delta = i => u16(...pts.map((q, k) => q[i] - (k ? pts[k - 1][i] : 0)));
  return pad(Buffer.concat([u16(g.loops.length, ...b), u16(...g.loops.map(l => (end += l.length))), u16(0), Buffer.alloc(pts.length, 1), delta(0), delta(1)]));
});
const loca = [0];
for (const o of outlines) loca.push(loca.at(-1) + o.length);

// cmap format 4, one segment per character
const cps = list.slice(1).map(([cp]) => cp), seg = cps.length + 1, sh = Math.floor(Math.log2(seg));
const ends = [...cps, 0xffff], deltas = [...cps.map((cp, i) => i + 1 - cp), 1];
const sub = Buffer.concat([u16(4, 16 + seg * 8, 0, seg * 2, 2 << sh, sh, seg * 2 - (2 << sh)), u16(...ends), u16(0), u16(...ends), u16(...deltas), u16(...ends.map(() => 0))]);
const ASC = 10 * PX, DESC = 2 * PX, maxAdv = Math.max(...list.map(([, g]) => g.adv));
const names = [[1, 'Minecraft'], [2, 'Regular'], [4, 'Minecraft'], [6, 'Minecraft']].map(([id, s]) => [id, Buffer.from(s, 'utf16le').swap16()]);
let off = 0;
const tables = {
  'OS/2': Buffer.concat([u16(4, 5 * PX, 400, 5, 0, PX, PX, 0, 0, PX, PX, 0, 0, 50, 300, 0), Buffer.alloc(10), u32(3, 0, 0, 0), Buffer.from('MTRC'), u16(0x40, cps[0], cps.at(-1), ASC, -DESC, 0, ASC, DESC), u32(1, 0), u16(5 * PX, 7 * PX, 0, 32, 1)]),
  cmap: Buffer.concat([u16(0, 1, 3, 1), u32(12), sub]),
  glyf: Buffer.concat(outlines),
  head: Buffer.concat([u32(0x10000, 0x10000, 0, 0x5f0f3cf5), u16(3, UPM), Buffer.alloc(16), u16(box.x0, box.y0, box.x1, box.y1, 0, 8, 2, 1, 0)]),
  hhea: Buffer.concat([u32(0x10000), u16(ASC, -DESC, 0, maxAdv, 0, 0, box.x1, 1, 0, 0, 0, 0, 0, 0, 0, list.length)]),
  hmtx: u16(...list.flatMap(([, g]) => [g.adv, g.loops.length ? Math.min(...g.loops.flat().map(q => q[0])) : 0])),
  loca: u32(...loca),
  maxp: Buffer.concat([u32(0x10000), u16(list.length, maxPts, maxLoops, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0)]),
  name: Buffer.concat([u16(0, names.length, 6 + names.length * 12), ...names.map(([id, b]) => { const r = u16(3, 1, 0x409, id, b.length, off); off += b.length; return r; }), ...names.map(n => n[1])]),
  post: Buffer.concat([u32(0x30000, 0), u16(-PX, PX), u32(0, 0, 0, 0, 0)]),
};
const sum = b => { let s = 0; const q = pad(b); for (let i = 0; i < q.length; i += 4) s = (s + q.readUInt32BE(i)) >>> 0; return s; };
const tags = Object.keys(tables), n = tags.length, e = Math.floor(Math.log2(n));
let pos = 12 + n * 16;
const dir = tags.map(tag => { const b = tables[tag]; const r = Buffer.concat([Buffer.from(tag.padEnd(4)), u32(sum(b), pos, b.length)]); pos += pad(b).length; return r; });
const font = Buffer.concat([u32(0x10000), u16(n, 16 << e, e, n * 16 - (16 << e)), ...dir, ...tags.map(tag => pad(tables[tag]))]);
const headAt = font.readUInt32BE(12 + tags.indexOf('head') * 16 + 8);
font.writeUInt32BE((0xb1b0afba - sum(font)) >>> 0, headAt + 8);
fs.writeFileSync(path.join(OUT, 'minecraft.ttf'), font);
console.log(`[mc-theme] ${list.length} glyphs, ${(font.length / 1024).toFixed(0)} KB → ${OUT}`);
