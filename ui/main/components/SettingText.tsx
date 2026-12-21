import type { InputHTMLAttributes } from 'react';
import { useDraftSetting } from '../state/useDraftSetting';
import type { StringSetting } from '../state/settings';

interface Props extends Omit<InputHTMLAttributes<HTMLInputElement>, 'value' | 'onChange' | 'name'> {
  name: StringSetting;
  /** Save only on leaving the field or Enter, e.g. an address that half typed points anywhere. */
  saveOnLeave?: boolean;
}

/** A text input bound to one setting. Saves a moment after typing stops, and on leaving. */
export function SettingText({ name, saveOnLeave, ...rest }: Props) {
  const draft = useDraftSetting(name, saveOnLeave);
  return (
    <input
      className="input"
      spellCheck={false}
      autoComplete="off"
      {...rest}
      value={draft.value ?? ''}
      onChange={(e) => draft.change(e.target.value)}
      onKeyDown={(e) => e.key === 'Enter' && draft.flush()}
      onBlur={draft.flush}
    />
  );
}
