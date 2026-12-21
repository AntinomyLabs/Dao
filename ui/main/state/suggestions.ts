// Words the user corrected by hand after a dictation, waiting on the Dictionary page. The Rust
// side finds them while the user works in other apps, so the count lives here for the sidebar.

import { acceptSuggestion, dismissSuggestion, getSuggestions, on, type Suggestion, type Term } from '../../shared/api';
import { notifyError } from './notices';
import { createStore } from './store';

export const suggestions = createStore<Suggestion[]>([]);

export function loadSuggestions() {
  on('suggestions-changed', suggestions.set);
  return getSuggestions().then(suggestions.set, notifyError);
}

/** Takes it into the dictionary and returns the dictionary, or nothing if that failed. */
export async function accept(id: string): Promise<Term[] | undefined> {
  suggestions.update((list) => list.filter((item) => item.id !== id));
  try {
    return await acceptSuggestion(id);
  } catch (error) {
    notifyError(error);
    getSuggestions().then(suggestions.set, notifyError);
  }
}

export async function dismiss(id: string) {
  suggestions.update((list) => list.filter((item) => item.id !== id));
  try {
    await dismissSuggestion(id);
  } catch (error) {
    notifyError(error);
  }
}
