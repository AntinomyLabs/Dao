// The one place the UI talks to the Rust side. Every command and event is typed here and
// matches app/src/commands.rs and app/src/events.rs; JSON fields are camelCase on both sides.

import { invoke as tauriInvoke } from '@tauri-apps/api/core';
import { listen as tauriListen, type UnlistenFn } from '@tauri-apps/api/event';
import type { UiLang } from './lang';

// In a plain browser (`npx vite`) there is no Rust side: calls go to an in-memory mock so the UI
// can be previewed. Only the dev server has it: a build leaves it out.
export const inBrowserPreview = import.meta.env.DEV && !('__TAURI_INTERNALS__' in window);
const mock = inBrowserPreview ? import('./mock') : null;

function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  return mock ? mock.then((m) => m.invoke<T>(command, args ?? {})) : tauriInvoke<T>(command, args);
}

function listen<T>(event: string, handler: (e: { payload: T }) => void): Promise<UnlistenFn> {
  return mock ? mock.then((m) => m.listen<T>(event, handler)) : tauriListen<T>(event, handler);
}

// ---------- settings ----------

export type Language = 'en' | 'zh-CN' | 'zh-TW' | 'ja' | 'ko';
/**
 * Who turns speech into text: a model downloaded to this computer, the system's own recognizer
 * (macOS 26 and later, see AppInfo.appleSpeech), or an online service.
 */
export type RecognitionProvider = 'local' | 'apple' | 'openai' | 'openrouter';
/** What happens to the recognized text before it is inserted. */
export type AfterRecognition = 'asSpoken' | 'dictate';
/** Ids from listLlmProviders(). 'local' is a model on this computer (Ollama, LM Studio). */
export type LlmProvider = 'openrouter' | 'vercel' | 'openai' | 'deepseek' | 'inferenceNet' | 'local' | 'custom';
/**
 * A key that starts and stops a recording, as the Rust side writes it:
 * - a modifier tapped on its own: 'rightAlt' | 'leftAlt' | 'rightCmd' | 'leftCmd' | 'rightCtrl'
 *   | 'leftCtrl' | 'rightShift' | 'leftShift' | 'fn' (Alt is Option on a Mac, Cmd is the
 *   Windows key on Windows and Super on Linux);
 * - or a key combination, modifiers first in the order Ctrl, Opt, Shift, Cmd, Fn, then the key:
 *   'Shift+Cmd+Space', 'Ctrl+Opt+D', 'F5'. Either side of a modifier counts.
 * Get a new one from recordHotkey(), then save it like any setting.
 */
export type Hotkey = string;

export interface Settings {
  language: Language;
  /** Starts and stops dictation. */
  hotkey: Hotkey;
  /** Starts a rewrite of the selected text; null when that is off. Never the same as `hotkey`. */
  rewriteHotkey: Hotkey | null;
  /** Microphone name, or null for the system default. */
  inputDevice: string | null;
  /** Music and videos go quiet during a recording. */
  muteWhileSpeaking: boolean;
  recognition: RecognitionProvider;
  /** Id from listModels(), used when recognition is 'local'. */
  localModel: string;
  /** Any OpenRouter speech-to-text model id. */
  openRouterModel: string;
  /** Any OpenAI speech-to-text model id. */
  openAiModel: string;
  /** Read words from the front window to fix their spelling; with online recognition some go along as hints. */
  useWindowWords: boolean;
  afterRecognition: AfterRecognition;
  /** Dictate: casual in chat, full sentences in email, minimal changes in code. */
  matchAppTone: boolean;
  /** Send up to 400 characters before and 120 after the cursor to the language model. */
  shareCursorText: boolean;
  /** Send up to 4,000 characters of the front window to the language model. */
  shareWindowText: boolean;
  llmProvider: LlmProvider;
  llmBaseUrl: string;
  llmModel: string;
  llmTimeoutSeconds: number;
  /** With no text field to insert into, leave the text on the clipboard. */
  keepClipboardWithoutTarget: boolean;
  saveHistory: boolean;
  launchAtLogin: boolean;
  /** The user's own cleanup prompt for Dictate; empty for the built-in one (getDefaultPrompt()). */
  dictatePrompt: string;
  /** The first-run walkthrough was finished or skipped. */
  onboarded: boolean;
  /**
   * The user read and accepted, once, the note on online services. Until then the Rust side
   * sends nothing online, so the UI shows the note before anything online is chosen.
   */
  cloudNoticeAccepted: boolean;
}

