import type { Theme } from '../core/types';
import { assetBase } from '../platform';

const MC = `${assetBase}icons/ui/mc/`;
let mcFont: FontFace | null = null;

/** Switch the page to a theme. The Minecraft ones take their font and textures from the app's icons folder. */
export function applyTheme(theme: Theme) {
  const root = document.documentElement;
  root.dataset.theme = theme;
  try { localStorage.setItem('mtr-theme', theme); } catch { /* only used to colour the next splash screen */ }
  if (theme.startsWith('mc') && !mcFont) {
    for (const n of ['button', 'button_highlighted', 'slot', 'bg-light', 'bg-dark']) root.style.setProperty(`--mc-${n}`, `url("${MC}${n}.png")`);
    mcFont = new FontFace('Minecraft', `url("${MC}minecraft.ttf")`);
    document.fonts.add(mcFont);
  }
}
