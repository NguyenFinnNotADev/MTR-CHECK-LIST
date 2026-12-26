import { useEffect, useLayoutEffect, useRef, type HTMLAttributes } from 'react';
import { animOn, SPRING } from './motion';

/** A row (or column) of options with one highlight that glides to the child with class "on", stretching on the way. */
export function Glide({ nav, className = '', children, ...rest }: HTMLAttributes<HTMLElement> & { nav?: boolean }) {
  const box = useRef<HTMLElement>(null);
  const pill = useRef<HTMLElement>(null);
  const last = useRef<Element | null>(null);

  const place = (glide: boolean) => {
    const el = pill.current!, on = box.current!.querySelector<HTMLElement>(':scope > .on');
    if (!on) { el.style.opacity = '0'; last.current = null; return; }
    const px = (left: number, top: number, width: number, height: number) => ({ left: `${left}px`, top: `${top}px`, width: `${width}px`, height: `${height}px` });
    const to = [on.offsetLeft, on.offsetTop, on.offsetWidth, on.offsetHeight] as const;
    if (glide && last.current && last.current !== on && animOn()) {
      const s = getComputedStyle(el); // where it is right now, also in the middle of another glide
      const from = [s.left, s.top, s.width, s.height].map(parseFloat) as [number, number, number, number];
      el.getAnimations().forEach(a => a.cancel());
      const l = Math.min(from[0], to[0]), t = Math.min(from[1], to[1]);
      const w = Math.max(from[0] + from[2], to[0] + to[2]) - l, h = Math.max(from[1] + from[3], to[1] + to[3]) - t;
      const across = Math.abs(from[0] - to[0]) > Math.abs(from[1] - to[1]);
      const stretched = across ? px(l, t + 2, w, h - 4) : px(l + 5, t, w - 10, h);
      el.animate([{ ...px(...from), easing: 'cubic-bezier(.4,0,.6,1)' }, { ...stretched, offset: 0.24, easing: SPRING }, px(...to)], { duration: 620 });
    }
    Object.assign(el.style, px(...to), { opacity: '1' });
    last.current = on;
  };
  useLayoutEffect(() => place(true));
  useEffect(() => {
    const ro = new ResizeObserver(() => place(false)); // font, theme or window size changed
    ro.observe(box.current!);
    return () => ro.disconnect();
  }, []);

  const Tag = (nav ? 'nav' : 'div') as 'div';
  return <Tag {...rest} ref={box as React.RefObject<HTMLDivElement>} className={`glide ${className}`}><i className="pill" ref={pill} aria-hidden />{children}</Tag>;
}
