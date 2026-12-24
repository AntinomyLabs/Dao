// An in-memory stand-in for the Rust side, used only when the UI runs in a plain browser
// (`npx vite`). It answers every command in api.ts and plays a whole dictation, so each page
// and the capsule can be looked at without building the app.

import type { CapsuleMessage, DictationState, HistoryItem, KeyName, ModelList, Phase, PermissionKind, Settings, Why } from './api';
import * as data from './mock-data';
import * as lists from './mock-models';

type Handler = (e: { payload: never }) => void;
type Args = Record<string, unknown>;

const listeners = new Map<string, Set<Handler>>();

function emit(event: string, payload: unknown) {
  listeners.get(event)?.forEach((h) => h({ payload: payload as never }));
}

export function listen<T>(event: string, handler: (e: { payload: T }) => void) {
  const set = listeners.get(event) ?? new Set();
  listeners.set(event, set);
  set.add(handler as Handler);
  return Promise.resolve(() => void set.delete(handler as Handler));
}

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

// ---------- state ----------

let settings: Settings = { ...data.settings };
let history: HistoryItem[] = [...data.history];
let terms = data.terms.map((term) => ({ ...term, heard: [...term.heard] }));
let suggestions = [...data.suggestions];
const keys = { openai: false, openrouter: true };
// as the Rust side does: each language model service has a key of its own, and so has each address
// of Local and Custom; OpenRouter falls back to the key saved for recognition
const llmKeys = new Set<string>();
const llmServer = () => `${settings.llmProvider} ${settings.llmBaseUrl}`;
const llmKey = () => llmKeys.has(llmServer()) || (settings.llmProvider === 'openrouter' && keys.openrouter);
const permissions = { ...data.permissions };
const models = data.models.map((m) => ({ ...m }));
let recorded = 0;
let stopKeys = () => {};

// ---------- a dictation, start to finish ----------

let phase: Phase = 'idle';
let levelTimer = 0;
let finished = 0;
let messageTimer = 0;
// `?fail`: recognition fails until Retry; `?mute`: the microphone gives no sound
const fails = location.search.includes('fail');
const mute = location.search.includes('mute');
// `?rewrite`, or Right Command (Right Control): what is said is about the selected text
let rewrites = location.search.includes('rewrite');
let practice: string | null = null;
/** The walkthrough's sample when this recording began: closing the walkthrough does not change that. */
let sampled: string | null = null;
let atHand: HistoryItem | null = null;

const state = (message: CapsuleMessage | null = null): DictationState => ({ phase, rewrites: rewrites && phase === 'recording', message });

function setPhase(next: Phase, message: CapsuleMessage | null = null) {
  phase = next;
  clearTimeout(messageTimer);
  if (message) messageTimer = window.setTimeout(() => setPhase('idle'), message.button ? 3000 : 1600);
  emit('dictation-state', state(message));
}

const say = (message: Partial<CapsuleMessage> & Pick<CapsuleMessage, 'step'>) =>
  setPhase('idle', { cause: 'none', detail: '', button: null, saved: false, ...message });

function startRecording() {
  setPhase('recording');
  sampled = practice;
  let t = 0;
  levelTimer = window.setInterval(() => {
    t += 1;
    if (mute) return emit('dictation-level', 0);
    // speech-like, as the real meter reads a voice: room noise around 0.2, syllables riding on
    // slower phrases above it, and pauses between phrases
    const phrase = Math.max(0, Math.sin(t / 9));
    const syllable = 0.5 + 0.5 * Math.sin(t / 1.7) * Math.sin(t / 2.9);
    const noise = 0.18 + Math.random() * 0.05;
    emit('dictation-level', Math.min(1, noise + phrase * syllable * (0.25 + Math.random() * 0.3)));
  }, 33);
}

function stopRecording() {
  clearInterval(levelTimer);
}

async function finish() {
  if (phase !== 'recording') return;
  stopRecording();
  if (mute) return say({ step: 'silent' });
  const item: HistoryItem = {
    id: `h${Date.now()}`,
    at: Date.now(),
    text: '',
    recognized: null,
    original: null,
    app: 'Notes',
    seconds: 3.4,
    failed: { cause: 'network', detail: 'network error' },
  };
  if (!fails) return recognize(item);
  setPhase('transcribing');
  await wait(700);
  atHand = item;
  if (settings.saveHistory) put(item);
  say({ step: 'recognition', ...item.failed, button: 'retry', saved: settings.saveHistory });
}

/** Adds a dictation, or replaces the attempt that failed. */
function put(item: HistoryItem) {
  const before = history.some((h) => h.id === item.id);
  history = before ? history.map((h) => (h.id === item.id ? item : h)) : [item, ...history];
  emit('dictation-done', item);
}

