// The floating capsule: a level meter while you speak, the phase while the text is being made,
// and a short message afterwards, with a button when something can be brought back. The Rust side
// shows and hides the window and ends a message; this page only follows 'dictation-state' and
// draws 'dictation-level'.

import '../shared/tokens.css';
import './capsule.css';
import {
  cancelDictation,
  finishDictation,
  getDictationState,
  inBrowserPreview,
  on,
  setPillSize,
  setTrayWords,
  takeBackDictation,
  toggleDictation,
  type DictationState,
} from '../shared/api';
import { savedLang } from '../shared/lang';
import { messageLines, messageStrings } from '../shared/messages';
import { Meter } from './meter';

/** A microphone that gives no sound at all for this long is muted, or not the one meant. */
const QUIET_MS = 2500;

const el = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const pill = el<HTMLDivElement>('pill');
const phaseLabel = el<HTMLParagraphElement>('phase').firstElementChild as HTMLSpanElement;
const messageWhat = document.querySelector<HTMLSpanElement>('#message .what')!;
const messageWhy = document.querySelector<HTMLSpanElement>('#message .why')!;
const cancel = el<HTMLButtonElement>('cancel');
const finish = el<HTMLButtonElement>('finish');
const again = el<HTMLButtonElement>('again');
const quiet = el<HTMLParagraphElement>('quiet');
const tag = el('tag');
// the pill's edge glows with the voice
const glow = el('glow');
const meter = new Meter(el<HTMLCanvasElement>('meter'), (level) => (glow.style.opacity = level.toFixed(2)));

let strings = messageStrings(savedLang());
let state: DictationState = { phase: 'idle', rewrites: false, message: null };
let quietTimer = 0;

function render() {
  const { phase, message } = state;
  // a message comes over the work on other dictations, which goes on behind it
  pill.dataset.phase = message ? 'message' : phase;
  pill.toggleAttribute('data-rewrites', state.rewrites);
  tag.textContent = strings.rewrite;
  if (phase !== 'idle' && phase !== 'recording') phaseLabel.textContent = strings[phase];
  if (message) {
    const [what, why] = messageLines(message, strings);
    [messageWhat.textContent, messageWhy.textContent] = [what, why];
    pill.toggleAttribute('data-brief', !why);
  }
  again.hidden = !message?.button;
  if (message?.button) again.textContent = strings.button[message.button];
  quiet.textContent = strings.noSound;
  cancel.setAttribute('aria-label', strings.cancel);
  finish.setAttribute('aria-label', strings.finish);
}

function onState(next: DictationState) {
  state = next;
  if (next.phase === 'recording') meter.start();
  else meter.stop();

  clearTimeout(quietTimer);
  delete pill.dataset.quiet;
  if (next.phase === 'recording') quietTimer = window.setTimeout(() => (pill.dataset.quiet = ''), QUIET_MS);
  render();
}

// a tap may have come before this page was there to hear of it
let heard = false;
void on('dictation-state', (next) => {
  heard = true;
  onState(next);
})
  .then(getDictationState)
  .then((now) => heard || onState(now));
on('dictation-level', (level) => {
  meter.push(level);
  if (level === 0) return;
  // the microphone works; from here on, silence is only the user thinking
  clearTimeout(quietTimer);
  delete pill.dataset.quiet;
});

// The window never takes focus, so clicks are the only way in.
cancel.addEventListener('click', () => void cancelDictation());
finish.addEventListener('click', () => void finishDictation());
again.addEventListener('click', () => void takeBackDictation());

// once it has stopped growing or shrinking, whatever made it
let settled = 0;
new ResizeObserver(() => {
  clearTimeout(settled);
  settled = window.setTimeout(() => void setPillSize(pill.offsetWidth, pill.offsetHeight), 50);
}).observe(pill);

// this page is always there, the main window's is not, so the tray gets its first words from here
void setTrayWords(strings.tray);
void on('language-changed', (lang) => {
  strings = messageStrings(lang);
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
