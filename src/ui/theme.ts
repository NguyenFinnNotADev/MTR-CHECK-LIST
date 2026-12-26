import type { MouseEvent } from 'react';
import { flushSync } from 'react-dom';
import { isGlass, type Theme } from '../core/types';
import { assetBase } from '../platform';
import { animOn } from './motion';

const MC = `${assetBase}icons/ui/mc/`;
let mcFont: FontFace | null = null;

/** Switch the page to a theme. The Minecraft ones take their font and textures from the app's icons folder. */
export function applyTheme(theme: Theme) {
  const root = document.documentElement;
  const base = isGlass(theme) ? 'glass' : theme;
  root.dataset.theme = base;
  if (theme === base) delete root.dataset.skin; else root.dataset.skin = theme;
  try { localStorage.setItem('mtr-theme', base); } catch { /* only used to colour the next splash screen */ }
  if (theme.startsWith('mc') && !mcFont) {
    for (const n of ['button', 'button_highlighted', 'slot', 'slot_highlight', 'bg-light', 'bg-dark', 'checkbox', 'checkbox_highlighted', 'checkbox_selected', 'checkbox_selected_highlighted', 'slider', 'slider_handle', 'slider_handle_highlighted', 'toast']) root.style.setProperty(`--mc-${n}`, `url("${MC}${n}.png")`);
    mcFont = new FontFace('Minecraft', `url("${MC}minecraft.ttf")`);
    document.fonts.add(mcFont);
  }
}

/** Change theme with the new look spreading out from the click. */
export function revealTheme(e: MouseEvent, change: () => void) {
  if (!animOn() || !document.startViewTransition) return change();
  const box = e.currentTarget.getBoundingClientRect();
  const x = e.clientX || box.x + box.width / 2, y = e.clientY || box.y + box.height / 2; // keyboard: from the card
  const r = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y));
  void document.startViewTransition(() => flushSync(change)).ready.then(() => {
    document.documentElement.animate({ clipPath: [`circle(0 at ${x}px ${y}px)`, `circle(${r}px at ${x}px ${y}px)`] },
      { duration: 620, easing: 'cubic-bezier(.4,0,.1,1)', pseudoElement: '::view-transition-new(root)' });
  }).catch(() => { /* skipped by a newer transition: the theme itself has changed */ });
}
