// A setting edited as text: the field shows what is typed at once and saves it a moment after
// typing stops (or on leaving the field), so a key press is not a write to disk.

import { useCallback, useEffect, useRef, useState } from 'react';
import type { Settings } from '../../shared/api';
import { getSetting, setSetting, useSetting } from './settings';

const DELAY_MS = 500;

/** With `onLeave`, saves only on leaving the field (or Enter), never in the middle of typing. */
export function useDraftSetting<K extends keyof Settings>(name: K, onLeave = false) {
  const saved = useSetting(name);
  const [value, setValue] = useState(saved);
  const pending = useRef<{ value: Settings[K]; timer: number } | null>(null);

  // follow changes made elsewhere, unless the user is in the middle of typing
  useEffect(() => {
    if (!pending.current) setValue(saved);
  }, [saved]);

  const save = useCallback(() => {
    const edit = pending.current;
    if (!edit) return;
    clearTimeout(edit.timer);
    pending.current = null;
    if (edit.value === getSetting(name)) return;
    // shows the stored value again if the save was cancelled (the note on online services)
    void setSetting(name, edit.value).then(() => {
      if (!pending.current) setValue(getSetting(name));
    });
  }, [name]);

  // saves what is still pending when the field goes away, e.g. on switching pages
  useEffect(() => save, [save]);

  const change = (next: Settings[K]) => {
    setValue(next);
    if (pending.current) clearTimeout(pending.current.timer);
    pending.current = { value: next, timer: onLeave ? 0 : window.setTimeout(save, DELAY_MS) };
  };

  return { value, change, flush: save };
}
