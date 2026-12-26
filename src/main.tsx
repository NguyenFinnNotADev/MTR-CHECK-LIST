import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import './ui/app.css';
import './ui/themes.css';
import './ui/motion.css';
import { FURINA } from './core/types';
import { App } from './ui/App';
import { dropHiddenAnimations } from './ui/motion';

// Block the browser context menu / reload shortcuts that feel out of place in a desktop app.
document.addEventListener('contextmenu', e => { if (!(e.target as HTMLElement).closest('input')) e.preventDefault(); });

dropHiddenAnimations();

// spelled out (not FURINA) so the bundler can leave the theme and its font out of the normal build
const Decor = import.meta.env.VITE_EDITION === 'furina' ? (await import('./ui/furina/Decor')).Decor : undefined;
if (FURINA) document.title = 'MTR Check list · Furina Edition';

createRoot(document.getElementById('root')!).render(<StrictMode><App decor={Decor} /></StrictMode>);
