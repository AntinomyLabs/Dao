// The few words the capsule shows, in the interface language chosen in the main window. A
// message says which step did not go as planned and what came of it, then why and where to fix
// it, never a service's name first.

import type { CapsuleMessage } from '../shared/api';
import type { UiLang } from '../shared/lang';

type Step = CapsuleMessage['step'];
type Cause = Exclude<CapsuleMessage['cause'], 'other' | 'none'>;

const en = {
  cancel: 'Cancel',
  finish: 'Finish',
  transcribing: 'Transcribing',
  polishing: 'Cleaning up',
  inserting: 'Inserting',
  step: {
    recognition: 'Recognition failed, nothing typed',
    cleanup: 'Cleanup skipped, typed as spoken',
    noSpeech: 'No speech heard',
    copied: 'No text field, copied instead',
  } satisfies Record<Step, string>,
  cause: {
    noKey: 'No API key',
    keyRejected: 'API key rejected',
    openrouterKey: "That's an OpenRouter key",
    noCredits: 'Out of credits',
    spendingLimit: "The key's spending limit is reached",
    modelNotAllowed: "The key can't use this model",
    mayTrain: 'This model is only served by providers that may train on it',
    noModel: 'Model not found',
    notice: 'Read the note on online services first',
    timeout: 'It took too long',
    network: 'No connection',
  } satisfies Record<Cause, string>,
  /** Where each step is set up, as the Settings tabs are named. */
  place: { recognition: 'Settings › Recognition', cleanup: 'Settings › Dictate' },
};

const zh: typeof en = {
  cancel: '取消',
  finish: '完成',
  transcribing: '识别中',
  polishing: '整理中',
  inserting: '输入中',
  step: {
    recognition: '识别没成功，什么也没输入',
    cleanup: '整理没成功，已按原话输入',
    noSpeech: '没听到说话',
    copied: '没找到输入框，已复制到剪贴板',
  },
  cause: {
    noKey: '还没填 API 密钥',
    keyRejected: 'API 密钥不对',
    openrouterKey: '这里填的是 OpenRouter 的密钥',
    noCredits: '账户余额不足',
    spendingLimit: '密钥到了消费上限',
    modelNotAllowed: '这个密钥不能用这个模型',
    mayTrain: '这个模型只有可能拿数据训练的服务商',
    noModel: '找不到这个模型',
    notice: '还没看联网须知',
    timeout: '等太久了',
    network: '网络连不上',
  },
  place: { recognition: '设置 › 识别', cleanup: '设置 › 整理' },
};

export type CapsuleStrings = typeof en;

export const capsuleStrings = (lang: UiLang): CapsuleStrings => (lang === 'zh' ? zh : en);

/** Causes fixed in Settings, so the message says where. */
const FIXED_IN_SETTINGS = new Set<CapsuleMessage['cause']>([
  'noKey',
  'keyRejected',
  'openrouterKey',
  'noCredits',
  'spendingLimit',
  'modelNotAllowed',
  'mayTrain',
  'noModel',
  'notice',
]);

/** The message's two lines: what happened, then why and where to fix it ('' when the first says it all). */
export function messageLines(message: CapsuleMessage, t: CapsuleStrings): [string, string] {
  const { step, cause, detail } = message;
  if (cause === 'none') return [t.step[step], ''];
  const why = cause === 'other' ? detail : t.cause[cause];
  const place = (step === 'recognition' || step === 'cleanup') && FIXED_IN_SETTINGS.has(cause) ? t.place[step] : '';
  return [t.step[step], place ? `${why} · ${place}` : why];
}
