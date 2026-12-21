// Numbers and times written for people, in the interface language.

import type { UiLang } from '../../shared/lang';

const locale = (lang: UiLang) => (lang === 'zh' ? 'zh-CN' : 'en');

/** "3 minutes ago", "yesterday", "3 天前". */
export function timeAgo(at: number, lang: UiLang, now = Date.now()) {
  const rtf = new Intl.RelativeTimeFormat(locale(lang), { numeric: 'auto', style: 'long' });
  const minutes = Math.round((at - now) / 60_000);
  if (Math.abs(minutes) < 1) return rtf.format(0, 'second');
  if (Math.abs(minutes) < 60) return rtf.format(minutes, 'minute');
  const hours = Math.round(minutes / 60);
  if (Math.abs(hours) < 24) return rtf.format(hours, 'hour');
  return rtf.format(Math.round(hours / 24), 'day');
}

/** "14:02": the time of day, for lists already grouped by day. */
export function clock(at: number, lang: UiLang) {
  return new Intl.DateTimeFormat(locale(lang), { hour: '2-digit', minute: '2-digit' }).format(at);
}

const DAY_MS = 86_400_000;
const midnight = (at: number) => new Date(at).setHours(0, 0, 0, 0);

/** "Today", "Yesterday", "Friday, December 18"; the year only when it is not this one. */
export function day(at: number, lang: UiLang, words: { today: string; yesterday: string }, now = Date.now()) {
  const ago = Math.round((midnight(now) - midnight(at)) / DAY_MS);
  if (ago === 0) return words.today;
  if (ago === 1) return words.yesterday;
  const otherYear = new Date(at).getFullYear() !== new Date(now).getFullYear();
  return new Intl.DateTimeFormat(locale(lang), {
    weekday: 'long',
    month: 'long',
    day: 'numeric',
    ...(otherYear ? { year: 'numeric' } : {}),
  }).format(at);
}

export const size = (mb: number) => (mb >= 1000 ? `${(mb / 1000).toFixed(1)} GB` : `${Math.round(mb)} MB`);

export const seconds = (s: number) => `${s.toFixed(1)} s`;