async function recognize(item: HistoryItem) {
  setPhase('transcribing');
  await wait(700);
  const polish = !rewrites && settings.afterRecognition !== 'asSpoken';
  if (polish || rewrites) {
    setPhase(rewrites ? 'rewriting' : 'polishing');
    await wait(900);
  }
  setPhase('inserting');
  await wait(150);
  const text = data.samples[history.length % data.samples.length];
  const told = { text: '不好意思，这个需求目前时间不太够，恐怕做不了。', recognized: '客气一点', original: sampled ?? '这个需求做不了，时间不够。', app: sampled ? null : 'Notes' };
  const said = { text, recognized: polish ? text.replace(/[，。,.]/g, ' ').toLowerCase() : null };
  const done = { ...item, ...(rewrites ? told : said), failed: null };
  if (settings.saveHistory && !(rewrites && sampled)) put(done);
  else emit('dictation-done', done);
  // every third one shows how the capsule carries a message
  finished += 1;
  if (polish && finished % 3 === 0) say({ step: 'cleanup', cause: 'openrouterKey' });
  else setPhase('idle');
}

async function download(id: string) {
  const model = models.find((m) => m.id === id);
  if (!model) return;
  const total = model.sizeMb * 1_000_000;
  // `?badnet`: the connection breaks on the way
  const breaks = location.search.includes('badnet');
  model.downloading = true;
  for (let received = 0; received < total; received += total / 40) {
    // one more after a cancel, as may be on its way on the Rust side
    emit('model-download', { id, received, total, done: false, error: null });
    if (!model.downloading) return;
    await wait(80);
    if (breaks && received > total / 4) {
      model.downloading = false;
      return emit('model-download', { id, received: 0, total, done: true, error: offline });
    }
  }
  model.downloading = false;
  model.installed = true;
  emit('model-download', { id, received: total, total, done: true, error: null });
}

// ---------- the services' model lists ----------

// each list was read three hours ago, until Refresh reads it again
const readAt = new Map<string, number>();
const noList = (error: Why | null): ModelList => ({ suggested: [], models: [], fetchedAt: null, error });
const noKey: Why = { cause: 'noKey', detail: 'noKey' };
const offline: Why = { cause: 'network', detail: 'network error' };

function kept(name: string, list: ModelList, refresh: boolean): ModelList {
  if (refresh || !readAt.has(name)) readAt.set(name, Math.floor(Date.now() / 1000) - (refresh ? 0 : 3 * 3600));
  // `?listfail`: the service cannot be reached, so the last list read is shown
  const error = location.search.includes('listfail') ? offline : null;
  return { ...list, fetchedAt: readAt.get(name)!, error };
}

function modelList(listFor: string, refresh: boolean): ModelList {
  if (listFor === 'recognition') {
    if (settings.recognition === 'openrouter') return kept('speech openrouter', lists.openRouterSpeech, refresh);
    if (settings.recognition === 'openai') return keys.openai ? kept('speech openai', lists.openAiSpeech, refresh) : noList(noKey);
    return noList(null);
  }
  const provider = settings.llmProvider;
  switch (provider) {
    case 'openrouter':
      return kept('llm openrouter', lists.openRouterLanguage, refresh);
    case 'vercel':
      return kept('llm vercel', lists.vercelLanguage, refresh);
    // `?ollamaoff`: Ollama is not running
    case 'local':
      return location.search.includes('ollamaoff') ? noList(offline) : kept('llm local', lists.ollama, refresh);
    case 'custom':
      return noList({ cause: 'other', detail: settings.llmBaseUrl ? 'HTTP 404' : 'the address must start with https:// (http:// only on this network)' });
    default:
      return llmKey() ? kept(`llm ${provider}`, lists.keyedLanguage[provider], refresh) : noList(noKey);
  }
}

// ---------- commands ----------

