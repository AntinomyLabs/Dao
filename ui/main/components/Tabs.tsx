import type { KeyboardEvent } from 'react';
import { useThumb } from './useThumb';

interface Props<I extends string> {
  ids: readonly I[];
  labels: Record<I, string>;
  value: I;
  onChange: (id: I) => void;
  /** Prefix for element ids; the panel is `${prefix}-panel`. */
  prefix: string;
}

/** Tabs as a segmented pill. Arrow keys move between them, as in any tab list. */
export function Tabs<I extends string>({ ids, labels, value, onChange, prefix }: Props<I>) {
  const group = useThumb<HTMLDivElement>(value);

  const onKey = (e: KeyboardEvent<HTMLButtonElement>) => {
    const step = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (!step) return;
    e.preventDefault();
    const next = ids[(ids.indexOf(value) + step + ids.length) % ids.length];
    onChange(next);
    document.getElementById(`${prefix}-${next}`)?.focus();
  };

  return (
    <div ref={group} className="seg big" role="tablist">
      <span className="thumb" />
      {ids.map((id) => (
        <button
          key={id}
          type="button"
          role="tab"
          id={`${prefix}-${id}`}
          data-on={id === value}
          aria-selected={id === value}
          aria-controls={`${prefix}-panel`}
          tabIndex={id === value ? 0 : -1}
          onClick={() => onChange(id)}
          onKeyDown={onKey}
        >
          {labels[id]}
        </button>
      ))}
    </div>
  );
}
