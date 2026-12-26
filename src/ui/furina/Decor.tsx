import { useEffect, useRef } from 'react';
import { useStore } from '../../store';
import { watchIdle } from '../motion';
import './furina.css';

// x (% of the window), size (px), seconds per rise, start offset (s)
const BUBBLES = [[4, 150, 38, 12], [16, 70, 27, 3], [31, 190, 46, 30], [44, 90, 30, 18], [57, 130, 35, 6], [71, 240, 52, 25], [84, 80, 26, 14], [92, 170, 41, 35]];
const FRAME = 33; // every frame makes the glass blur again, and slow drifting looks the same at 30 fps

/** Bubbles behind the glass and the swaying bow. */
export function Decor() {
  const box = useRef<HTMLDivElement>(null);
  const bow = useRef<HTMLElement>(null);
  const moving = useStore(s => s.settings.anim !== 'off');
  useEffect(() => {
    const bubbles = [...box.current!.children] as HTMLElement[];
    let t = 0; // seconds of movement so far
    const draw = () => {
      BUBBLES.forEach(([, size, sec, at], i) => {
        const p = ((t + at) % sec) / sec;
        bubbles[i].style.transform = `translate(${(Math.sin(p * 9) * 16).toFixed(1)}px, ${(innerHeight - p * (innerHeight + size + 20)).toFixed(1)}px)`;
      });
      bow.current!.style.transform = `rotate(${(14 + Math.sin(t * 1.4) * 3.5).toFixed(2)}deg)`;
    };
    draw();
    if (!moving) return;
    let timer: ReturnType<typeof setInterval> | undefined;
    const unwatch = watchIdle(idle => {
      clearInterval(timer);
      timer = idle ? undefined : setInterval(() => { t += FRAME / 1000; draw(); }, FRAME);
    });
    return () => { unwatch(); clearInterval(timer); };
  }, [moving]);
  return (
    <>
      <div className="furina-decor" aria-hidden ref={box}>
        {BUBBLES.map(([x, size], i) => <i key={i} className="bubble" style={{ left: `${x}%`, width: size, height: size }} />)}
      </div>
      <b className="furina-bow" ref={bow} aria-hidden />
    </>
  );
}
