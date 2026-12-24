// The interface language. useT() gives the strings of the current one; switching re-renders the
// components that read them.

import { changeLanguage } from '../shared/api';
import { savedLang, saveLang, UI_LANGS, type UiLang } from '../shared/lang';
import { messageStrings } from '../shared/messages';
import { createStore, useStore } from './state/store';
import { STRINGS, type Strings } from './strings';

const lang = createStore<UiLang>(savedLang());

function apply(l: UiLang) {
  document.documentElement.lang = UI_LANGS[l].locale;
}
apply(lang.get());

export const useT = (): Strings => useStore(lang, (l) => STRINGS[l]);
/** The strings outside a component, e.g. for a notice. */
export const strings = (): Strings => STRINGS[lang.get()];
export const useLang = (): UiLang => useStore(lang);
/** For Intl: how numbers and lists are written. */
export const useLocale = (): string => UI_LANGS[useLang()].locale;

export function setLang(next: UiLang) {
  saveLang(next);
  apply(next);
  lang.set(next);
  void changeLanguage(next, messageStrings(next).tray);
}
