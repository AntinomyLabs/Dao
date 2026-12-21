// The interface language (not the dictation language, which is a setting on the Rust side).
// Chosen in the main window and kept in localStorage, which both windows share.

export type UiLang = 'en' | 'zh';

const KEY = 'dao.lang';

/** The saved choice, else the system language. */
export function savedLang(): UiLang {
  let saved: string | null = null;
  try {
    saved = localStorage.getItem(KEY);
  } catch {
    // storage blocked: use the system language
  }
  if (saved === 'en' || saved === 'zh') return saved;
  return navigator.language.toLowerCase().startsWith('zh') ? 'zh' : 'en';
}

export function saveLang(lang: UiLang) {
  try {
    localStorage.setItem(KEY, lang);
  } catch {
    // storage blocked: the choice lasts until the window closes
  }
}

/** Calls back when the other window changes the language. */
export function onLangSaved(callback: (lang: UiLang) => void) {
  addEventListener('storage', (e) => {
    if (e.key === KEY) callback(savedLang());
  });
}
