// Totals over the saved history, for the cards on Home.

import type { HistoryItem } from '../../../shared/api';
import type { Strings } from '../../strings';

const TYPING_WORDS_PER_MINUTE = 40;
// each of these characters is a word of its own; everything else is split on spaces
const CJK = /[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}]/gu;
const WORD = /[\p{L}\p{N}]+/gu;

export function countWords(text: string) {
  const cjk = text.match(CJK)?.length ?? 0;
  const rest = text.replace(CJK, ' ').match(WORD)?.length ?? 0;
  return cjk + rest;
}

export function totals(all: HistoryItem[]) {
  // a rewrite is not text the user spoke
  const items = all.filter((item) => !item.failed && item.original === null);
  let words = 0;
  let seconds = 0;
  for (const item of items) {
    words += countWords(item.text);
    seconds += item.seconds;
  }
  const savedMinutes = Math.max(0, Math.round(words / TYPING_WORDS_PER_MINUTE - seconds / 60));
  return { dictations: items.length, words, seconds, savedMinutes };
}

/** "42 s", "12 min", "1 h 5 min". */
export function duration(seconds: number, units: Strings['home']['units']) {
  if (seconds < 60) return `${Math.round(seconds)} ${units.s}`;
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) return `${minutes} ${units.min}`;
  return `${Math.floor(minutes / 60)} ${units.h} ${minutes % 60} ${units.min}`;
}
