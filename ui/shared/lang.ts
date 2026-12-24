// The interface language (not the dictation language, which is a setting on the Rust side).
// Chosen in the main window and kept in localStorage, which both windows share.

interface UiLanguage {
  /** In its own language, so whoever needs it can find it. */
  name: string;
  /** For the small switch at the foot of the sidebar. */
  short: string;
  /** How its numbers, dates and lists are written, and what the page says it is in. */
  locale: string;
}

/** Every interface language, in the order offered. A new one: see "Adding things" in ARCHITECTURE.md. */
const LANGS = {
  en: { name: 'English', short: 'EN', locale: 'en' },
  zh: { name: '中文', short: '中文', locale: 'zh-CN' },
} satisfies Record<string, UiLanguage>;

export type UiLang = keyof typeof LANGS;
export const UI_LANGS: Record<UiLang, UiLanguage> = LANGS;
/** As [id, language], to list them. */
export const uiLangs = Object.entries(UI_LANGS) as [UiLang, UiLanguage][];

const isUiLang = (id: string): id is UiLang => Object.hasOwn(UI_LANGS, id);

const KEY = 'dao.lang';

/** The saved choice, else the first of the system's languages there is, else English. */
export function savedLang(): UiLang {
  let saved: string | null = null;
  try {
    saved = localStorage.getItem(KEY);
  } catch {
    // storage blocked: use the system language
  }
  if (saved && isUiLang(saved)) return saved;
  // "zh-Hans-CN" and "zh-TW" are both 'zh'
  return navigator.languages.map((tag) => tag.toLowerCase().split('-')[0]).find(isUiLang) ?? 'en';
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
