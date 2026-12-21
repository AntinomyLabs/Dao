// The note on online services, asked from anywhere and shown by the one <CloudNotice/> in App.

import { createStore, useStore } from './store';

/** Settles the open question; null while none is open. */
const question = createStore<((ok: boolean) => void) | null>(null);

/** Shows the note and resolves true if the user goes on, false if they cancel. */
export function confirmOnline(): Promise<boolean> {
  question.get()?.(false);
  return new Promise((resolve) =>
    question.set((ok) => {
      question.set(null);
      resolve(ok);
    }),
  );
}

export const answerOnline = (ok: boolean) => question.get()?.(ok);
export const useOnlineQuestion = () => useStore(question, (q) => q !== null);
