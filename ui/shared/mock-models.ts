// Trimmed copies of the services' own model lists (December 2026), for the browser preview: the
// newest models and the suggested ones from each real /models answer, generated once. Suggested
// is what the Rust side picked from the whole answer.

import type { CatalogModel, ModelList } from './api';

/** id, name, $ per million tokens in and out, added (s), family, no training */
type LanguageRow = [string, string, number | null, number | null, number, string | null, true?];
/** id, name, $ per minute, added (s), family */
type SpeechRow = [string, string, number | null, number, string | null];

const model = (id: string, name: string, created: number, family: string | null, more: Partial<CatalogModel> = {}): CatalogModel => ({
  id,
  name,
  priceIn: null,
  priceOut: null,
  pricePerMinute: null,
  noTraining: false,
  family,
  note: '',
  created,
  wordHints: null,
  ...more,
});

const list = (suggested: string[], models: CatalogModel[]): ModelList => ({ suggested, models, fetchedAt: null, error: null });

const language = (rows: LanguageRow[]) =>
  rows.map(([id, name, priceIn, priceOut, created, family, noTraining]) => model(id, name, created, family, { priceIn, priceOut, noTraining: noTraining ?? false }));

/** Lists that give ids only (OpenAI, DeepSeek, Ollama…), newest first. */
const plain = (models: string[], suggested: string[], notes: Record<string, string> = {}) =>
  list(
    suggested,
    models.map((id, i) => model(id, id, 1_797_000_000 - i * 5_000_000, suggested.includes(id) ? id : null, { note: notes[id] ?? '' })),
  );

