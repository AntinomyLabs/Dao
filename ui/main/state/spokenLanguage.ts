// The language a new user dictates in, until they say otherwise.

import { spokenLanguage } from '../lib/spokenLanguage';
import { getSetting, setSetting } from './settings';

const KEY = 'dao.spoken-language-guessed';

/** Once, before the walkthrough shows it: a choice made there, or later, is never touched. */
export async function guessSpokenLanguage() {
  if (getSetting('onboarded')) return;
  try {
    if (localStorage.getItem(KEY)) return;
    localStorage.setItem(KEY, 'yes');
  } catch {
    return; // storage blocked: better no guess than the same one at every start
  }
  const guess = spokenLanguage(navigator.languages);
  if (guess !== getSetting('language')) await setSetting('language', guess);
}
