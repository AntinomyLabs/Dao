// Which of the languages 道 can be spoken to in fits the system's.

import type { Language } from '../../shared/api';

/** Chinese is in traditional characters where the tag says so ("zh-Hant-HK"), or only names such a region ("zh-TW"). */
function spoken(tag: string): Language | undefined {
  const [language, ...rest] = tag.toLowerCase().split('-');
  if (language === 'zh') return !rest.includes('hans') && rest.some((part) => ['hant', 'tw', 'hk', 'mo'].includes(part)) ? 'zh-TW' : 'zh-CN';
  return (['en', 'ja', 'ko'] as const).find((known) => known === language);
}

/** The first of the system's languages (as `navigator.languages` lists them) that does; else English. */
export const spokenLanguage = (tags: readonly string[]): Language =>
  tags.map(spoken).find((language) => language !== undefined) ?? 'en';