export const openRouterLanguage = list(["qwen/qwen3.8-flash", "anthropic/claude-haiku-5.5", "z-ai/glm-5.3-flash", "deepseek/deepseek-v4.1-flash", "google/gemini-3.5-flash-lite", "xiaomi/mimo-v2.6-flash", "openai/gpt-5.4-nano"], language([
  ["prime-intellect/intellect-4", "Prime Intellect: INTELLECT-4", 0.1, 0.4, 1797646072, null],
  ["prime-intellect/intellect-4:free", "Prime Intellect: INTELLECT-4 (free)", 0, 0, 1797646072, null],
  ["meta/muse-glimmer-1.5", "Meta: Muse Glimmer 1.5", 0.3, 1.2, 1797630757, null],
  ["google/gemini-helium", "Google: Gemini Helium", 1.5, 7.5, 1797612338, null],
  ["~google/gemini-helium-latest", "Google: Gemini Helium Latest", 1.5, 7.5, 1797612338, null],
  ["mistralai/mistral-5-flash", "Mistral: Mistral 5 Flash", 0.084, 0.24, 1797522689, null],
  ["mistralai/mistral-5-nano", "Mistral: Mistral 5 Nano", 0.042, 0.12, 1797522689, null],
  ["nex-agi/nex-ic", "Nex AGI: Nex-IC", 0.6, 2.4, 1797504610, null],
  ["juice/juice-1", "MagicPath: Juice 1", 3.2, 17.6, 1797368414, null],
  ["scaledown/toolcall-fast:free", "ScaleDown: Toolcall Fast (free)", 0, 0, 1797356898, null],
  ["deepseek/deepseek-v4.1-flash-1214", "DeepSeek: DeepSeek V4.1 Flash 1214", 0.034, 0.6, 1797250980, null],
  ["deepseek/deepseek-v4.1-flash-1214:tee", "DeepSeek: DeepSeek V4.1 Flash 1214 (TEE)", 0.55, 1.4, 1797250980, null],
  ["openai/gpt-6.3-astra", "OpenAI: GPT-6.3 Astra", 8, 40, 1796996550, null],
  ["meta/muse-ember-1.1", "Meta: Muse Ember 1.1", 0.07, 0.35, 1796741635, null],
  ["qwen/qwen4-35b-a3b", "Qwen: Qwen4 35B A3B", 0.02, 0.15, 1796350868, null],
  ["qwen/qwen4-35b-a3b:tee", "Qwen: Qwen4 35B A3B (TEE)", 0.029, 0.175, 1796350868, null],
  ["minimax/minimax-m4", "MiniMax: MiniMax M4", 0.8, 3.1, 1796311489, null],
  ["~recursive/flint-latest:free", "Recursive: Flint Latest (free)", 0, 0, 1796252847, null],
  ["recursive/flint-v1.1:free", "Recursive: Flint 1.1 (free)", 0, 0, 1796248465, null],
  ["z-ai/glm-5.4", "Z.ai: GLM 5.4", 1.4, 4.4, 1796186836, null],
  ["amazon/ergo-1.0", "Amazon Ergo", 1, 3, 1796147413, null],
  ["amazon/ergo-1.0:tee", "Amazon Ergo (TEE)", 0.85, 2.65, 1796147413, null],
  ["scaledown/toolcall:free", "ScaleDown: Toolcall (free)", 0, 0, 1796133865, null],
  ["~google/gemini-carbon-latest", "Google: Gemini Carbon Latest", 4, 20, 1796076156, null],
  ["anthropic/claude-haiku-5.5", "Anthropic: Claude Haiku 5.5", 0.1, 0.5, 1791397883, "anthropic/claude-haiku-*"],
  ["xiaomi/mimo-v2.6-flash", "Xiaomi: MiMo-V2.6-Flash", 0.14, 0.28, 1790021264, "xiaomi/mimo-v*-flash"],
  ["deepseek/deepseek-v4.1-flash", "DeepSeek: DeepSeek V4.1 Flash", 0.13, 0.59, 1789021285, "deepseek/deepseek-v*-flash"],
  ["qwen/qwen3.8-flash", "Qwen: Qwen3.8 Flash", 0.15, 0.47, 1787773060, "qwen/qwen*-flash"],
  ["z-ai/glm-5.3-flash", "Z.ai: GLM 5.3 Flash", 0.042, 0.184, 1787752741, "z-ai/glm-*-flash"],
  ["qwen/qwen3.7-flash", "Qwen: Qwen3.7 Flash", 0.03, 0.13, 1785190561, null],
  ["google/gemini-3.5-flash-lite", "Google: Gemini 3.5 Flash Lite", 0.3, 2.5, 1784646726, "google/gemini-*-flash-lite"],
  ["google/gemini-3.1-flash-lite", "Google: Gemini 3.1 Flash Lite", 0.25, 1.5, 1778168828, null],
  ["qwen/qwen3.6-flash", "Qwen: Qwen3.6 Flash", 0.1875, 1.125, 1777261362, null],
  ["deepseek/deepseek-v4-flash", "DeepSeek: DeepSeek V4 Flash 0423", 0.09, 0.18, 1777000666, null],
  ["openai/gpt-5.4-nano", "OpenAI: GPT-5.4 Nano", 0.2, 1.25, 1773748187, "openai/gpt-*-nano"],
  ["z-ai/glm-4.7-flash", "Z.ai: GLM 4.7 Flash", 0.0605, 0.4, 1768833913, null],
  ["anthropic/claude-haiku-4.5", "Anthropic: Claude Haiku 4.5", 1, 5, 1760547638, null],
  ["openai/gpt-5-nano", "OpenAI: GPT-5 Nano", 0.05, 0.4, 1754587402, null],
  ["google/gemini-2.5-flash-lite", "Google: Gemini 2.5 Flash Lite", 0.1, 0.4, 1753200276, null],
  ["openai/gpt-4.1-nano", "OpenAI: GPT-4.1 Nano", 0.1, 0.4, 1744651369, null],
]));

