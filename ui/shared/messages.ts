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
  rewriting: 'Rewriting',
  /** Beside the meter, while what is said is about the selected text. */
  rewrite: 'Rewrite',
  inserting: 'Inserting',
  noSound: 'No sound yet',
  button: { undo: 'Undo', retry: 'Retry' },
  step: {
    recognition: 'Not recognized, nothing typed',
    cleanup: 'Cleanup skipped, typed as spoken',
    noSpeech: 'No speech heard',
    copied: 'No text field, copied instead',
    maybeTyped: 'No text field? It’s copied as well',
    notTyped: 'Couldn’t type the text',
    cancelled: 'Cancelled',
    microphone: 'Couldn’t start listening',
    silent: 'The microphone gave no sound',
    interrupted: 'The microphone dropped out',
    nothingSelected: 'No text selected',
    selectionTooLong: 'Too much text selected',
    stillTyping: 'Still typing the last one',
    rewrite: 'Not rewritten, your text is as it was',
    unchanged: 'Nothing changed',
    notReplaced: 'Couldn’t put the new text in place',
  } satisfies Record<Step, string>,
  /** Instead of the above when it is kept in History. */
  saved: { recognition: 'Not recognized, recording kept', notTyped: 'Couldn’t type it; it’s in History' },
  cause: {
    noKey: 'No API key',
    keyRejected: 'Key rejected',
    openrouterKey: "That's an OpenRouter key",
    noCredits: 'Out of credits',
    spendingLimit: 'Limit reached',
    modelNotAllowed: 'Not for this key',
    mayTrain: 'It may train on you',
    noModel: 'No such model',
    notice: 'Read the note first',
    address: 'No service at this address',
    timeout: 'It took too long',
    network: 'No connection',
    badAnswer: 'Bad answer. Wi-Fi sign-in?',
    notUsed: 'The model’s answer didn’t fit',
    tooLong: 'Too long to send',
    keychain: 'The keychain is locked',
    noMicrophone: 'No microphone',
    notDownloaded: 'No model yet',
    microphoneNotAllowed: 'Not allowed',
    quit: 'Dao quit first',
  } satisfies Record<Cause, string>,
  /** What to do about it, when nothing more is known. */
  hint: {
    silent: 'Is it muted?',
    interrupted: 'Some words may be missing',
    nothingSelected: 'Select what to change, then try again',
    selectionTooLong: 'Up to 6,000 characters at a time',
    stillTyping: 'Try again in a moment',
    unchanged: 'Try saying it another way',
    notReplaced: 'It’s copied, ready to paste',
  } as Partial<Record<Step, string>>,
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
  rewriting: '改写中',
  rewrite: '改写',
  inserting: '输入中',
  noSound: '还没有声音',
  button: { undo: '撤销', retry: '重试' },
  step: {
    recognition: '识别没成功，什么也没输入',
    cleanup: '整理没成功，已按原话输入',
    noSpeech: '没听到说话',
    copied: '没找到输入框，已复制到剪贴板',
    maybeTyped: '好像没有输入框，文字也复制好了',
    notTyped: '文字没能输入',
    cancelled: '已取消',
    microphone: '没能开始录音',
    silent: '麦克风没有声音',
    interrupted: '麦克风中途断开过',
    nothingSelected: '没有选中文字',
    selectionTooLong: '选中的文字太长',
    stillTyping: '上一段还没输入完',
    rewrite: '没改成，原文没动',
    unchanged: '原文没有变化',
    notReplaced: '没能放回原处',
  },
  saved: { recognition: '识别没成功，录音已保留', notTyped: '文字没能输入，在历史里' },
  cause: {
    noKey: '还没填 API 密钥',
    keyRejected: 'API 密钥不对',
    openrouterKey: '这里填的是 OpenRouter 的密钥',
    noCredits: '账户余额不足',
    spendingLimit: '密钥到了消费上限',
    modelNotAllowed: '这个密钥不能用这个模型',
    mayTrain: '用这个模型可能会被拿去训练',
    noModel: '找不到这个模型',
    notice: '还没看联网须知',
    address: '这个地址上没有可用的服务',
    timeout: '等太久了',
    network: '网络连不上',
    badAnswer: '回答读不懂，网络可能要先登录',
    notUsed: '模型的回答不合适，没有采用',
    tooLong: '录音太长，这个服务收不下',
    keychain: '钥匙串没给出密钥',
    noMicrophone: '找不到麦克风',
    notDownloaded: '模型还没下载',
    microphoneNotAllowed: '还没允许使用麦克风',
    quit: '道先退出了',
  },
  hint: {
    silent: '是不是静音了',
    interrupted: '可能漏了几个字，请看一眼',
    nothingSelected: '先选中要改的那段，再按一次',
    selectionTooLong: '一次最多改 6,000 字',
    stillTyping: '稍后再改',
    unchanged: '换个说法再试试',
    notReplaced: '改好的文字已复制，直接粘贴就行',
  },
  place: { recognition: '设置 › 识别', cleanup: '设置 › 整理', microphone: '设置 › 通用', permission: '设置 › 权限' },
};

export type MessageStrings = typeof en;

export const messageStrings = (lang: UiLang): MessageStrings => (lang === 'zh' ? zh : en);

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
