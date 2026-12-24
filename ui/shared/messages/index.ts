// The words for how a dictation is going and what went wrong with it, in the interface language.
// A message says which step did not go as planned and what came of it, then why and where to fix
// it, never a service's name first. The fewer words, the better: it is gone in a few seconds. The capsule shows them, and History the reasons.

import type { CapsuleMessage, Why } from '../api';
import type { UiLang } from '../lang';
import { en, type MessageStrings } from './en';
import { zh } from './zh';

export type { MessageStrings };

const STRINGS: Record<UiLang, MessageStrings> = { en, zh };
export const messageStrings = (lang: UiLang): MessageStrings => STRINGS[lang];

/** Causes that pass on their own: there is nothing to change in Settings. */
const PASSING = new Set<Why['cause']>(['timeout', 'network', 'badAnswer', 'notUsed', 'keychain', 'other', 'none']);

/** Where in Settings to put it right ('' when there is no such place). */
function place({ step, cause }: CapsuleMessage, t: MessageStrings): string {
  if (cause === 'microphoneNotAllowed') return t.place.permission;
  if (step === 'microphone' || step === 'silent') return t.place.microphone;
  if (PASSING.has(cause)) return '';
  if (step === 'recognition') return t.place.recognition;
  return step === 'cleanup' || step === 'rewrite' ? t.place.cleanup : '';
}

/** The reason in words, e.g. "No connection"; the service's own words when there are none here. */
export const reason = ({ cause, detail }: Why, t: MessageStrings): string =>
  cause === 'none' ? '' : cause === 'other' ? detail : t.cause[cause];

/**
 * The message's two lines: what happened, then where to fix it and why ('' when the first says it
 * all). The place comes first, so that a long reason is what gets cut.
 */
export function messageLines(message: CapsuleMessage, t: MessageStrings): [string, string] {
  const { step, saved } = message;
  const what = saved && (step === 'recognition' || step === 'notTyped') ? t.saved[step] : t.step[step];
  const why = message.cause === 'none' ? (t.hint[step] ?? '') : reason(message, t);
  return [what, [place(message, t), why].filter(Boolean).join(' · ')];
}