const commands: Record<string, (args: Args) => unknown> = {
  get_settings: () => settings,
  update_settings: ({ patch }) => updateSettings(patch as Partial<Settings>),

  get_key_status: () => ({
    openai: keys.openai ? 'own' : 'none',
    openrouter: keys.openrouter ? 'own' : 'none',
    llm: llmKeys.has(llmServer()) ? 'own' : llmKey() ? 'shared' : 'none',
  }),
  set_key: ({ name, value }) => {
    if (name !== 'llm') keys[name as Exclude<KeyName, 'llm'>] = value !== '';
    else if (value) llmKeys.add(llmServer());
    else llmKeys.delete(llmServer());
  },
  check_language_model: async () => {
    await wait(700);
    return llmKey() ? { ok: true, message: '我想用配森解析杰森文件 → 我想用 Python 解析 JSON 文件。', why: null } : { ok: false, message: '', why: noKey };
  },
  check_recognition_key: async ({ provider }) => {
    if (provider === 'apple') {
      await wait(1200);
      return { ok: true, message: '', why: null };
    }
    await wait(600);
    return keys[provider as keyof typeof keys] ? { ok: true, message: '', why: null } : { ok: false, message: '', why: noKey };
  },

  get_permissions: () => ({ ...permissions }),
  // As on a real system: the request returns at once, and the grant arrives later as an event,
  // as if the user allowed it in the system settings.
  request_permission: ({ kind }) => {
    setTimeout(() => {
      permissions[kind as PermissionKind] = 'granted';
      emit('permissions-changed', { ...permissions });
    }, 1500);
  },

  get_history: () => history,
  delete_history_item: ({ id }) => {
    history = history.filter((h) => h.id !== id);
  },
  clear_history: () => {
    history = [];
  },
  retry_dictation: async ({ id }) => {
    const item = history.find((h) => h.id === id);
    if (item) await recognize(item);
  },

  get_dictionary: () => terms,
  add_term: ({ text }) => {
    const term = { id: `t${Date.now()}`, text: String(text), heard: [] };
    terms = [...terms, term];
    return term;
  },
  remove_term: ({ id }) => {
    terms = terms.filter((t) => t.id !== id);
  },
  get_suggestions: () => suggestions,
  accept_suggestion: ({ id }) => {
    const taken = suggestions.find((s) => s.id === id);
    suggestions = suggestions.filter((s) => s.id !== id);
    if (taken) {
      const term = terms.find((t) => t.text === taken.written);
      if (term) term.heard = [...term.heard, taken.heard];
      else terms = [...terms, { id: `t${Date.now()}`, text: taken.written, heard: [taken.heard] }];
    }
    emit('suggestions-changed', suggestions);
    return terms.map((t) => ({ ...t }));
  },
  dismiss_suggestion: ({ id }) => {
    suggestions = suggestions.filter((s) => s.id !== id);
    emit('suggestions-changed', suggestions);
  },


  list_models: () => models.map((m) => ({ ...m })),
  download_model: ({ id }) => {
    void download(String(id));
  },
  delete_model: ({ id }) => {
    const model = models.find((m) => m.id === id);
    if (model) model.installed = false;
  },

  list_input_devices: () => data.devices,
  get_app_info: () => data.appInfo,
  // a tap the first time, a combination after that; `?badkey` gives keys that can't be used. A new
  // recording ends the one before.
  record_hotkey: async () => {
    stopKeys();
    const stopped = new Promise((stop) => (stopKeys = () => stop(true)));
    if (await Promise.race([stopped, wait(1500)])) return null;
    if (location.search.includes('badkey')) throw 'needsModifier';
    return recorded++ === 0 ? 'rightCmd' : 'Shift+Cmd+Space';
  },
  stop_recording_hotkey: () => stopKeys(),
  get_default_prompt: () => data.defaultPrompt,
  list_llm_providers: () => data.llmServices,
  list_online_models: async ({ listFor, refresh }) => {
    await wait(600);
    return modelList(String(listFor), refresh === true);
  },

  get_dictation_state: () => state(),
  practise_rewrite: ({ sample }) => {
    practice = sample as string | null;
  },
  cancel_download: ({ id }) => {
    const model = models.find((m) => m.id === id);
    if (model) model.downloading = false;
    emit('model-download', { id, received: 0, total: 0, done: true, error: { cause: 'none', detail: '' } });
  },
  toggle_dictation: () => (phase === 'idle' ? startRecording() : finish()),
  finish_dictation: () => finish(),
  cancel_dictation: () => {
    stopRecording();
    atHand = { id: `h${Date.now()}`, at: Date.now(), text: '', recognized: null, original: null, app: 'Notes', seconds: 3.4, failed: null };
    say({ step: 'cancelled', button: 'undo' });
  },
  take_back_dictation: () => {
    if (atHand) void recognize(atHand);
    atHand = null;
  },
  set_tray_words: () => {},
  set_pill_size: () => {},
  change_language: ({ language }) => emit('language-changed', language),
};

// `?downloading`: begun before this window was opened
if (location.search.includes('downloading')) void download('qwen3-asr-0.6b');

// the keys a set-up app hears everywhere, here in this window alone
addEventListener('keyup', ({ code }) => {
  const isRewrite = code === 'MetaRight' || code === 'ControlRight';
  if (!isRewrite && code !== 'AltRight') return;
  if (phase === 'idle') rewrites = isRewrite;
  void commands.toggle_dictation({});
});

/** As the Rust side does: another language model service brings its own address and model, and every change is told as an event. */
function updateSettings(patch: Partial<Settings>): Settings {
  // `?nosave`: the settings file cannot be written
  if (location.search.includes('nosave')) throw 'The settings could not be saved.';
  const next = { ...settings, ...patch };
  const service = data.llmServices.find((s) => s.id === next.llmProvider);
  if (next.llmProvider !== settings.llmProvider && service) {
    next.llmBaseUrl = patch.llmBaseUrl ?? service.baseUrl;
    next.llmModel = patch.llmModel ?? service.fallbackModel;
  }
  settings = next;
  emit('settings-changed', structuredClone(settings));
  return settings;
}


export async function invoke<T>(command: string, args: Args): Promise<T> {
  const run = commands[command];
  if (!run) throw new Error(`mock: no command ${command}`);
  await wait(15);
  return structuredClone(await run(args)) as T;
}
