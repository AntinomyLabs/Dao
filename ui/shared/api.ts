// The one place the UI talks to the Rust side. Every command and event is typed here and
// matches app/src/commands.rs and app/src/events.rs; JSON fields are camelCase on both sides.

import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

// ---------- settings ----------

export type Language = 'en' | 'zh-CN' | 'zh-TW' | 'ja' | 'ko';
/** Who turns speech into text: a model on this computer, or an online service. */
export type RecognitionProvider = 'local' | 'openai' | 'openrouter';
/** What happens to the recognized text before it is inserted. */
export type AfterRecognition = 'asSpoken' | 'dictate' | 'style';
export type LlmProvider = 'openrouter' | 'openai' | 'deepseek' | 'inferenceNet' | 'custom';
/** A modifier key pressed and released on its own starts and stops dictation. */
export type Hotkey = 'rightAlt' | 'rightCtrl' | 'rightShift';

export interface Settings {
  language: Language;
  hotkey: Hotkey;
  /** Microphone name, or null for the system default. */
  inputDevice: string | null;
  recognition: RecognitionProvider;
  /** Id from listModels(), used when recognition is 'local'. */
  localModel: string;
  /** Any OpenRouter speech-to-text model id. */
  openRouterModel: string;
  /** Read words from the front window to fix their spelling (stays on this computer). */
  useWindowWords: boolean;
  afterRecognition: AfterRecognition;
  /** Style id, used when afterRecognition is 'style'. */
  activeStyle: string;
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
  /** The first-run walkthrough was finished or skipped. */
  onboarded: boolean;
}

export const getSettings = () => invoke<Settings>('get_settings');
/** Saves the fields given and returns the whole result. */
export const updateSettings = (patch: Partial<Settings>) => invoke<Settings>('update_settings', { patch });

// ---------- API keys (kept in the system keychain, never sent to the UI) ----------

export type KeyName = 'openai' | 'openrouter' | 'llm';
export const getKeyStatus = () => invoke<Record<KeyName, boolean>>('get_key_status');
/** An empty value deletes the key. */
export const setKey = (name: KeyName, value: string) => invoke<void>('set_key', { name, value });

export interface CheckResult {
  ok: boolean;
  message: string;
}
/** Sends one short test sentence to the language model in the settings. */
export const checkLanguageModel = () => invoke<CheckResult>('check_language_model');
/** Verifies the key of an online recognition service without uploading audio. */
export const checkRecognitionKey = (provider: Exclude<RecognitionProvider, 'local'>) =>
  invoke<CheckResult>('check_recognition_key', { provider });

// ---------- permissions ----------

export type PermissionKind = 'microphone' | 'accessibility' | 'inputMonitoring';
/** 'notNeeded' on systems that do not ask for it (Windows, most of Linux). */
export type PermissionState = 'granted' | 'denied' | 'notDetermined' | 'notNeeded';
export type Permissions = Record<PermissionKind, PermissionState>;

export const getPermissions = () => invoke<Permissions>('get_permissions');
/** Shows the system prompt where there is one, otherwise opens the system settings page. */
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
  /** The app dictated into. */
  app: string | null;
  /** Length of the recording. */
  seconds: number;
}

/** Newest first. */
export const getHistory = () => invoke<HistoryItem[]>('get_history');
export const deleteHistoryItem = (id: string) => invoke<void>('delete_history_item', { id });
export const clearHistory = () => invoke<void>('clear_history');

// ---------- dictionary ----------

export interface Term {
  id: string;
  /** Spelled the way it should come out, e.g. "PostgreSQL" or "王建国". */
  text: string;
}

export const getDictionary = () => invoke<Term[]>('get_dictionary');
export const addTerm = (text: string) => invoke<Term>('add_term', { text });
export const removeTerm = (id: string) => invoke<void>('remove_term', { id });

// ---------- styles ----------

export interface Style {
  id: string;
  name: string;
  description: string;
  /** The system prompt sent to the language model. */
  prompt: string;
  /** The prompt differs from the built-in one. */
  edited: boolean;
}

export const getStyles = () => invoke<Style[]>('get_styles');
export const saveStylePrompt = (id: string, prompt: string) => invoke<Style>('save_style_prompt', { id, prompt });
export const resetStyle = (id: string) => invoke<Style>('reset_style', { id });

// ---------- on-device recognition models ----------

export interface LocalModel {
  id: string;
  name: string;
  /** e.g. "中文 · English · 日本語 · 한국어 · 粵語" */
  languages: string;
  sizeMb: number;
  installed: boolean;
  /** One line on when to pick it. */
  note: string;
}

export const listModels = () => invoke<LocalModel[]>('list_models');
/** Starts a download; progress arrives as 'model-download' events. */
export const downloadModel = (id: string) => invoke<void>('download_model', { id });
export const deleteModel = (id: string) => invoke<void>('delete_model', { id });

// ---------- devices and app ----------

export const listInputDevices = () => invoke<string[]>('list_input_devices');

export interface AppInfo {
  version: string;
  platform: 'macos' | 'windows' | 'linux';
}
export const getAppInfo = () => invoke<AppInfo>('get_app_info');

// ---------- dictation (the capsule's buttons and the Home page) ----------

export const toggleDictation = () => invoke<void>('toggle_dictation');
export const finishDictation = () => invoke<void>('finish_dictation');
export const cancelDictation = () => invoke<void>('cancel_dictation');

// ---------- events from the Rust side ----------

export type Phase = 'idle' | 'recording' | 'transcribing' | 'polishing' | 'inserting';

export interface DictationState {
  phase: Phase;
  /** Shown in the capsule after insertion, e.g. why Dictate did not run. */
  message: string | null;
}

export interface Notice {
  kind: 'error' | 'info';
  text: string;
}

export interface ModelDownload {
  id: string;
  received: number;
  total: number;
  done: boolean;
  error: string | null;
}

interface EventMap {
  'dictation-state': DictationState;
  /** Microphone level 0..1, about 30 times a second while recording. */
  'dictation-level': number;
  /** A finished dictation, whether or not history is saved. */
  'dictation-done': HistoryItem;
  notice: Notice;
  'model-download': ModelDownload;
  /** Settings changed elsewhere, e.g. from the tray menu. */
  'settings-changed': Settings;
}

export function on<K extends keyof EventMap>(event: K, handler: (payload: EventMap[K]) => void): Promise<UnlistenFn> {
  return listen<EventMap[K]>(event, (e) => handler(e.payload));
}
