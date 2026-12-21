// The interface language: English or Chinese. useT() gives the strings of the current one;
// switching re-renders the components that read them.

import { setInterfaceLanguage } from '../shared/api';
import { savedLang, saveLang, type UiLang } from '../shared/lang';
import { createStore, useStore } from './state/store';
import { en, zh, type Strings } from './strings';

const lang = createStore<UiLang>(savedLang());
const DICTIONARIES: Record<UiLang, Strings> = { en, zh };

/** The document says its language, and the tray menu follows it. */
function apply(l: UiLang) {
  document.documentElement.lang = l === 'zh' ? 'zh-CN' : 'en';
  setInterfaceLanguage(l).catch(console.warn);
}
apply(lang.get());

export const useT = (): Strings => useStore(lang, (l) => DICTIONARIES[l]);
/** The strings outside a component, e.g. for a notice. */
export const strings = (): Strings => DICTIONARIES[lang.get()];
export const useLang = (): UiLang => useStore(lang);

export function setLang(next: UiLang) {
  saveLang(next);
  apply(next);
  lang.set(next);
}
