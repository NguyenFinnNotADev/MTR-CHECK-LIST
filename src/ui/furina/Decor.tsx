import { useEffect } from 'react';
import './furina.css';

// x (% of the window), size (px), seconds per rise, start offset (s)
const BUBBLES = [[4, 150, 38, 12], [16, 70, 27, 3], [31, 190, 46, 30], [44, 90, 30, 18], [57, 130, 35, 6], [71, 240, 52, 25], [84, 80, 26, 14], [92, 170, 41, 35]];

/** Bubbles behind the glass; everything else is drawn in furina.css. */
export function Decor() {
  // the app often sits beside the game: stop moving while it is not the active window
  useEffect(() => {
    const root = document.documentElement;
    const set = () => { root.toggleAttribute('data-idle', !document.hasFocus()); };
    set();
    window.addEventListener('focus', set);
    window.addEventListener('blur', set);
    return () => { window.removeEventListener('focus', set); window.removeEventListener('blur', set); root.removeAttribute('data-idle'); };
  }, []);
  return (
    <div className="furina-decor" aria-hidden>
      {BUBBLES.map(([x, size, sec, at], i) => (
        <i key={i} className="bubble" style={{ left: `${x}%`, width: size, height: size, top: `${(at / sec) * 90}%`, animationDuration: `${sec}s`, animationDelay: `${at - sec}s` }} />
      ))}
    </div>
  );
}
