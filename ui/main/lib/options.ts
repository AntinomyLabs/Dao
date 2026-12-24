// The choices offered for settings with a fixed set of values, in one place so Home, Settings
// and the walkthrough offer them the same way.

import type { AfterRecognition, Language, RecognitionProvider } from '../../shared/api';
import { uiLangs, type UiLang } from '../../shared/lang';
import type { ChoiceOption } from '../components/Choice';
import { appInfo } from '../state/app';
import type { Strings } from '../strings';

export const afterRecognitionOptions = (t: Strings): ChoiceOption<AfterRecognition>[] => [
  { value: 'asSpoken', label: t.after.asSpoken, note: t.after.asSpokenNote },
  { value: 'dictate', label: t.after.dictate, note: t.after.dictateNote },
];

/** On this computer first: the system's own recognizer where there is one, then a download. */
export const recognitionOptions = (t: Strings): ChoiceOption<RecognitionProvider>[] => [
  ...(appInfo().appleSpeech ? [{ value: 'apple' as const, label: t.recognition.apple, note: t.recognition.appleNote }] : []),
  { value: 'local', label: t.recognition.local, note: t.recognition.localNote },
  { value: 'openai', label: 'OpenAI', note: t.recognition.openaiNote },
  { value: 'openrouter', label: 'OpenRouter', note: t.recognition.openrouterNote },
];

export const UI_LANG_OPTIONS: ChoiceOption<UiLang>[] = uiLangs.map(([value, { name }]) => ({ value, label: name }));

/** Written in their own language, so they read the same in every interface language. */
export const LANGUAGES: { value: Language; label: string }[] = [
  { value: 'zh-CN', label: '简体中文' },
  { value: 'zh-TW', label: '繁體中文' },
  { value: 'en', label: 'English' },
  { value: 'ja', label: '日本語' },
  { value: 'ko', label: '한국어' },
];
