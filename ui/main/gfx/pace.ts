// How often the wall is drawn: as smoothly as the display can while something moves, calmly at
// rest, and not at all once the user has been away from the window for a while.

/** The waves and the running light of a dictation. */
const DICTATING_MS = 1000 / 30;
/** The slow turn of the ring and the dust. */
const AT_REST_MS = 1000 / 15;
/** With no sign of the user for this long, nobody is looking at them. */
const AWAY_AFTER_MS = 60_000;

export interface Moment {
  /** What the user did is still moving something: another page, a scroll, the pointer's light. */
  moving: boolean;
  dictating: boolean;
  /** The window can be seen and has the focus. */
  inFront: boolean;
  /** Since the last pointer, key, scroll or focus event in the window, ms. */
  quiet: number;
  /** The system asks for less motion. */
  still: boolean;
}

/** Ms from one frame to the next, 0 for every frame the display shows; null: stop until an event. */
export function pace({ moving, dictating, inFront, quiet, still }: Moment): number | null {
  if (still) return null;
  if (moving) return 0;
  if (!inFront) return null;
  if (dictating) return DICTATING_MS;
  return quiet < AWAY_AFTER_MS ? AT_REST_MS : null;
}
