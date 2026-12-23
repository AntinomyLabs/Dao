// Which hotkey in Settings is listening for new keys. One at a time: the next keys pressed are
// meant for one setting only.

import { recordHotkey, stopRecordingHotkey, type Hotkey } from '../../shared/api';
import { createStore } from './store';

export type HotkeySetting = 'hotkey' | 'rewriteHotkey';

/** An object of its own for each recording, so a late answer is not taken for the next one's. */
export const recording = createStore<{ setting: HotkeySetting } | null>(null);

/** The keys pressed next, or null when none came. Ends a recording for the other setting. */
export async function recordFor(setting: HotkeySetting): Promise<Hotkey | null> {
  const mine = { setting };
  const isCurrent = () => recording.get() === mine;
  recording.set(mine);
  try {
    const keys = await recordHotkey();
    return isCurrent() ? keys : null;
  } catch (reason) {
    if (isCurrent()) throw reason;
    return null;
  } finally {
    if (isCurrent()) recording.set(null);
  }
}

/** Does nothing when another setting is being recorded by now. */
export function stopRecordingFor(setting: HotkeySetting) {
  if (recording.get()?.setting !== setting) return;
  recording.set(null);
  void stopRecordingHotkey();
}
