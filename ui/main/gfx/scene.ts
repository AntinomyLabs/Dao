// What the wall shows on each page and in each phase of a dictation, as plain numbers, so that
// going from one to another is a blend of the two. No drawing here.

import type { DictationState } from '../../shared/api';
import type { PageId } from '../state/navigation';

type Phase = DictationState['phase'];

/** Everything the wall can show. */
export interface Shot {
  /** The ensō: centre and radius (css px), brightness. */
  x: number;
  y: number;
  r: number;
  a: number;
  /** The 道 glyph's box (css px) and how far the dots have become it. */
  gx: number;
  gy: number;
  gs: number;
  glyph: number;
  /** Twinkling dots, and how visible the resting dots are. */
  dust: number;
  wall: number;
  /** Waves while recording; the running light while working; how fast the ring turns. */
  waves: number;
  run: number;
  speed: number;
}

/** Where the page asks for the forms, read from `data-field` marks. */
export interface Marks {
  vw: number;
  vh: number;
  ring: DOMRect | null;
  glyph: DOMRect | null;
}

/** How busy the page is: text-heavy pages get a quieter wall. */
const QUIET: Record<PageId, { dust: number; wall: number }> = {
  home: { dust: 0.55, wall: 1 },
  history: { dust: 0.3, wall: 0.85 },
  dictionary: { dust: 0.35, wall: 0.9 },
  settings: { dust: 0.2, wall: 0.7 },
  about: { dust: 0.45, wall: 1 },
};

/** Room between a marked element and the ring around it, css px. */
const RING_GAP = 46;

export function target(page: PageId, phase: Phase, marks: Marks, now: Shot | null): Shot {
  const quiet = QUIET[page];
  const shot: Shot = {
    // with no mark, the ring rests small and dim in the top right, like a seal
    x: marks.vw - 78,
    y: 78,
    r: 30,
    a: 0.42,
    gx: now?.gx ?? marks.vw / 2,
    gy: now?.gy ?? marks.vh / 2,
    gs: now?.gs ?? 1,
    glyph: 0,
    dust: quiet.dust,
    wall: quiet.wall,
    waves: 0,
    run: 0,
    speed: 1,
  };
  if (marks.ring) {
    const b = marks.ring;
    Object.assign(shot, { x: b.left + b.width / 2, y: b.top + b.height / 2, r: Math.max(b.width, b.height) / 2 + RING_GAP, a: 1 });
  }
  if (marks.glyph) {
    const b = marks.glyph;
    const size = Math.min(b.width, b.height);
    Object.assign(shot, { gx: b.left + (b.width - size) / 2, gy: b.top + (b.height - size) / 2, gs: size, glyph: 1 });
    // the ring closes into the glyph as its dots turn into strokes
    Object.assign(shot, { x: shot.gx + size / 2, y: shot.gy + size / 2, r: size * 0.42, a: 0.9 });
  }
  if (phase === 'recording') Object.assign(shot, { waves: 1, speed: 2.2, a: Math.max(shot.a, 0.85) });
  else if (phase !== 'idle') Object.assign(shot, { run: phase === 'inserting' ? 0.5 : 1, speed: 3, a: Math.max(shot.a, 0.75) });
  return shot;
}

/** How quickly each kind of value follows its target, per second. Places follow quickly. */
const RATE: Record<keyof Shot, number> = {
  x: 7, y: 7, r: 6, a: 3.5, gx: 9, gy: 9, gs: 9, glyph: 2.4, dust: 2, wall: 2, waves: 3, run: 3, speed: 2,
};
const KEYS = Object.keys(RATE) as (keyof Shot)[];

/** Moves `now` toward `to` and says whether it has arrived. */
export function approach(now: Shot, to: Shot, dt: number): boolean {
  let settled = true;
  for (const key of KEYS) {
    const gap = to[key] - now[key];
    const close = key === 'x' || key === 'y' || key === 'r' || key === 'gx' || key === 'gy' || key === 'gs' ? 0.25 : 0.002;
    if (Math.abs(gap) < close) {
      now[key] = to[key];
      continue;
    }
    settled = false;
    now[key] += gap * (1 - Math.exp(-dt * RATE[key]));
  }
  return settled;
}