export const getSettings = () => invoke<Settings>('get_settings');
/** Saves the fields given and returns the whole result. Rejects with 'taken' for one key given two uses. */
export const updateSettings = (patch: Partial<Settings>) => invoke<Settings>('update_settings', { patch });

// ---------- API keys (kept in the system keychain, never sent to the UI) ----------

export type KeyName = 'openai' | 'openrouter' | 'llm';
/** 'own': saved here. 'shared': none here, but the other OpenRouter key is used. */
export type KeyStatus = 'own' | 'shared' | 'none';
export const getKeyStatus = () => invoke<Record<KeyName, KeyStatus>>('get_key_status');
/** An empty value deletes the key. */
export const setKey = (name: KeyName, value: string) => invoke<void>('set_key', { name, value });

export interface CheckResult {
  ok: boolean;
  /** What came back, e.g. a cleaned-up sentence; '' when there is only "it works" to say. */
  message: string;
  /** Why it does not work. */
  why: Why | null;
}
/** Sends one short test sentence to the language model in the settings. */
export const checkLanguageModel = () => invoke<CheckResult>('check_language_model');
/** Verifies the key of an online recognition service without uploading audio. */
export const checkRecognitionKey = (provider: Exclude<RecognitionProvider, 'local'>) =>
  invoke<CheckResult>('check_recognition_key', { provider });

// ---------- permissions ----------

export type PermissionKind = 'microphone' | 'accessibility' | 'inputMonitoring';
/** 'notNeeded' on systems that do not ask for it. */
export type PermissionState = 'granted' | 'denied' | 'notDetermined' | 'notNeeded';
export type Permissions = Record<PermissionKind, PermissionState>;

export const getPermissions = () => invoke<Permissions>('get_permissions');
/** Shows the system prompt where there is one, otherwise opens the system settings page. Linux has neither: see AppInfo.permissionCommand. */
export const requestPermission = (kind: PermissionKind) => invoke<void>('request_permission', { kind });

// ---------- history ----------

export interface HistoryItem {
  id: string;
  /** Unix time in milliseconds. */
  at: number;
  /** The text that was inserted. */
  text: string;
  /** What recognition produced, when the language model changed it; otherwise null. */
  recognized: string | null;
  /** The selected text that `text` replaced; `recognized` is then what the user said to do. Else null. */
  original: string | null;
  /** The app dictated into. */
  app: string | null;
  /** Length of the recording. */
  seconds: number;
  /** Why recognition failed; `text` is then empty, and retryDictation tries again. */
  failed: Why | null;
}

/** Newest first. */
export const getHistory = () => invoke<HistoryItem[]>('get_history');
export const deleteHistoryItem = (id: string) => invoke<void>('delete_history_item', { id });
export const clearHistory = () => invoke<void>('clear_history');
/**
 * Recognizes a failed dictation again with the settings of now. Answers when it is done,
 * however it went; the item itself arrives as a 'dictation-done' event. Nothing is typed.
 */
export const retryDictation = (id: string) => invoke<void>('retry_dictation', { id });

// ---------- dictionary ----------

export interface Term {
  id: string;
  /** Spelled the way it should come out, e.g. "PostgreSQL" or "王建国". */
  text: string;
  /** How recognition got it wrong before ("polerceco"); written as `text` whenever heard again. */
  heard: string[];
}

export const getDictionary = () => invoke<Term[]>('get_dictionary');
export const addTerm = (text: string) => invoke<Term>('add_term', { text });
export const removeTerm = (id: string) => invoke<void>('remove_term', { id });

/** A word the user corrected by hand after a dictation, offered for the dictionary. */
export interface Suggestion {
  id: string;
  heard: string;
  written: string;
  /** How many times the user made this correction. */
  times: number;
}