export const vercelLanguage = list(["deepseek/deepseek-v4.1-flash", "alibaba/qwen3.8-flash", "google/gemini-3.5-flash-lite", "anthropic/claude-haiku-5.5", "zai/glm-5.3-flash", "openai/gpt-5.4-nano"], language([
  ["google/gemini-helium", "Gemini Helium", 1.5, 7.5, 1797552000, null, true],
  ["meta/muse-glimmer-1.5", "Muse Glimmer 1.5", 0.3, 1.2, 1797552000, null, true],
  ["mistral/mistral-5-flash", "Mistral 5 Flash", 0.21, 0.6, 1797465600, null, true],
  ["mistral/mistral-5-nano", "Mistral 5 Nano", 0.105, 0.3, 1797465600, null, true],
  ["juice/juice-1", "Juice 1", 4, 22, 1797379200, null],
  ["quiverai/arrow-2.5", "Arrow 2.5", 4, 20, 1797292800, null],
  ["quiverai/arrow-2.5-telos", "Arrow 2.5 Telos", 6, 30, 1797292800, null],
  ["deepseek/deepseek-v4.1-flash-1214", "DeepSeek V4.1 Flash 1214", 0.25, 1, 1797206400, null],
  ["deepseek/deepseek-v4.1-flash-1214-fast", "DeepSeek V4.1 Flash 1214 Fast", 0.5, 2, 1797206400, null],
  ["openai/gpt-6.3-astra", "GPT-6.3 Astra", 8, 40, 1796947200, null, true],
  ["openai/gpt-6.3-astra-fast", "GPT-6.3 Astra (Fast)", 16, 80, 1796947200, null, true],
  ["google/gemini-nano-banana-3", "Gemini Nano Banana 3", 1.5, 7.5, 1796688000, null, true],
  ["meta/muse-ember-1.1", "Muse Ember 1.1", 0.07, 0.35, 1796688000, null, true],
  ["alibaba/qwen4-35b-a3b", "Qwen 4 35B A3B", 0.06, 0.36, 1796256000, null],
  ["minimax/minimax-m4", "MiniMax M4", 0.8, 3.1, 1796256000, null],
  ["recursive/flint-v1.1", "Flint v1.1", 0, 0, 1796169600, null],
  ["subquadratic/subq-savant-1.4", "SubQ Savant 1.4", 0.05, 0.25, 1796169600, null],
  ["amazon/ergo-1.0", "Ergo 1.0", 1, 3, 1796083200, null],
  ["reflection/beam-contributor", "Beam 1.0 Contributor", 0, 0, 1796083200, null],
  ["scaledown/toolcall", "Toolcall", 0, 0, 1796083200, null],
  ["zai/glm-5.4", "GLM 5.4", 1.4, 4.4, 1796083200, null],
  ["stepfun/step-5", "Step 5", 1, 2.7, 1795996800, null],
  ["thinkingmachines/inkling-2-mini", "Inkling 2 Mini", 0.075, 0.3, 1795478400, null],
  ["google/gemini-4-neon", "Gemini 4 Neon", 3, 15, 1794960000, null, true],
  ["anthropic/claude-haiku-5.5", "Claude Haiku 5.5", 0.1, 0.5, 1791331200, "anthropic/claude-haiku-*", true],
  ["deepseek/deepseek-v4.1-flash-fast", "DeepSeek V4.1 Flash Fast", 0.6, 2.4, 1790640000, null],
  ["deepseek/deepseek-v4.1-flash", "DeepSeek V4.1 Flash", 0.3, 1.2, 1788825600, "deepseek/deepseek-v*-flash"],
  ["alibaba/qwen3.8-flash", "Qwen 3.8 Flash", 0.15, 0.47, 1787702400, "alibaba/qwen*-flash", true],
  ["zai/glm-5.3-flash", "GLM 5.3 Flash", 0.15, 0.5, 1787702400, "zai/glm-*-flash"],
  ["alibaba/qwen3.7-flash", "Qwen 3.7 Flash", 0.03, 0.13, 1785196800, null, true],
  ["google/gemini-3.5-flash-lite", "Gemini 3.5 Flash Lite", 0.3, 2.5, 1784592000, "google/gemini-*-flash-lite", true],
  ["google/gemini-3.1-flash-lite", "Gemini 3.1 Flash Lite", 0.25, 1.5, 1778112000, null, true],
  ["deepseek/deepseek-v4-flash", "DeepSeek V4 Flash", 0.13, 0.26, 1776902400, null],
  ["openai/gpt-5.4-nano", "GPT 5.4 Nano", 0.2, 1.25, 1773705600, "openai/gpt-*-nano", true],
  ["alibaba/qwen3.5-flash", "Qwen 3.5 Flash", 0.1, 0.4, 1771891200, null, true],
  ["zai/glm-4.7-flash", "GLM 4.7 Flash", 0.07, 0.4, 1768780800, null],
  ["anthropic/claude-haiku-4.5", "Claude Haiku 4.5", 1, 5, 1760486400, null, true],
  ["openai/gpt-5-nano", "GPT-5 nano", 0.05, 0.4, 1754524800, null, true],
  ["google/gemini-2.5-flash-lite", "Gemini 2.5 Flash Lite", 0.1, 0.4, 1750118400, null, true],
  ["openai/gpt-4.1-nano", "GPT-4.1 nano", 0.1, 0.4, 1744588800, null, true],
]));

