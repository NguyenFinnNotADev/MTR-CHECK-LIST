import { useEffect, type RefObject } from 'react';

const NS = 'http://www.w3.org/2000/svg';
const BEZEL = 30, RADIUS = 24, STRENGTH = 70;

/** Displacement map of a rounded glass slab: flat in the middle, bending the backdrop inwards near the rim. */
function lensMap(w: number, h: number): string {
  const c = document.createElement('canvas');
  c.width = Math.ceil(w / 2); c.height = Math.ceil(h / 2); // half size is enough, the map is smooth
  const g = c.getContext('2d')!;
  const img = g.createImageData(c.width, c.height);
  for (let y = 0; y < c.height; y++) for (let x = 0; x < c.width; x++) {
    const px = x * 2 + 1 - w / 2, py = y * 2 + 1 - h / 2;
    const qx = Math.abs(px) - (w / 2 - RADIUS), qy = Math.abs(py) - (h / 2 - RADIUS);
    const ox = Math.max(qx, 0), oy = Math.max(qy, 0), len = Math.hypot(ox, oy);
    const depth = RADIUS - len - Math.min(Math.max(qx, qy), 0); // distance to the rim
    const bend = depth < BEZEL ? (1 - Math.max(depth, 0) / BEZEL) ** 2 : 0;
    const nx = len ? ox / len : qx > qy ? 1 : 0, ny = len ? oy / len : qx > qy ? 0 : 1;
    const i = (y * c.width + x) * 4;
    img.data[i] = 128 - 127 * bend * nx * Math.sign(px);
    img.data[i + 1] = 128 - 127 * bend * ny * Math.sign(py);
    img.data[i + 2] = 128;
    img.data[i + 3] = 255;
  }
  g.putImageData(img, 0, 0);
  return c.toDataURL();
}

/** Liquid Glass: refract what scrolls under `ref`. The map depends on the size, so it follows resizes. */
export function useLens(ref: RefObject<HTMLElement | null>, on: boolean) {
  useEffect(() => {
    const el = ref.current;
    if (!on || !el) return;
    const svg = document.createElementNS(NS, 'svg');
    svg.setAttribute('width', '0'); svg.setAttribute('height', '0');
    svg.style.position = 'absolute';
    document.body.appendChild(svg);
    const ro = new ResizeObserver(() => {
      const w = el.offsetWidth, h = el.offsetHeight;
      if (!w || !h) return;
      const box = `x="0" y="0" width="${w}" height="${h}"`;
      svg.innerHTML = `<filter id="mtr-lens" filterUnits="userSpaceOnUse" color-interpolation-filters="sRGB" ${box}>`
        + `<feImage href="${lensMap(w, h)}" ${box} preserveAspectRatio="none" result="map"/>`
        + `<feDisplacementMap in="SourceGraphic" in2="map" scale="${STRENGTH}" xChannelSelector="R" yChannelSelector="G"/></filter>`;
      el.style.setProperty('--lens', 'url(#mtr-lens)');
    });
    ro.observe(el);
    return () => { ro.disconnect(); svg.remove(); el.style.removeProperty('--lens'); };
  }, [ref, on]);
}
