// The thumb of a segmented control: slides behind whichever option has data-on="true". It is
// placed with a transform and a width written straight to its style, so React does not render
// again and nothing around it is laid out again.

import { useLayoutEffect, useRef } from 'react';

export function useThumb<E extends HTMLElement>(selected: unknown) {
  const group = useRef<E>(null);

  useLayoutEffect(() => {
    const el = group.current;
    const thumb = el?.querySelector<HTMLElement>(':scope > .thumb');
    if (!el || !thumb) return;
    const place = () => {
      const on = el.querySelector<HTMLElement>(':scope > [data-on="true"]');
      thumb.style.opacity = on ? '' : '0';
      if (!on) return;
      thumb.style.width = `${on.offsetWidth}px`;
      thumb.style.transform = `translateX(${on.offsetLeft}px)`;
    };
    place();
    // labels change width when the font arrives or the language switches
    const observer = new ResizeObserver(place);
    observer.observe(el);
    const ready = requestAnimationFrame(() => (el.dataset.ready = ''));
    return () => {
      observer.disconnect();
      cancelAnimationFrame(ready);
    };
  }, [selected]);

  return group;
}
