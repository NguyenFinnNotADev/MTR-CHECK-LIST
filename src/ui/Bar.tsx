import { useEffect, useRef } from 'react';
import { animOn, isMc } from './motion';

/** Progress bar. A light sweeps over it once whenever the value changes. */
export function Bar({ value, className = 'pb' }: { value: number; className?: string }) {
  const fill = useRef<HTMLElement>(null);
  const before = useRef(value);
  useEffect(() => {
    if (before.current === value) return;
    before.current = value;
    if (animOn() && !isMc()) fill.current?.animate({ transform: ['translateX(-100%)', 'translateX(100%)'] }, { duration: 1100, delay: 250, easing: 'ease-in-out', pseudoElement: '::after' });
  }, [value]);
  return <span className={className}><i ref={fill} style={{ width: `${value * 100}%` }} /></span>;
}