/** Waiting suggestions, newest first. */
export const getSuggestions = () => invoke<Suggestion[]>('get_suggestions');
/** Takes a suggestion into the dictionary; answers with the whole dictionary. */
export const acceptSuggestion = (id: string) => invoke<Term[]>('accept_suggestion', { id });
export const dismissSuggestion = (id: string) => invoke<void>('dismiss_suggestion', { id });

// ---------- on-device recognition models ----------

export interface LocalModel {
  id: string;
  name: string;
  /** e.g. "中文 · English · 日本語 · 한국어 · 粵語" */
  languages: string;
  sizeMb: number;
  installed: boolean;
  /** On its way: how far it is comes with the next 'model-download' event. */
  downloading: boolean;
  /** One line on when to pick it. */
  note: string;
}

export const listModels = () => invoke<LocalModel[]>('list_models');
/** Starts a download; progress arrives as 'model-download' events. */
export const downloadModel = (id: string) => invoke<void>('download_model', { id });
export const deleteModel = (id: string) => invoke<void>('delete_model', { id });
export const cancelDownload = (id: string) => invoke<void>('cancel_download', { id });

// ---------- devices and app ----------

export const listInputDevices = () => invoke<string[]>('list_input_devices');

export interface AppInfo {
  version: string;
  platform: 'macos' | 'windows' | 'linux';
  /** The system's own recognizer is there (macOS 26 and later): offer 'apple'. */
  appleSpeech: boolean;
  /** What to run in a terminal where the system has nothing to ask for permissions with (Linux). */
  permissionCommand: string | null;
  /** Files that could not be read at launch and were set aside, e.g. "history.json.damaged". */
  damaged: string[];
}
export const getAppInfo = () => invoke<AppInfo>('get_app_info');

/**
 * Listens for the next key or keys the user presses, for up to 10 seconds, and returns the
 * hotkey without saving it; null when they pressed Escape or nothing. The current hotkey is off
 * meanwhile. Rejects with the reason a combination cannot be used: 'needsModifier' (a plain key
 * would take over typing; F-keys are fine), 'escape', 'mouseButton', 'modifiersOnly',
 * 'everyday' (copy, paste, switching apps), or 'permission' when keys cannot be heard yet.
 */
export const recordHotkey = () => invoke<Hotkey | null>('record_hotkey');
/** The user went elsewhere: recordHotkey() then answers null. */
export const stopRecordingHotkey = () => invoke<void>('stop_recording_hotkey');

/** The built-in cleanup prompt, to show and to go back to. */
export const getDefaultPrompt = () => invoke<string>('get_default_prompt');

/** A language model service, as cloud::llm::PROVIDERS describes it. */
export interface LlmService {
  id: LlmProvider;
  name: string;
  /** Empty for Custom, where the user enters one. */
  baseUrl: string;
  /**
   * The model set when this service is chosen, before its list was read. Empty for Local and
   * Custom. It may be retired since: the list's `suggested[0]` is the current default.
   */
  fallbackModel: string;
  note: string;
  /** False for Local and Custom: the key may stay empty. */
  needsKey: boolean;
  /** Its model list is public and read without the key (OpenRouter, Vercel). */
  publicList: boolean;
}
export const listLlmProviders = () => invoke<LlmService[]>('list_llm_providers');

// ---------- the services' own model lists ----------

/** One model in a service's list, as cloud::catalog::CatalogModel describes it. */
export interface CatalogModel {
  id: string;
  /** The service's name for it, e.g. "Qwen: Qwen3.8 Flash"; the id when it gives none. */
  name: string;
  /** US dollars per million tokens sent / received (language models); null when not listed. */
  priceIn: number | null;
  priceOut: number | null;
  /** US dollars per minute of audio (speech models); null when not listed or unclear. */
  pricePerMinute: number | null;
  /** The service says no provider of this model trains on what it is sent (only Vercel says). */
  noTraining: boolean;
  /**
   * Set on suggested models: the family pattern it is the newest of, e.g. 'qwen/qwen*-asr-1.7b'
   * (see OPENROUTER_FAMILIES in crates/cloud/src/transcription/presets.rs), and an English note
   * that holds for the family ('' for language model families). The window may word the note
   * itself, keyed by the pattern.
   */
  family: string | null;
  note: string;
  /** Seconds since 1970 when the service added it; 0 when it does not say. */
  created: number;
  /**
   * Speech models: whether it takes words to listen for (OpenRouter's `keyterms`), which is how
   * the names and terms on screen reach recognition. null when the service does not say
   * (language models, OpenAI's own list).
   */
  wordHints: boolean | null;
}

