import { useEffect, useRef, type CSSProperties } from 'react';

/**
 * The wall of dots behind the whole window, after the Antinomy Labs site. It reads the page and
 * the dictation state itself; pages only mark where its forms go:
 *
 * - `data-field="ring"`: an ensō of dots circles this element (the Home start button).
 * - `data-field="glyph"`: the dots draw 道 in this box (About).
 *
 * Without a mark the ring rests small and dim in the top right.
 */
export function Field() {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    let stop: (() => void) | undefined;
    let cancelled = false;
    import('./wall').then(({ startField }) => {
      if (!cancelled && ref.current) stop = startField(ref.current);
    });
    return () => {
      cancelled = true;
      stop?.();
    };
  }, []);
  return <div ref={ref} className="field" style={BOX} aria-hidden="true" />;
}

/** Behind everything, the size of the window, never in the way of the pointer. */
const BOX: CSSProperties = { position: 'fixed', inset: 0, zIndex: 0, pointerEvents: 'none' };
