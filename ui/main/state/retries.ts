// The failed dictations being recognized again. Kept outside the History page, so that one shows
// as under way after leaving and coming back, and is not sent, and paid for, twice.

import { retryDictation } from '../../shared/api';
import { notifyError } from './notices';
import { createStore } from './store';

/** Their ids. */
export const retrying = createStore<string[]>([]);

export async function retry(id: string) {
  if (retrying.get().includes(id)) return;
  retrying.update((ids) => [...ids, id]);
  try {
    await retryDictation(id);
  } catch (error) {
    notifyError(error);
  } finally {
    retrying.update((ids) => ids.filter((other) => other !== id));
  }
}
