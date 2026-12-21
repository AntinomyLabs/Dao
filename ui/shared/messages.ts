// The words for how a dictation is going and what went wrong with it, in the interface language.
// A message says which step did not go as planned and what came of it, then why and where to fix
// it, never a service's name first. The capsule shows them, and History the reasons.

import type { CapsuleMessage, Why } from './api';
import type { UiLang } from './lang';

type Step = CapsuleMessage['step'];
type Cause = Exclude<Why['cause'], 'other' | 'none'>;

const en = {
  cancel: 'Cancel',
  finish: 'Finish',
  transcribing: 'Transcribing',
  polishing: 'Cleaning up',
  inserting: 'Inserting',
  noSound: 'No sound yet',
  button: { undo: 'Undo', retry: 'Retry' },
  step: {
    recognition: 'Not recognized, nothing typed',
    cleanup: 'Cleanup skipped, typed as spoken',
    noSpeech: 'No speech heard',
    copied: 'No text field, copied instead',
    notTyped: 'Couldn’t type the text',
    cancelled: 'Cancelled',
    microphone: 'Couldn’t start listening',
    silent: 'The microphone gave no sound',
  } satisfies Record<Step, string>,
  /** Instead of the above when it is kept in History. */
  saved: { recognition: 'Not recognized, recording kept', notTyped: 'Couldn’t type it; it’s in History' },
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
    noMicrophone: 'No microphone',
    microphoneNotAllowed: 'Not allowed',
  } satisfies Record<Cause, string>,
  checkMicrophone: 'Is it muted?',
  /** The tabs of Settings, as they are named there. */
  place: {
    recognition: 'Settings › Recognition',
    cleanup: 'Settings › Dictate',
    microphone: 'Settings › General',
    permission: 'Settings › Permissions',
  },
};

const zh: typeof en = {
  cancel: '取消',
  finish: '完成',
  transcribing: '识别中',
  polishing: '整理中',
  inserting: '输入中',
  noSound: '还没有声音',
  button: { undo: '撤销', retry: '重试' },
  step: {
    recognition: '识别没成功，什么也没输入',
    cleanup: '整理没成功，已按原话输入',
    noSpeech: '没听到说话',
    copied: '没找到输入框，已复制到剪贴板',
    notTyped: '文字没能输入',
    cancelled: '已取消',
    microphone: '没能开始录音',
    silent: '麦克风没有声音',
  },
  saved: { recognition: '识别没成功，录音已保留', notTyped: '文字没能输入，在历史里' },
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
    noMicrophone: '找不到麦克风',
    microphoneNotAllowed: '还没允许使用麦克风',
  },
  checkMicrophone: '是不是静音了',
  place: { recognition: '设置 › 识别', cleanup: '设置 › 整理', microphone: '设置 › 通用', permission: '设置 › 权限' },
};

export type MessageStrings = typeof en;

export const messageStrings = (lang: UiLang): MessageStrings => (lang === 'zh' ? zh : en);

/** Causes that pass on their own: there is nothing to change in Settings. */
const PASSING = new Set<Why['cause']>(['timeout', 'network', 'other', 'none']);

/** Where in Settings to put it right ('' when there is no such place). */
function place({ step, cause }: CapsuleMessage, t: MessageStrings): string {
  if (cause === 'microphoneNotAllowed') return t.place.permission;
  if (step === 'microphone' || step === 'silent') return t.place.microphone;
  if ((step === 'recognition' || step === 'cleanup') && !PASSING.has(cause)) return t.place[step];
  return '';
}

/** The reason in words, e.g. "No connection"; the service's own words when there are none here. */
export const reason = ({ cause, detail }: Why, t: MessageStrings): string =>
  cause === 'none' ? '' : cause === 'other' ? detail : t.cause[cause];

/** The message's two lines: what happened, then why and where to fix it ('' when the first says it all). */
export function messageLines(message: CapsuleMessage, t: MessageStrings): [string, string] {
  const { step, saved } = message;
  const what = saved && (step === 'recognition' || step === 'notTyped') ? t.saved[step] : t.step[step];
  const why = step === 'silent' && message.cause === 'none' ? t.checkMicrophone : reason(message, t);
  return [what, [why, place(message, t)].filter(Boolean).join(' · ')];
}
