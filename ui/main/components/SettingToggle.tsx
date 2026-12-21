import type { ReactNode } from 'react';
import { setSetting, useSetting, type BooleanSetting } from '../state/settings';
import { Row } from './Row';
import { Toggle } from './Toggle';

/** A row with a switch bound to one on/off setting. */
export function SettingToggle({ name, title, note }: { name: BooleanSetting; title: ReactNode; note?: ReactNode }) {
  const on = useSetting(name);
  const id = `setting-${name}`;
  return (
    <Row id={id} title={title} note={note}>
      <Toggle checked={on} onChange={(next) => setSetting(name, next)} labelledBy={id} />
    </Row>
  );
}
