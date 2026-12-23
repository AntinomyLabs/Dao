// Text typed in Settings and not saved yet. Kept in localStorage at every change, because closing
// the window ends its page at once, too soon to save anything then.

const key = (name: string) => `dao.draft.${name}`;

export function keptDraft(name: string): string | null {
  try {
    return localStorage.getItem(key(name));
  } catch {
    return null; // storage blocked: a draft lasts until the window closes
  }
}

/** Null: saved, or nothing changed after all. */
export function keepDraft(name: string, text: string | null) {
  try {
    if (text === null) localStorage.removeItem(key(name));
    else localStorage.setItem(key(name), text);
  } catch {
    // as above
  }
}