/**
 * A service's model list. Read from the service when the kept copy is over six hours old or
 * `refresh` is asked, kept otherwise. When the service could not be asked, `error` says why
 * and the models are the last list read (or none). Its cause is 'noKey' when the service shows its
 * list only with a key and none is saved.
 */
export interface ModelList {
  /** Ids to suggest, best first: the newest model of each family Dao suggests. */
  suggested: string[];
  /** Every usable model, newest first. Hundreds for OpenRouter and Vercel. */
  models: CatalogModel[];
  /** When it was read, seconds since 1970; null when there is no list. */
  fetchedAt: number | null;
  error: Why | null;
}

/**
 * The models of the service chosen in the settings: 'languageModel' for Dictate's language
 * model service (installed models for Local; Custom when its address offers a list),
 * 'recognition' for online recognition (OpenRouter or OpenAI; an empty list for on-device).
 * Only asks a service while Settings shows its list.
 */
export const listOnlineModels = (listFor: 'languageModel' | 'recognition', refresh = false) =>
  invoke<ModelList>('list_online_models', { listFor, refresh });

// ---------- dictation (the capsule's buttons and the Home page) ----------

/** What a page that has just started to listen for 'dictation-state' may have missed. */
export const getDictationState = () => invoke<DictationState>('get_dictation_state');
export const toggleDictation = () => invoke<void>('toggle_dictation');
export const finishDictation = () => invoke<void>('finish_dictation');
export const cancelDictation = () => invoke<void>('cancel_dictation');
/** The button of the capsule's message: Undo after a cancel, Retry after a failure. */
export const takeBackDictation = () => invoke<void>('take_back_dictation');
/**
 * While `sample` is shown as if selected, the rewrite key works on it with this window in front;
 * what becomes of it arrives as 'dictation-done' and is not kept in History. null when it is over.
 */
export const practiseRewrite = (sample: string | null) => invoke<void>('practise_rewrite', { sample });
/** The tray's menu, in the interface language. */
export interface TrayWords {
  copyLast: string;
  recent: string;
  allHistory: string;
  start: string;
  finish: string;
  /** The title of the choice between the next two. */
  after: string;
  asSpoken: string;
  cleanedUp: string;
  language: string;
  microphone: string;
  systemDefault: string;
  /** With `{name}` where the microphone's name goes. */
  notConnected: string;
  open: string;
  settings: string;
  quit: string;
  /** When the pointer rests on the icon during a recording. */
  listening: string;
}
export const setTrayWords = (words: TrayWords) => invoke<void>('set_tray_words', { words });
/** How large the capsule's pill is now: only the pill takes clicks, not the see-through rest of its window. */
export const setPillSize = (width: number, height: number) => invoke<void>('set_pill_size', { width, height });
/** The user chose another interface language: the tray's menu and the capsule change with the window. */
export const changeLanguage = (language: UiLang, words: TrayWords) => invoke<void>('change_language', { language, words });

// ---------- events from the Rust side ----------

/** 'polishing' cleans up what was said; 'rewriting' changes the selected text as told. */
export type Phase = 'idle' | 'recording' | 'transcribing' | 'polishing' | 'rewriting' | 'inserting';

/**
 * What the user is doing comes first: 'recording' also while earlier dictations are still being
 * turned into text; otherwise the step of the oldest of those.
 */
export interface DictationState {
  phase: Phase;
  /** While recording: what is said tells how to change the selected text, and is not typed. */
  rewrites: boolean;
  /** Shown in the capsule, over any phase, until an event comes without it; never while recording. */
  message: CapsuleMessage | null;
}