// notes as in OPENROUTER_FAMILIES, crates/cloud/src/transcription/presets.rs
const SPEECH_NOTES: Record<string, string> = {
  'openai/gpt-transcribe': 'Accurate, and takes the words on screen as hints.',
  'qwen/qwen*-asr-1.7b': 'Chinese specialist, with many Chinese dialects.',
  'microsoft/mai-transcribe-*': 'Multilingual, follows switches between languages.',
  'meta/muse-voice-transcribe-*': 'Built for push-to-talk, with keyword and language biasing.',
  'mistralai/voxtral-small-transcribe-*': 'Context biasing for domain vocabulary.',
  'openai/whisper-large-v*-turbo': 'Fastest and cheapest; less accurate for Chinese.',
};

const speechRows: SpeechRow[] = [
  ["stepfun/stepaudio-3-asr-max", "StepFun: StepAudio 3 ASR Max", 0.010002, 1797304159, null],
  ["cohere/transcribe-2-nano", "Cohere: Transcribe 2 Nano", 0.0005, 1796708108, null],
  ["cohere/transcribe-2", "Cohere: Transcribe 2", 0.0015, 1796708106, null],
  ["qwen/qwen-audio-3.1-asr-flash-filetrans", "Qwen: Qwen-Audio-3.1-ASR Flash Filetrans", null, 1796672508, null],
  ["qwen/qwen-audio-3.1-asr-flash", "Qwen: Qwen-Audio-3.1-ASR Flash", null, 1796672506, null],
  ["microsoft/mai-transcribe-2.5", "Microsoft AI: MAI-Transcribe 2.5", null, 1796310768, "microsoft/mai-transcribe-*"],
  ["microsoft/azure-llm-speech", "Microsoft: Azure LLM Speech", null, 1796172954, null],
  ["fish-audio/transcribe-2-pro:free", "Fish Audio: Transcribe 2 Pro (free)", null, 1796116536, null],
  ["elevenlabs/scribe-v3", "ElevenLabs: Scribe v3", 0.003333, 1794513018, null],
  ["x-ai/grok-stt-2.0", "SpaceXSI: Grok STT 2.0", 0.001667, 1794329167, null],
  ["moondream/parakeet-ultra", "Moondream: Parakeet Ultra", 0.001, 1793729150, null],
  ["nvidia/nemotron-3.5-transcribe", "NVIDIA: Nemotron 3.5 Transcribe", 0.001, 1793235111, null],
  ["mistralai/voxtral-small-transcribe-3-0", "Mistral: Voxtral Small Transcribe 3", 0.004, 1792512812, "mistralai/voxtral-small-transcribe-*"],
  ["mistralai/voxtral-mini-transcribe-3-0", "Mistral: Voxtral Mini Transcribe 3", 0.0035, 1792512796, null],
  ["assemblyai/universal-3-6-pro", "AssemblyAI: Universal-3.6 Pro", 0.005, 1792013919, null],
  ["elevenlabs/scribe-v2", "ElevenLabs: Scribe v2", 0.003667, 1791386190, null],
  ["elevenlabs/scribe-v2-medical", "ElevenLabs: Scribe v2 Medical", 0.003667, 1791385619, null],
  ["google/gemini-3.5-transcribe", "Google: Gemini 3.5 Transcribe", null, 1790295820, null],
  ["fish-audio/transcribe-1-pro", "Fish Audio: Transcribe 1 Pro", 0.006, 1790278301, null],
  ["assemblyai/universal-3-5-pro", "AssemblyAI: Universal-3.5 Pro", 0.005, 1790090022, null],
  ["meta/muse-voice-transcribe-1.0", "Meta: Muse Voice Transcribe 1.0", 0.003, 1789146931, "meta/muse-voice-transcribe-*"],
  ["microsoft/mai-transcribe-2", "Microsoft AI: MAI-Transcribe 2", null, 1788396586, null],
  ["nvidia/nemotron-3.5-asr-streaming-multilingual-0.6b", "NVIDIA: Nemotron 3.5 ASR Streaming Multilingual 0.6B", 0.000199, 1786654371, null],
  ["mistralai/voxtral-small-24b-2507-stt", "Mistral: Voxtral Small 24B 2507 STT", 0.003, 1786654002, null],
  ["mistralai/voxtral-mini-3b-2507", "Mistral: Voxtral Mini 3B 2507", 0.001, 1786653980, null],
  ["qwen/qwen3-asr-1.7b", "Qwen: Qwen3 ASR 1.7B", 0.00045, 1786592646, "qwen/qwen*-asr-1.7b"],
  ["qwen/qwen3-asr-0.6b", "Qwen: Qwen3 ASR 0.6B", 0.0002, 1786591833, null],
  ["openai/gpt-transcribe", "OpenAI: GPT Transcribe", 0.0045, 1785973897, "openai/gpt-transcribe"],
  ["fish-audio/transcribe-1", "Fish Audio: Transcribe 1", 0.006, 1785353735, null],
  ["deepgram/nova-3", "Deepgram: Nova-3", 0.0043, 1784075761, null],
  ["microsoft/mai-transcribe-1.5", "Microsoft AI: MAI-Transcribe 1.5", null, 1780425095, null],
  ["nvidia/parakeet-tdt-0.6b-v3", "NVIDIA: Parakeet TDT 0.6B v3", 0.001, 1779848335, null],
  ["mistralai/voxtral-mini-transcribe", "Mistral: Voxtral Mini Transcribe", 0.003, 1778877024, null],
  ["google/chirp-3", "Google: Chirp 3", 0.016, 1777997783, null],
  ["openai/gpt-4o-mini-transcribe", "OpenAI: GPT-4o Mini Transcribe", null, 1777658151, null],
  ["openai/whisper-large-v3", "OpenAI: Whisper Large V3", 0.00045, 1777642266, null],
  ["openai/whisper-large-v3-turbo", "OpenAI: Whisper Large V3 Turbo", 0.0002, 1777642266, "openai/whisper-large-v*-turbo"],
  ["openai/whisper-1", "OpenAI: Whisper 1", 0.006, 1777332905, null],
  ["openai/gpt-4o-transcribe", "OpenAI: GPT-4o Transcribe", null, 1777332895, null],
];

