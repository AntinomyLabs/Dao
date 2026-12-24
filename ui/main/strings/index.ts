import type { UiLang } from '../../shared/lang';
import { en, type Strings } from './en';
import { zh } from './zh';

export type { Strings };
export const STRINGS: Record<UiLang, Strings> = { en, zh };
