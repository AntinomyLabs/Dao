// What the dictation is doing now, and the last thing it produced. Fed by events from the Rust
// side; read by the sidebar, Home and the walkthrough.

import { getHistory, on, type DictationState, type HistoryItem } from '../../shared/api';
import { createStore } from './store';

export const dictation = createStore<DictationState>({ phase: 'idle', message: null });

/** Shown on Home whether or not history is saved. */
export const lastDictation = createStore<HistoryItem | null>(null);

export async function loadDictation() {
  on('dictation-state', (state) => dictation.set(state));
  on('dictation-done', (item) => item.failed || lastDictation.set(item));
  const history = await getHistory();
  lastDictation.set(history.find((item) => !item.failed) ?? null);
}
