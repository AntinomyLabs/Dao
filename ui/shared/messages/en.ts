import type { CapsuleMessage, TrayWords, Why } from '../api';

type Step = CapsuleMessage['step'];
type Cause = Exclude<Why['cause'], 'other' | 'none'>;

export const en = {
  cancel: 'Cancel',
  finish: 'Finish',
  transcribing: 'Transcribing',
  polishing: 'Dictating',
  rewriting: 'Rewriting',
  /** Beside the meter, while what is said is about the selected text. */
  rewrite: 'Rewrite',
  inserting: 'Inserting',
  noSound: 'No sound yet',
  button: { undo: 'Undo', retry: 'Retry' },
  step: {
    recognition: 'Not recognized',
    cleanup: 'Cleanup skipped, typed as spoken',
    noSpeech: 'No speech heard',
    copied: 'No text field, copied',
    maybeTyped: 'No text field? Copied too',
    notTyped: 'Couldn’t type the text',
    cancelled: 'Cancelled',
    microphone: 'Couldn’t start listening',
    silent: 'The microphone gave no sound',
    interrupted: 'The microphone dropped out',
    nothingSelected: 'No text selected',
    selectionTooLong: 'Too much text selected',
    stillTyping: 'Still typing the last one',
    rewrite: 'Not rewritten',
    unchanged: 'Nothing changed',
    notReplaced: 'Couldn’t put the new text in place',
    copiedAgain: 'Copied',
    notCopied: 'Couldn’t copy it',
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
    nothingSelected: 'Select what to change first',
    selectionTooLong: 'Up to 6,000 characters at a time',
    stillTyping: 'Try again in a moment',
    unchanged: 'Try saying it another way',
    notReplaced: 'Copied instead',
  } as Partial<Record<Step, string>>,
  /** The tabs of Settings, as they are named there. */
  place: {
    recognition: 'Settings › Recognition',
    cleanup: 'Settings › Dictate',
    microphone: 'Settings › General',
    permission: 'Settings › Permissions',
  },
  /** The tray icon's menu (the menu bar on a Mac). */
  tray: {
    copyLast: 'Copy last dictation',
    recent: 'Recent dictations',
    allHistory: 'All history…',
    start: 'Start dictating',
    finish: 'Stop and write it down',
    after: 'After you speak',
    asSpoken: 'As spoken',
    cleanedUp: 'Dictate',
    language: 'You speak',
    microphone: 'Microphone',
    systemDefault: 'System default',
    notConnected: '{name} (not connected)',
    open: 'Open 道',
    settings: 'Settings…',
    quit: 'Quit 道',
    listening: '道 · Listening',
  } satisfies TrayWords,
};

export type MessageStrings = typeof en;