/**
 * Why a step failed, as app/src/session/message.rs sends it.
 * - 'openrouterKey': an OpenRouter key saved for another service.
 * - 'mayTrain': only providers that may train on it serve the model.
 * - 'notice': the note on online services was not read.
 * - 'address': nothing the app can talk to at the address typed in Settings.
 * - 'badAnswer': something answered, but not the service (a Wi-Fi sign-in page).
 * - 'notUsed': the language model's answer was not a cleaned-up version of what was said.
 * - 'tooLong': the recording is larger than the service takes.
 * - 'other': see detail, the service's or the app's own words, in English.
 * - 'none': the step says it all.
 */
export interface Why {
  cause:
    | 'noKey'
    | 'keyRejected'
    | 'openrouterKey'
    | 'noCredits'
    | 'spendingLimit'
    | 'modelNotAllowed'
    | 'mayTrain'
    | 'noModel'
    | 'notice'
    | 'address'
    | 'timeout'
    | 'network'
    | 'badAnswer'
    | 'notUsed'
    | 'tooLong'
    | 'keychain'
    | 'noMicrophone'
    | 'notDownloaded'
    | 'microphoneNotAllowed'
    | 'quit'
    | 'other'
    | 'none';
  detail: string;
}

/**
 * Which step of a dictation did not go as planned, and why. The capsule words it in the
 * interface language and says where to fix it (messages/).
 * - 'recognition': nothing was typed. 'cleanup': typed as recognized. 'noSpeech': no words heard.
 * - 'copied': no field to type into, so the text is on the clipboard. 'maybeTyped': sent to
 *   something that does not look like a field, and copied as well. 'notTyped': neither.
 * - 'cancelled': by the user. 'microphone': it could not be opened. 'silent': it gave no sound.
 * - 'interrupted': it went away in the middle, so words may be missing.
 * Of a rewrite:
 * - 'nothingSelected', 'selectionTooLong': it did not start. 'stillTyping': nor did this one, since
 *   a dictation is still to be typed, which could go over the selection.
 * - 'rewrite': the language model failed, and the text is as it was. 'unchanged': it gave the same
 *   text back.
 * - 'notReplaced': the selection was gone or cannot be edited, so the new text is on the clipboard.
 */
export interface CapsuleMessage extends Why {
  step:
    | 'recognition'
    | 'cleanup'
    | 'noSpeech'
    | 'copied'
    | 'maybeTyped'
    | 'notTyped'
    | 'cancelled'
    | 'microphone'
    | 'silent'
    | 'interrupted'
    | 'nothingSelected'
    | 'selectionTooLong'
    | 'stillTyping'
    | 'rewrite'
    | 'unchanged'
    | 'notReplaced'
    | 'copiedAgain'
    | 'notCopied';
  button: 'undo' | 'retry' | null;
  /** The recording (or the text, for 'notTyped') is in History. */
  saved: boolean;
}

export interface Notice {
  kind: 'error' | 'info';
  /** What it is about, when the window has its own words for it ('hotkey'). */
  about?: 'hotkey' | null;
  text: string;
}

export interface ModelDownload {
  id: string;
  received: number;
  total: number;
  /** Over, one way or the other: `error` says which. */
  done: boolean;
  error: Why | null;
}

interface EventMap {
  'dictation-state': DictationState;
  /** Microphone level 0..1, about 30 times a second while recording. */
  'dictation-level': number;
  /** A finished dictation, whether or not history is saved; or one that failed and was saved. */
  'dictation-done': HistoryItem;
  notice: Notice;
  'model-download': ModelDownload;
  /** Settings changed elsewhere, e.g. from the tray menu. */
  'settings-changed': Settings;
  /** A permission changed, usually granted in the system settings. */
  'permissions-changed': Permissions;
  /** The waiting suggestions, after one was added, taken or dismissed. */
  'suggestions-changed': Suggestion[];
  /** Another interface language was chosen in the main window. */
  'language-changed': UiLang;
  /** The tray's menu wants a page shown: "history", or with a tab "settings/dictate". */
  'open-page': string;
}

export function on<K extends keyof EventMap>(event: K, handler: (payload: EventMap[K]) => void): Promise<UnlistenFn> {
  return listen<EventMap[K]>(event, (e) => handler(e.payload));
}
