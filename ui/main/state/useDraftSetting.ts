// A setting edited as text: the field shows what is typed at once and saves it a moment after
// typing stops (or on leaving the field), so a key press is not a write to disk.

import { useCallback, useEffect, useRef, useState } from 'react';
import type { Settings } from '../../shared/api';
import { keepDraft, keptDraft } from './drafts';
import { getSetting, setSetting, useSetting, type StringSetting } from './settings';

const DELAY_MS = 500;

/** With `onLeave`, saves only on leaving the field (or Enter), never in the middle of typing. */
export function useDraftSetting<K extends StringSetting>(name: K, onLeave = false) {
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
    const settle = () => {
      if (pending.current) return;
      keepDraft(name, null);
      // the stored value again, if the save was cancelled (the note on online services)
      setValue(getSetting(name));
    };
    if (edit.value === getSetting(name)) settle();
    else void setSetting(name, edit.value).then(settle);
  }, [name]);

  // the window was closed in the middle of typing, before anything could be saved: that is leaving too
  useEffect(() => {
    const kept = keptDraft(name) as Settings[K] | null;
    if (kept === null) return;
    setValue(kept);
    pending.current = { value: kept, timer: 0 };
    save();
  }, [name, save]);

  // saves what is still pending when the field goes away, e.g. on switching pages
  useEffect(() => save, [save]);

  const change = (next: Settings[K]) => {
    setValue(next);
    keepDraft(name, next);
    if (pending.current) clearTimeout(pending.current.timer);
    pending.current = { value: next, timer: onLeave ? 0 : window.setTimeout(save, DELAY_MS) };
  };

  return { value, change, flush: save };
}
