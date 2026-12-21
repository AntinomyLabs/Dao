import { ChevronsUpDown } from 'lucide-react';
import { useEffect, useId, useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import type { ModelList } from '../../../shared/api';
import { useT } from '../../i18n';
import { shortName } from '../../lib/models';
import { ModelSearch } from './ModelSearch';
import './model-picker.css';

interface Props {
  value: string;
  /** The service's list; null while it is first read. */
  list: ModelList | null;
  onChange: (model: string) => void;
  /** Id of the row's title. */
  labelledBy: string;
}

/**
 * The model in use, and the service's list to search and choose from. Any id can be typed in
 * too: services take models they do not list, and some have no list.
 */
export function ModelPicker({ value, list, onChange, labelledBy }: Props) {
  const t = useT();
  const id = useId();
  const button = useRef<HTMLButtonElement>(null);
  const pop = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  const current = list?.models.find((m) => m.id === value);
  const name = current && current.name !== current.id ? shortName(current.name) : null;

  // the list floats over everything (the top layer), so it follows its button when a page scrolls
  useEffect(() => {
    if (!open) return;
    const follow = () => place(button.current!, pop.current!);
    window.addEventListener('scroll', follow, true);
    window.addEventListener('resize', follow);
    return () => {
      window.removeEventListener('scroll', follow, true);
      window.removeEventListener('resize', follow);
    };
  }, [open]);

  const choose = (model: string) => {
    pop.current!.hidePopover();
    if (model !== value) onChange(model);
  };

  return (
    <>
      <button
        ref={button}
        id={`${id}-button`}
        type="button"
        className="picker-button"
        popoverTarget={`${id}-list`}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-labelledby={`${labelledBy} ${id}-button`}
        onKeyDown={(e) => {
          if (e.key === 'ArrowDown' && !open) {
            e.preventDefault();
            pop.current!.showPopover();
          }
        }}
      >
        <span className="picker-current">
          {name && <span className="picker-name">{name}</span>}
          <span className={value ? 'picker-id' : 'picker-id unset'}>{value || t.picker.choose}</span>
        </span>
        <ChevronsUpDown />
      </button>
      <div
        ref={pop}
        id={`${id}-list`}
        popover="auto"
        className="picker-pop"
        onBeforeToggle={(e) => {
          if (e.newState !== 'open') return;
          place(button.current!, pop.current!);
          // drawn before it shows, so its search field takes the focus as it opens and no key is lost
          flushSync(() => setOpen(true));
        }}
        onToggle={(e) => {
          if (e.newState === 'closed') setOpen(false);
          // brings the model in use into view, now that the list is shown
          else e.currentTarget.querySelector('[data-active]')?.scrollIntoView({ block: 'nearest' });
        }}
        // Tab or Shift+Tab out of the search closes it, as a click elsewhere does
        onBlur={(e) => {
          const to = e.relatedTarget;
          if (to && !e.currentTarget.contains(to)) e.currentTarget.hidePopover();
        }}
      >
        {open && <ModelSearch list={list} value={value} onChoose={choose} />}
      </div>
    </>
  );
}

const GAP = 6;
const EDGE = 12;
const TALLEST = 440;

/** Under the button when there is room, over it otherwise; right edges lined up. */
function place(button: HTMLElement, pop: HTMLElement) {
  const r = button.getBoundingClientRect();
  const below = innerHeight - r.bottom - GAP - EDGE;
  const above = r.top - GAP - EDGE;
  const down = below >= 320 || below >= above;
  Object.assign(pop.style, {
    top: down ? `${r.bottom + GAP}px` : 'auto',
    bottom: down ? 'auto' : `${innerHeight - r.top + GAP}px`,
    right: `${Math.max(EDGE, innerWidth - r.right)}px`,
    maxHeight: `${Math.min(TALLEST, down ? below : above)}px`,
  });
}
