import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import './ui/app.css';
import './ui/themes.css';
import './ui/motion.css';
import { FURINA } from './core/types';
import { App } from './ui/App';

// Block the browser context menu / reload shortcuts that feel out of place in a desktop app.
document.addEventListener('contextmenu', e => { if (!(e.target as HTMLElement).closest('input')) e.preventDefault(); });

// left out of the normal build entirely
const Decor = FURINA ? (await import('./ui/furina/Decor')).Decor : undefined;
if (FURINA) document.title = 'MTR Check list · Furina Edition';

createRoot(document.getElementById('root')!).render(<StrictMode><App decor={Decor} /></StrictMode>);