/** The speech models whose parameters list `keyterms` in OpenRouter's /audio/transcriptions/models. */
const TAKE_KEYTERMS = new Set(["assemblyai/universal-3-5-pro", "assemblyai/universal-3-6-pro", "deepgram/nova-3", "elevenlabs/scribe-v2", "elevenlabs/scribe-v2-medical", "elevenlabs/scribe-v3", "google/gemini-3.5-transcribe", "meta/muse-voice-transcribe-1.0", "microsoft/azure-llm-speech", "microsoft/mai-transcribe-1.5", "microsoft/mai-transcribe-2", "microsoft/mai-transcribe-2.5", "mistralai/voxtral-mini-transcribe", "mistralai/voxtral-mini-transcribe-3-0", "mistralai/voxtral-small-transcribe-3-0", "nvidia/nemotron-3.5-transcribe", "openai/gpt-4o-mini-transcribe", "openai/gpt-4o-transcribe", "openai/gpt-transcribe", "openai/whisper-1", "x-ai/grok-stt-2.0"]);

export const openRouterSpeech = list(
  ["openai/gpt-transcribe", "qwen/qwen3-asr-1.7b", "microsoft/mai-transcribe-2.5", "meta/muse-voice-transcribe-1.0", "mistralai/voxtral-small-transcribe-3-0", "openai/whisper-large-v3-turbo"],
  speechRows.map(([id, name, pricePerMinute, created, family]) => model(id, name, created, family, { pricePerMinute, note: family ? SPEECH_NOTES[family] : '', wordHints: TAKE_KEYTERMS.has(id) })),
);

export const openAiSpeech = plain(['gpt-transcribe', 'gpt-4o-mini-transcribe', 'gpt-4o-transcribe', 'whisper-1'], ['gpt-transcribe'], {
  'gpt-transcribe': "OpenAI's current speech-to-text model; takes word hints and several languages.",
});

export const keyedLanguage = {
  openai: plain(['gpt-5.4-nano', 'gpt-5.4-mini', 'gpt-5.4', 'gpt-5-nano', 'gpt-4.1-nano', 'gpt-4.1-mini'], ['gpt-5.4-nano', 'gpt-5.4-mini']),
  deepseek: plain(['deepseek-flash', 'deepseek-pro'], ['deepseek-flash']),
  inferenceNet: plain(['nvidia/nemotron3-super', 'glm-5.2', 'qwen/qwen3.5-35b-a3b', 'meta-llama/llama-3.3-70b-instruct'], ['nvidia/nemotron3-super', 'glm-5.2']),
};

/** What Ollama lists when a few models are installed: nothing to suggest. */
export const ollama = plain(['qwen3:8b', 'gemma3:4b', 'llama3.2:3b'], []);
