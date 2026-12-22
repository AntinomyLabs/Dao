// What the dictation is doing now, and the last thing it produced. Fed by events from the Rust
// side; read by the sidebar, Home and the walkthrough.

import { getDictationState, getHistory, on, type DictationState, type HistoryItem } from '../../shared/api';
import { createStore } from './store';

export const dictation = createStore<DictationState>({ phase: 'idle', rewrites: false, message: null });

/** Shown on Home whether or not history is saved. */
export const lastDictation = createStore<HistoryItem | null>(null);

export async function loadDictation() {
  let heard = false;
  await on('dictation-state', (state) => {
    heard = true;
    dictation.set(state);
  });
  const state = await getDictationState();
  if (!heard) dictation.set(state); // else the event is newer than the answer
  on('dictation-done', (item) => item.failed || lastDictation.set(item));
  await readLastDictation();
}

/** The newest one in History, once the one shown is deleted there. */
export async function readLastDictation() {
  const history = await getHistory();
  lastDictation.set(history.find((item) => !item.failed) ?? null);
}
