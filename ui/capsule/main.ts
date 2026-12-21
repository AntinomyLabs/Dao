// The floating capsule: a level meter while you speak, the phase while the text is being made,
// and a short message afterwards. The Rust side shows and hides the window; this page only
// follows 'dictation-state' and draws 'dictation-level'.

import '../shared/tokens.css';
import './capsule.css';
import { cancelDictation, finishDictation, inBrowserPreview, on, toggleDictation, type DictationState } from '../shared/api';
import { onLangSaved, savedLang } from '../shared/lang';
import { Meter } from './meter';
import { capsuleStrings, messageLines } from './strings';

const MESSAGE_SECONDS = 4;

const el = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const pill = el<HTMLDivElement>('pill');
const phaseLabel = el<HTMLParagraphElement>('phase').firstElementChild as HTMLSpanElement;
const messageWhat = document.querySelector<HTMLSpanElement>('#message .what')!;
const messageWhy = document.querySelector<HTMLSpanElement>('#message .why')!;
const cancel = el<HTMLButtonElement>('cancel');
const finish = el<HTMLButtonElement>('finish');
// the pill's edge glows with the voice
const meter = new Meter(el<HTMLCanvasElement>('meter'), (level) => pill.style.setProperty('--level', level.toFixed(3)));

let strings = capsuleStrings(savedLang());
let state: DictationState = { phase: 'idle', message: null };
let messageTimer = 0;

function render() {
  const { phase } = state;
  pill.dataset.phase = state.message && phase === 'idle' ? 'message' : phase;
  if (phase !== 'idle' && phase !== 'recording') phaseLabel.textContent = strings[phase];
  if (state.message) [messageWhat.textContent, messageWhy.textContent] = messageLines(state.message, strings);
  cancel.setAttribute('aria-label', strings.cancel);
  finish.setAttribute('aria-label', strings.finish);
}

function onState(next: DictationState) {
  state = next;
  if (next.phase === 'recording') meter.start();
  else meter.stop();

  clearTimeout(messageTimer);
  if (next.message) {
    messageTimer = window.setTimeout(() => onState({ ...state, message: null }), MESSAGE_SECONDS * 1000);
  }
  render();
}

on('dictation-state', onState);
on('dictation-level', (level) => meter.push(level));

// The window never takes focus, so clicks are the only way in.
cancel.addEventListener('click', () => void cancelDictation());
finish.addEventListener('click', () => void finishDictation());

onLangSaved((lang) => {
  strings = capsuleStrings(lang);
  render();
});
render();

// In a plain browser there is no hotkey: play recordings of a few seconds, one after another.
if (inBrowserPreview) {
  on('dictation-state', ({ phase }) => {
    if (phase === 'recording') setTimeout(() => void finishDictation(), 3500);
    if (phase !== 'idle') return;
    setTimeout(() => {
      if (state.phase === 'idle') void toggleDictation();
    }, 2500);
  });
  void toggleDictation();
}
