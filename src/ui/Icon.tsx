import { useState } from 'react';
import { assetBase, iconUrl } from '../platform';
import { useStore } from '../store';

const PALETTE = ['#c9783f', '#5f9a45', '#3f7fd0', '#9b59b6', '#d9822b', '#16a085', '#c0392b', '#7f8c8d'];

export function Icon({ id, name, className = 'ico' }: { id: string; name: string; className?: string }) {
  const [broken, setBroken] = useState(id.startsWith('?') || id.startsWith('custom:'));
  if (broken) {
    let h = 0;
    for (const c of name) h = (h * 31 + c.charCodeAt(0)) >>> 0;
    return (
      <span className={`${className} fb`} style={{ background: PALETTE[h % PALETTE.length] }} aria-hidden>
        {name.trim()[0]?.toUpperCase() ?? '?'}
      </span>
    );
  }
  return <img className={className} src={iconUrl(id)} alt="" loading="lazy" onError={() => setBroken(true)} draggable={false} />;
}

/** Line icons on a 24×24 grid, drawn with the text colour. */
const PATHS = {
  pick: 'M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9zM14 3v6h6M12 12v6M9 15h6',
  materials: 'M10 6h11M10 12h11M10 18h11M3 6l1.5 1.5L7 5M3 12l1.5 1.5L7 11M3 18l1.5 1.5L7 17',
  plan: 'M12 21v-9M12 12c0-4 3-7 8-7 0 5-3 7-8 7M12 15c0-3-2.5-5.5-8-5.5 0 4 3 5.5 8 5.5',
  maps: 'M3 6l6-3 6 3 6-3v15l-6 3-6-3-6 3zM9 3v15M15 6v15',
  settings: 'M4 6h9M17 6h3M4 12h3M11 12h9M4 18h9M17 18h3M15 4v4M9 10v4M15 16v4',
  mini: 'M21 10V6a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v11a2 2 0 0 0 2 2h5M14 14h7v6h-7z',
  main: 'M4 5h16v14H4zM4 9h16',
  pin: 'M12 16v5M8 3h8M9 3v6l-3 4v3h12v-3l-3-4V3',
  note: 'M12 20h9M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z',
  rename: 'M12 20h9M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z',
  raw: 'M12 3l9 5-9 5-9-5zM3 13l9 5 9-5',
  history: 'M12 7v5l3 2M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0z',
  duplicate: 'M9 9h11v11H9zM5 15H4V4h11v1',
  reset: 'M3 4v5h5M3.5 9A9 9 0 1 1 3 13',
  delete: 'M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5',
  search: 'M18 11a7 7 0 1 1-14 0 7 7 0 0 1 14 0zM21 21l-5-5',
  export: 'M12 15V4M8 8l4-4 4 4M4 15v5h16v-5',
  import: 'M12 4v11M8 11l4 4 4-4M4 15v5h16v-5',
  folder: 'M3 6h6l2 3h10v10H3z',
  owned: 'M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM8 12l3 3 5-6',
  check: 'M5 12l5 5L20 7',
  close: 'M6 6l12 12M18 6L6 18',
  nofarm: 'M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM6 6l12 12',
  nonfarm: 'M3 20l6-12 4 7 2-3 6 8z',
  unknown: 'M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.7.3-1 .8-1 1.7M12 17h.01',
  missing: 'M12 3l8 4.5v9L12 21l-8-4.5v-9zM4 7.5l8 4.5 8-4.5M12 12v9',
  build: 'M12 21V10M4 21V14M20 21V5M2 21h20',
  warning: 'M12 4l10 17H2zM12 10v5M12 18h.01',
  location: 'M12 21c5-5 7-8 7-11a7 7 0 1 0-14 0c0 3 2 6 7 11zM14.5 10a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0z',
  language: 'M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18',
  animation: 'M13 3L5 14h6l-1 7 8-11h-6z',
  sort: 'M8 4v16M4 16l4 4 4-4M16 20V4M12 8l4-4 4 4',
  theme: 'M12 3a9 9 0 1 0 0 18c2 0 2-1.5 1.5-2.5-.7-1.5.3-3 2-3H18a3 3 0 0 0 3-3C21 7 17 3 12 3zM7.5 12h.01M9.5 8h.01M14.5 8h.01',
  chevron: 'M9 6l6 6-6 6',
  menu: 'M5 12h.01M12 12h.01M19 12h.01',
} as const;
export type UiIconName = keyof typeof PATHS;
/** Plain controls keep their line shape in the Minecraft themes; everything else becomes an item sprite. */
const SHAPES: UiIconName[] = ['chevron', 'menu', 'sort'];

export function UiIcon({ name, size = 18, className = '' }: { name: UiIconName; size?: number; className?: string }) {
  const pixel = useStore(s => s.settings.theme.startsWith('mc')) && !SHAPES.includes(name);
  if (pixel) return <img className={`ui-ico ${className}`} src={`${assetBase}icons/ui/${name}.png`} width={size} height={size} alt="" draggable={false} />;
  return <svg className={`ui-ico ${className}`} width={size} height={size} viewBox="0 0 24 24" aria-hidden><path d={PATHS[name]} /></svg>;
}

export function Slot({ id, name }: { id: string; name: string }) {
  return <div className="slot"><Icon id={id} name={name} /></div>;
}
